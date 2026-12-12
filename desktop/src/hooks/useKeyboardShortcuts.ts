import { useEffect } from "react";
import { usePlayerStore } from "@/stores/usePlayerStore";
import { api } from "@/services/api";

/**
 * Global keyboard shortcuts + Windows MediaSession API integration
 * (inspired by desktop-main/src/features/shortcuts).
 */
export function useKeyboardShortcuts() {
  const togglePlayPause = usePlayerStore((s) => s.togglePlayPause);
  const seekTo = usePlayerStore((s) => s.seekTo);
  const setVolume = usePlayerStore((s) => s.setVolume);
  const playNextInQueue = usePlayerStore((s) => s.playNextInQueue);
  const playPreviousInQueue = usePlayerStore((s) => s.playPreviousInQueue);
  const toggleRightPanel = usePlayerStore((s) => s.toggleRightPanel);
  const currentTrack = usePlayerStore((s) => s.playback.current_track);
  const status = usePlayerStore((s) => s.playback.playback_status);

  // Keyboard shortcuts (ignored while typing inside input/textarea/select)
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === "INPUT" ||
          target.tagName === "TEXTAREA" ||
          target.tagName === "SELECT" ||
          target.isContentEditable)
      ) {
        return;
      }

      const st = usePlayerStore.getState();

      if (e.code === "Space") {
        e.preventDefault();
        void togglePlayPause();
      } else if (e.code === "ArrowRight") {
        e.preventDefault();
        const dur = st.playback.duration_ms || st.playback.current_track?.duration_ms || 0;
        const nextPos = Math.min(dur || st.positionMs + 5000, st.positionMs + 5000);
        void seekTo(nextPos);
      } else if (e.code === "ArrowLeft") {
        e.preventDefault();
        void seekTo(Math.max(0, st.positionMs - 5000));
      } else if (e.code === "ArrowUp") {
        e.preventDefault();
        void setVolume(Math.min(1, st.playback.volume + 0.05));
      } else if (e.code === "ArrowDown") {
        e.preventDefault();
        void setVolume(Math.max(0, st.playback.volume - 0.05));
      } else if (e.key === "N" && e.shiftKey) {
        e.preventDefault();
        void playNextInQueue(true);
      } else if (e.key === "P" && e.shiftKey) {
        e.preventDefault();
        void playPreviousInQueue();
      } else if (e.key.toLowerCase() === "m" && !e.ctrlKey && !e.metaKey) {
        void setVolume(st.playback.volume > 0.01 ? 0 : 0.8);
      } else if (e.key.toLowerCase() === "l" && !e.ctrlKey && !e.metaKey) {
        toggleRightPanel("lyrics");
      } else if (e.key.toLowerCase() === "q" && !e.ctrlKey && !e.metaKey) {
        toggleRightPanel("queue");
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  // Windows MediaSession & Discord Rich Presence integration
  useEffect(() => {
    const st = usePlayerStore.getState();
    void api
      .updateDiscordPresence({
        title: currentTrack?.title ?? null,
        artist: currentTrack?.artist ?? null,
        artworkUrl: currentTrack?.artwork_url ?? null,
        isPlaying: status === "playing",
        positionMs: st.positionMs,
        durationMs: st.playback.duration_ms || currentTrack?.duration_ms || 0,
      })
      .catch(() => {});

    if (!("mediaSession" in navigator)) return;
    if (currentTrack) {
      navigator.mediaSession.metadata = new MediaMetadata({
        title: currentTrack.title,
        artist: currentTrack.artist,
        album: currentTrack.album,
        artwork: currentTrack.artwork_url
          ? [{ src: currentTrack.artwork_url, sizes: "512x512", type: "image/jpeg" }]
          : [],
      });
    }
    navigator.mediaSession.playbackState =
      status === "playing" ? "playing" : status === "paused" ? "paused" : "none";
  }, [currentTrack?.id, status]);

  useEffect(() => {
    if (!("mediaSession" in navigator)) return;
    try {
      navigator.mediaSession.setActionHandler("play", () => void togglePlayPause());
      navigator.mediaSession.setActionHandler("pause", () => void togglePlayPause());
      navigator.mediaSession.setActionHandler("nexttrack", () => void playNextInQueue(true));
      navigator.mediaSession.setActionHandler("previoustrack", () => void playPreviousInQueue());
    } catch {
      // Some handlers may not be supported in all WebView versions
    }
  }, []);
}
