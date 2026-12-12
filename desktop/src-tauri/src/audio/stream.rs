use std::io::{self, Read, Seek, SeekFrom};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Condvar, Mutex,
};
use symphonia::core::io::MediaSource;

/// Bounded streaming HTTP reader for Symphonia.
/// Streams audio incrementally from an HTTP(S) response into a bounded ring buffer
/// so the entire track is never loaded into RAM.
pub struct StreamingHttpSource {
    inner: Arc<StreamShared>,
    content_length: Option<u64>,
    cancel: Arc<AtomicBool>,
}

struct StreamShared {
    buf: Mutex<StreamBuf>,
    cv: Condvar,
}

struct StreamBuf {
    data: std::collections::VecDeque<u8>,
    eof: bool,
    error: Option<String>,
    bytes_read: u64,
}

const MAX_BUFFER_BYTES: usize = 512 * 1024; // 512 KB bounded stream buffer

impl StreamingHttpSource {
    pub fn open(
        url: String,
        headers: Vec<(String, String)>,
        cancel: Arc<AtomicBool>,
    ) -> Result<Self, String> {
        let client = reqwest::Client::builder()
            .user_agent("OsaMusiz/1.0")
            .build()
            .map_err(|e| format!("HTTP client error: {e}"))?;

        let shared = Arc::new(StreamShared {
            buf: Mutex::new(StreamBuf {
                data: std::collections::VecDeque::with_capacity(64 * 1024),
                eof: false,
                error: None,
                bytes_read: 0,
            }),
            cv: Condvar::new(),
        });

        let (len_tx, len_rx) = crossbeam_channel::bounded::<Result<Option<u64>, String>>(1);
        let shared_bg = Arc::clone(&shared);
        let cancel_bg = Arc::clone(&cancel);

        std::thread::Builder::new()
            .name("osamusiz-http-stream".to_string())
            .spawn(move || {
                let rt = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(rt) => rt,
                    Err(e) => {
                        let _ = len_tx.send(Err(format!("Runtime error: {e}")));
                        return;
                    }
                };
                rt.block_on(async move {
                    let mut req = client.get(&url);
                    for (k, v) in headers {
                        req = req.header(&k, &v);
                    }
                    let resp = match req.send().await {
                        Ok(r) if r.status().is_success() => r,
                        Ok(r) => {
                            let _ = len_tx.send(Err(format!("HTTP stream error: {}", r.status())));
                            return;
                        }
                        Err(e) => {
                            let _ = len_tx.send(Err(format!("Network error: {e}")));
                            return;
                        }
                    };
                    let content_length = resp.content_length();
                    let _ = len_tx.send(Ok(content_length));

                    use futures_util::StreamExt;
                    let mut stream = resp.bytes_stream();
                    while let Some(chunk_res) = stream.next().await {
                        if cancel_bg.load(Ordering::Relaxed) {
                            break;
                        }
                        match chunk_res {
                            Ok(bytes) => {
                                let mut guard = shared_bg.buf.lock().unwrap();
                                while guard.data.len() >= MAX_BUFFER_BYTES
                                    && !cancel_bg.load(Ordering::Relaxed)
                                {
                                    guard = shared_bg.cv.wait(guard).unwrap();
                                }
                                if cancel_bg.load(Ordering::Relaxed) {
                                    break;
                                }
                                guard.data.extend(bytes.iter().copied());
                                shared_bg.cv.notify_all();
                            }
                            Err(e) => {
                                let mut guard = shared_bg.buf.lock().unwrap();
                                guard.error = Some(e.to_string());
                                guard.eof = true;
                                shared_bg.cv.notify_all();
                                return;
                            }
                        }
                    }
                    let mut guard = shared_bg.buf.lock().unwrap();
                    guard.eof = true;
                    shared_bg.cv.notify_all();
                });
            })
            .map_err(|e| format!("Failed to spawn stream thread: {e}"))?;

        let content_length = len_rx
            .recv()
            .map_err(|_| "Stream thread terminated early".to_string())??;

        Ok(Self {
            inner: shared,
            content_length,
            cancel,
        })
    }
}

impl Drop for StreamingHttpSource {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.inner.cv.notify_all();
    }
}

impl Read for StreamingHttpSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let mut guard = self.inner.buf.lock().unwrap();
        while guard.data.is_empty() && !guard.eof && !self.cancel.load(Ordering::Relaxed) {
            guard = self.inner.cv.wait(guard).unwrap();
        }
        if let Some(ref err) = guard.error {
            return Err(io::Error::new(io::ErrorKind::Other, err.clone()));
        }
        if guard.data.is_empty() {
            return Ok(0);
        }
        let n = buf.len().min(guard.data.len());
        for slot in buf.iter_mut().take(n) {
            *slot = guard.data.pop_front().unwrap();
        }
        guard.bytes_read += n as u64;
        self.inner.cv.notify_all();
        Ok(n)
    }
}

impl Seek for StreamingHttpSource {
    fn seek(&mut self, _pos: SeekFrom) -> io::Result<u64> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "HTTP stream is non-seekable",
        ))
    }
}

impl MediaSource for StreamingHttpSource {
    fn is_seekable(&self) -> bool {
        false
    }

    fn byte_len(&self) -> Option<u64> {
        self.content_length
    }
}
