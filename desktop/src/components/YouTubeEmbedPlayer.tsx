import React, { useEffect, useRef } from "react";
import { usePlayerStore } from "@/stores/usePlayerStore";

declare global {
  interface Window {
    YT?: {
      Player: new (
        el: HTMLElement | string,
        opts: {
          height: string | number;
          width: string | number;
          videoId: string;
          playerVars?: Record<string, number | string>;
          events?: {
            onReady?: (ev: { target: YTPlayerInstance }) => void;
            onStateChange?: (ev: { data: number; target: YTPlayerInstance }) => void;
            onError?: () => void;
          };
        }
      ) => YTPlayerInstance;
      PlayerState: {
        ENDED: number;
        PLAYING: number;
        PAUSED: number;
        BUFFERING: number;
      };
    };
    onYouTubeIframeAPIReady?: () => void;
  }
}

export interface YTPlayerInstance {
  loadVideoById: (videoId: string) => void;
  playVideo: () => void;
  pauseVideo: () => void;
  stopVideo: () => void;
  seekTo: (seconds: number, allowSeekAhead: boolean) => void;
  setVolume: (vol0to100: number) => void;
  getCurrentTime: () => number;
  getDuration: () => number;
  destroy: () => void;
}

let playerInstance: YTPlayerInstance | null = null;
let apiLoading = false;
const readyCallbacks: Array<() => void> = [];

function ensureYouTubeApi(cb: () => void) {
  if (window.YT && window.YT.Player) {
    cb();
    return;
  }
  readyCallbacks.push(cb);
  if (apiLoading) return;
  apiLoading = true;
  const prev = window.onYouTubeIframeAPIReady;
  window.onYouTubeIframeAPIReady = () => {
    prev?.();
    while (readyCallbacks.length > 0) {
      readyCallbacks.shift()?.();
    }
  };
  const script = document.createElement("script");
  script.src = "https://www.youtube.com/iframe_api";
  script.async = true;
  document.head.appendChild(script);
}

export const ytController = {
  play: () => playerInstance?.playVideo(),
  pause: () => playerInstance?.pauseVideo(),
  stop: () => playerInstance?.stopVideo(),
  seekMs: (ms: number) => playerInstance?.seekTo(Math.max(0, ms / 1000), true),
  setVolume: (vol0to1: number) =>
    playerInstance?.setVolume(Math.round(Math.max(0, Math.min(1, vol0to1)) * 100)),
};

/**
 * Headless audio-only bridge using the official YouTube IFrame Player JS API.
 * All playback UI (Artwork, Title, Artist, Play/Pause, Seek, Volume, Queue, Next/Prev)
 * is driven cleanly from OsaMusiz's native BottomPlayer — no video popup box!
 */
export const YouTubeEmbedPlayer: React.FC = () => {
  const track = usePlayerStore((s) => s.activeYouTubeTrack);
  const volume = usePlayerStore((s) => s.playback.volume);
  const syncYouTubeStatus = usePlayerStore((s) => s.syncYouTubeStatus);
  const syncYouTubeProgress = usePlayerStore((s) => s.syncYouTubeProgress);
  const playNextInQueue = usePlayerStore((s) => s.playNextInQueue);
  const showToast = usePlayerStore((s) => s.showToast);

  const hostRef = useRef<HTMLDivElement | null>(null);
  const loadedIdRef = useRef<string | null>(null);
  const pollRef = useRef<number | null>(null);

  const stopPolling = () => {
    if (pollRef.current !== null) {
      window.clearInterval(pollRef.current);
      pollRef.current = null;
    }
  };

  const startPolling = () => {
    stopPolling();
    pollRef.current = window.setInterval(() => {
      if (!playerInstance) return;
      const cur = playerInstance.getCurrentTime?.() ?? 0;
      const dur = playerInstance.getDuration?.() ?? 0;
      syncYouTubeProgress(Math.floor(cur * 1000), Math.floor(dur * 1000));
    }, 250);
  };

  useEffect(() => {
    if (!track) {
      stopPolling();
      if (playerInstance) {
        try {
          playerInstance.stopVideo();
        } catch {
          // ignore
        }
      }
      loadedIdRef.current = null;
      return;
    }

    const videoId = track.source_id;
    syncYouTubeStatus("loading");

    ensureYouTubeApi(() => {
      if (!hostRef.current || !window.YT) return;

      if (playerInstance && loadedIdRef.current !== videoId) {
        loadedIdRef.current = videoId;
        playerInstance.setVolume(Math.round(volume * 100));
        playerInstance.loadVideoById(videoId);
        return;
      }

      if (!playerInstance) {
        loadedIdRef.current = videoId;
        playerInstance = new window.YT.Player(hostRef.current, {
          height: 200,
          width: 200,
          videoId,
          playerVars: {
            autoplay: 1,
            controls: 0,
            disablekb: 1,
            fs: 0,
            modestbranding: 1,
            playsinline: 1,
            rel: 0,
          },
          events: {
            onReady: (ev) => {
              ev.target.setVolume(Math.round(usePlayerStore.getState().playback.volume * 100));
              ev.target.playVideo();
            },
            onStateChange: (ev) => {
              const st = window.YT?.PlayerState;
              if (!st) return;
              if (ev.data === st.PLAYING) {
                const dur = Math.floor((ev.target.getDuration?.() ?? 0) * 1000);
                const cur = Math.floor((ev.target.getCurrentTime?.() ?? 0) * 1000);
                syncYouTubeProgress(cur, dur);
                syncYouTubeStatus("playing");
                startPolling();
              } else if (ev.data === st.PAUSED) {
                stopPolling();
                syncYouTubeStatus("paused");
              } else if (ev.data === st.BUFFERING) {
                syncYouTubeStatus("buffering");
              } else if (ev.data === st.ENDED) {
                stopPolling();
                syncYouTubeStatus("stopped");
                void playNextInQueue(false);
              }
            },
            onError: () => {
              stopPolling();
              syncYouTubeStatus("error");
              showToast("Track cannot be played in embedded player. Try another result.");
            },
          },
        });
      }
    });

    return () => {
      stopPolling();
    };
  }, [track?.source_id]);

  // Keep YouTube volume synced with BottomPlayer volume slider
  useEffect(() => {
    if (track && playerInstance) {
      playerInstance.setVolume(Math.round(volume * 100));
    }
  }, [volume, track?.source_id]);

  return (
    <div
      aria-hidden="true"
      className="fixed -left-[9999px] -top-[9999px] w-[200px] h-[200px] opacity-0 pointer-events-none overflow-hidden"
    >
      <div ref={hostRef} />
    </div>
  );
};
