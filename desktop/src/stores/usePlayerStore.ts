import { create } from "zustand";
import { emit, listen } from "@tauri-apps/api/event";
import { api } from "@/services/api";
import { ytController } from "@/components/YouTubeEmbedPlayer";
import type {
  AppSettings,
  NavRoute,
  PlaybackStateSnapshot,
  PlaybackStatus,
  ServerStatus,
  Track,
} from "@/types";

interface PlayerStore {
  playback: PlaybackStateSnapshot;
  positionMs: number;
  visualizerBins: number[];
  route: NavRoute;
  activePlaylistId: string | null;
  rightPanel: "none" | "queue" | "lyrics" | "eq";
  fullscreenLyrics: boolean;
  settings: AppSettings | null;
  libraryRevision: number;
  toast: string | null;
  activeYouTubeTrack: Track | null;
  playedTrackIds: string[];
  serverStatus: ServerStatus | null;
  accountModalOpen: boolean;

  initListeners: () => Promise<() => void>;
  setRoute: (route: NavRoute, playlistId?: string | null) => void;
  setRightPanel: (panel: "none" | "queue" | "lyrics" | "eq") => void;
  toggleRightPanel: (panel: "queue" | "lyrics" | "eq") => void;
  setFullscreenLyrics: (open: boolean) => void;
  setAccountModalOpen: (open: boolean) => void;
  refreshServerStatus: () => Promise<void>;
  loadSettings: () => Promise<void>;
  updateSettings: (patch: Partial<AppSettings>) => Promise<void>;
  playTrack: (track: Track, queue?: Track[]) => Promise<void>;
  togglePlayPause: () => Promise<void>;
  seekTo: (ms: number) => Promise<void>;
  setVolume: (vol: number) => Promise<void>;
  playNextInQueue: (userTriggered?: boolean) => Promise<void>;
  playPreviousInQueue: () => Promise<void>;
  syncYouTubeStatus: (status: PlaybackStatus) => void;
  syncYouTubeProgress: (posMs: number, durMs: number) => void;
  clearYouTubeTrack: () => void;
  toggleFavorite: (track: Track) => Promise<void>;
  showToast: (msg: string) => void;
  bumpLibrary: () => void;
}

const DEFAULT_PLAYBACK: PlaybackStateSnapshot = {
  current_track: null,
  current_source: null,
  playback_status: "stopped",
  current_position_ms: 0,
  duration_ms: 0,
  volume: 0.8,
  shuffle: false,
  repeat_mode: "off",
  queue: [],
  queue_index: null,
  buffering_state: 0,
  crossfade_secs: 0,
  eq_enabled: false,
  eq_bands: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  bass_boost: 0,
  visualizer_enabled: false,
  error_message: null,
};

export const usePlayerStore = create<PlayerStore>((set, get) => ({
  playback: DEFAULT_PLAYBACK,
  positionMs: 0,
  visualizerBins: new Array(32).fill(0),
  route: "home",
  activePlaylistId: null,
  rightPanel: "none",
  fullscreenLyrics: false,
  settings: null,
  libraryRevision: 0,
  toast: null,
  activeYouTubeTrack: null,
  playedTrackIds: [],
  serverStatus: null,
  accountModalOpen: false,

  initListeners: async () => {
    try {
      const [snap, settings, srv] = await Promise.all([
        api.getPlaybackState(),
        api.getSettings(),
        api.getServerStatus(),
      ]);
      set({
        playback: snap,
        positionMs: snap.current_position_ms,
        settings,
        serverStatus: srv,
      });
    } catch {
      // Ignore if running outside Tauri during static preview
    }

    const unlistenState = await listen<PlaybackStateSnapshot>(
      "playback-state",
      (ev) => {
        // Don't let stopped local engine overwrite active YouTube track UI
        if (get().activeYouTubeTrack && ev.payload.playback_status === "stopped") {
          set((s) => ({
            playback: {
              ...s.playback,
              volume: ev.payload.volume,
              shuffle: ev.payload.shuffle,
              repeat_mode: ev.payload.repeat_mode,
              eq_enabled: ev.payload.eq_enabled,
              eq_bands: ev.payload.eq_bands,
              bass_boost: ev.payload.bass_boost,
              visualizer_enabled: ev.payload.visualizer_enabled,
            },
          }));
          return;
        }
        set({
          playback: ev.payload,
          positionMs: ev.payload.current_position_ms,
        });
      }
    );

    const unlistenPos = await listen<number>("playback-position", (ev) => {
      set({ positionMs: ev.payload });
    });

    const unlistenVis = await listen<number[]>("visualizer-frame", (ev) => {
      set({ visualizerBins: ev.payload });
    });

    const unlistenLib = await listen("library-updated", () => {
      set((s) => ({ libraryRevision: s.libraryRevision + 1 }));
    });

    // Cross-window sync for Floating Mini Player when playing YouTube Music
    const unlistenMiniReq = await listen("yt-mini-request-sync", () => {
      const s = get();
      if (s.activeYouTubeTrack) {
        void emit("yt-mini-sync", {
          track: s.activeYouTubeTrack,
          status: s.playback.playback_status,
          positionMs: s.positionMs,
          durationMs: s.playback.duration_ms || s.activeYouTubeTrack.duration_ms || 0,
        });
      }
    });

    const unlistenMiniCtrl = await listen<string>("yt-mini-control", (ev) => {
      if (ev.payload === "toggle") void get().togglePlayPause();
      else if (ev.payload === "next") void get().playNextInQueue(true);
      else if (ev.payload === "prev") void get().playPreviousInQueue();
      else if (ev.payload === "favorite") {
        const cur = get().activeYouTubeTrack ?? get().playback.current_track;
        if (cur) void get().toggleFavorite(cur);
      }
    });

    return () => {
      unlistenState();
      unlistenPos();
      unlistenVis();
      unlistenLib();
      unlistenMiniReq();
      unlistenMiniCtrl();
    };
  },

  setRoute: (route, playlistId = null) => set({ route, activePlaylistId: playlistId }),

  setRightPanel: (rightPanel) => set({ rightPanel }),

  toggleRightPanel: (panel) =>
    set((s) => ({ rightPanel: s.rightPanel === panel ? "none" : panel })),

  setFullscreenLyrics: (fullscreenLyrics) => set({ fullscreenLyrics }),

  setAccountModalOpen: (accountModalOpen) => set({ accountModalOpen }),

  refreshServerStatus: async () => {
    try {
      const serverStatus = await api.getServerStatus();
      set({ serverStatus });
    } catch {
      set({
        serverStatus: {
          online: false,
          server_url: "",
          youtube_configured: false,
          soundcloud_configured: false,
          google_auth_configured: false,
          user: null,
        },
      });
    }
  },

  loadSettings: async () => {
    const settings = await api.getSettings();
    set({ settings });
  },

  updateSettings: async (patch) => {
    const current = get().settings ?? (await api.getSettings());
    const next = { ...current, ...patch };
    set({ settings: next });
    await api.saveSettings(next);
  },

  playTrack: async (track, queue) => {
    if (track.availability === "BLOCKED") {
      get().showToast("This track is unavailable for streaming.");
      return;
    }
    set((s) => ({
      playedTrackIds: [
        track.id,
        ...s.playedTrackIds.filter((id) => id !== track.id),
      ].slice(0, 40),
    }));
    if (track.source_type === "youtube") {
      const nextQueue = queue ?? (get().playback.queue.length ? get().playback.queue : [track]);
      const idx = nextQueue.findIndex((t) => t.id === track.id);
      const finalQueue = idx >= 0 ? nextQueue : [track, ...nextQueue];
      const finalIdx = idx >= 0 ? idx : 0;

      void api.stop();
      set((s) => ({
        activeYouTubeTrack: track,
        positionMs: 0,
        playback: {
          ...s.playback,
          current_track: track,
          current_source: "youtube",
          playback_status: "loading",
          current_position_ms: 0,
          duration_ms: track.duration_ms,
          queue: finalQueue,
          queue_index: finalIdx,
          error_message: null,
        },
      }));
      void emit("yt-mini-sync", {
        track,
        status: "loading",
        positionMs: 0,
        durationMs: track.duration_ms,
      });
      try {
        await api.playTrack(track, finalQueue);
      } catch {
        // Expected YOUTUBE_EMBED signal from Rust backend (records history in SQLite)
      }
      return;
    }
    ytController.stop();
    set({ activeYouTubeTrack: null });
    void emit("yt-mini-sync", {
      track: null,
      status: "stopped",
      positionMs: 0,
      durationMs: 0,
    });
    try {
      await api.playTrack(track, queue);
    } catch (err) {
      const msg = String(err);
      if (msg.includes("WIDGET_ONLY:")) {
        get().showToast("Track restricted to SoundCloud Web. Use external link to open.");
      } else {
        get().showToast(msg);
      }
    }
  },

  togglePlayPause: async () => {
    const { activeYouTubeTrack, playback } = get();
    if (activeYouTubeTrack) {
      if (playback.playback_status === "playing") {
        ytController.pause();
      } else {
        ytController.play();
      }
      return;
    }
    await api.togglePlayPause();
  },

  seekTo: async (ms) => {
    set({ positionMs: ms });
    if (get().activeYouTubeTrack) {
      ytController.seekMs(ms);
      return;
    }
    await api.seek(ms);
  },

  setVolume: async (vol) => {
    const clamped = Math.max(0, Math.min(1, vol));
    set((s) => ({ playback: { ...s.playback, volume: clamped } }));
    if (get().activeYouTubeTrack) {
      ytController.setVolume(clamped);
    }
    await api.setVolume(clamped);
  },

  playNextInQueue: async (userTriggered = true) => {
    const { activeYouTubeTrack, playback, playedTrackIds, playTrack, showToast } = get();
    const current = activeYouTubeTrack ?? playback.current_track;
    const q = playback.queue;
    const cur = playback.queue_index ?? (current ? q.findIndex((t) => t.id === current.id) : -1);

    if (!userTriggered && playback.repeat_mode === "one" && current) {
      if (activeYouTubeTrack) {
        ytController.seekMs(0);
        ytController.play();
      } else {
        await api.seek(0);
        await api.resume();
      }
      return;
    }

    // 1. If queue has another unplayed track ahead (or shuffle is ON with multiple tracks)
    if (q.length > 1) {
      let nextIdx: number | null = null;
      if (playback.shuffle) {
        const candidates = q
          .map((t, i) => ({ t, i }))
          .filter(({ t, i }) => i !== cur && !playedTrackIds.slice(0, 6).includes(t.id));
        if (candidates.length > 0) {
          nextIdx = candidates[Math.floor(Math.random() * candidates.length)].i;
        } else {
          nextIdx = (cur + 1) % q.length;
        }
      } else if (cur >= 0 && cur + 1 < q.length) {
        nextIdx = cur + 1;
      } else if (playback.repeat_mode === "all") {
        nextIdx = 0;
      }

      if (nextIdx !== null && q[nextIdx]) {
        await playTrack(q[nextIdx], q);
        return;
      }
    }

    // 2. Smart Radio Auto-Next: pick a genuinely different, random song with the SAME THEME / ARTIST!
    if (current) {
      const normalize = (s: string) =>
        s
          .toLowerCase()
          .replace(/\(official.*?\)|\[.*?\]|\|.*$/gi, "")
          .replace(/official|m\/v|mv|lyrics?|video|audio|hd|4k/gi, "")
          .replace(/[^\p{L}\p{N}\s]/gu, " ")
          .replace(/\s+/g, " ")
          .trim();

      const currentNormTitle = normalize(current.title);
      const currentCoreWords = currentNormTitle
        .split(" ")
        .filter((w) => w.length >= 2);

      // Checks if candidate is just another upload/remix/lyrics video of the exact same song
      const isSameSongVariant = (candidateTitle: string) => {
        const candNorm = normalize(candidateTitle);
        if (!candNorm || !currentNormTitle) return false;
        if (candNorm.includes(currentNormTitle) || currentNormTitle.includes(candNorm)) {
          return true;
        }
        if (currentCoreWords.length >= 2) {
          const overlap = currentCoreWords.filter((w) => candNorm.includes(w)).length;
          if (overlap / currentCoreWords.length >= 0.7) return true;
        }
        return false;
      };

      const artist = current.artist
        .replace(/official|vevo|topic|channel/gi, "")
        .trim();

      // Rotate diverse radio queries so repeated Next clicks discover fresh songs in the same vibe
      const queries = artist.length >= 2
        ? [
            `${artist} official mv`,
            `nhạc ${artist}`,
            `${artist} playlist hit`,
          ]
        : [`${currentNormTitle.split(" ").slice(0, 2).join(" ")} music`];
      const themeQuery = queries[Math.floor(Math.random() * queries.length)];

      if (current.source_type === "youtube" || get().serverStatus?.online) {
        try {
          const res = await api.searchMusic(themeQuery, 20);
          // Filter out: blocked, already played, same-song variants, and >10 min compilation videos
          const strictPool = res.tracks.items.filter(
            (t) =>
              t.id !== current.id &&
              t.availability !== "BLOCKED" &&
              !playedTrackIds.includes(t.id) &&
              !isSameSongVariant(t.title) &&
              (t.duration_ms === 0 || (t.duration_ms >= 60_000 && t.duration_ms <= 600_000))
          );
          const pool =
            strictPool.length > 0
              ? strictPool
              : res.tracks.items.filter(
                  (t) =>
                    t.id !== current.id &&
                    t.availability !== "BLOCKED" &&
                    !playedTrackIds.includes(t.id)
                );
          if (pool.length > 0) {
            const pick = pool[Math.floor(Math.random() * pool.length)];
            showToast(`Radio · ${pick.title}`);
            // Keep queue focused on single radio flow so every Next discovers a fresh random song
            await playTrack(pick, [pick]);
            return;
          }
        } catch {
          // Fall back to local library below
        }
      }

      // Offline / Local library fallback: pick random track from same artist/genre or library
      try {
        const allLocal = await api.getTracks("local", 150, 0);
        const sameVibe = allLocal.filter(
          (t) =>
            t.id !== current.id &&
            !playedTrackIds.slice(0, 10).includes(t.id) &&
            (t.artist === current.artist || (current.genre && t.genre === current.genre))
        );
        const pool =
          sameVibe.length > 0
            ? sameVibe
            : allLocal.filter((t) => t.id !== current.id);
        if (pool.length > 0) {
          const pick = pool[Math.floor(Math.random() * pool.length)];
          const expandedQueue = [...q, pick];
          showToast(`Auto-Play · ${pick.title}`);
          await playTrack(pick, expandedQueue);
          return;
        }
      } catch {
        // ignore
      }
    }

    // Final fallback to Rust queue
    if (!activeYouTubeTrack) {
      await api.next();
    }
  },

  playPreviousInQueue: async () => {
    const { activeYouTubeTrack, playback, positionMs, playTrack } = get();
    if (!activeYouTubeTrack) {
      await api.previous();
      return;
    }
    if (positionMs > 3000) {
      ytController.seekMs(0);
      set({ positionMs: 0 });
      return;
    }
    const q = playback.queue;
    if (q.length === 0) return;
    const cur = playback.queue_index ?? 0;
    const prevIdx = cur > 0 ? cur - 1 : q.length - 1;
    if (q[prevIdx]) {
      await playTrack(q[prevIdx], q);
    }
  },

  syncYouTubeStatus: (status) => {
    set((s) => ({
      playback: { ...s.playback, playback_status: status },
    }));
    const s = get();
    if (s.activeYouTubeTrack) {
      void emit("yt-mini-sync", {
        track: s.activeYouTubeTrack,
        status,
        positionMs: s.positionMs,
        durationMs: s.playback.duration_ms || s.activeYouTubeTrack.duration_ms || 0,
      });
    }
  },

  syncYouTubeProgress: (posMs, durMs) => {
    set((s) => ({
      positionMs: posMs,
      playback:
        durMs > 0 && durMs !== s.playback.duration_ms
          ? { ...s.playback, duration_ms: durMs }
          : s.playback,
    }));
    const s = get();
    if (s.activeYouTubeTrack) {
      void emit("yt-mini-sync", {
        track: s.activeYouTubeTrack,
        status: s.playback.playback_status,
        positionMs: posMs,
        durationMs: durMs || s.playback.duration_ms || s.activeYouTubeTrack.duration_ms || 0,
      });
    }
  },

  clearYouTubeTrack: () => {
    ytController.stop();
    set({ activeYouTubeTrack: null });
    void emit("yt-mini-sync", {
      track: null,
      status: "stopped",
      positionMs: 0,
      durationMs: 0,
    });
  },

  toggleFavorite: async (track) => {
    try {
      const nextFav = await api.toggleFavorite(track);
      set((s) => {
        const cur = s.playback.current_track;
        const yt = s.activeYouTubeTrack;
        const updatedYt =
          yt && yt.id === track.id ? { ...yt, is_favorite: nextFav } : yt;
        const updatedCur =
          cur && cur.id === track.id ? { ...cur, is_favorite: nextFav } : cur;
        return {
          activeYouTubeTrack: updatedYt,
          playback: {
            ...s.playback,
            current_track: updatedCur,
          },
        };
      });
      const st = get();
      if (st.activeYouTubeTrack && st.activeYouTubeTrack.id === track.id) {
        void emit("yt-mini-sync", {
          track: st.activeYouTubeTrack,
          status: st.playback.playback_status,
          positionMs: st.positionMs,
          durationMs:
            st.playback.duration_ms || st.activeYouTubeTrack.duration_ms || 0,
        });
      }
    } catch (err) {
      get().showToast(String(err));
    }
  },

  showToast: (msg) => {
    set({ toast: msg });
    window.setTimeout(() => {
      if (get().toast === msg) {
        set({ toast: null });
      }
    }, 3500);
  },

  bumpLibrary: () => set((s) => ({ libraryRevision: s.libraryRevision + 1 })),
}));
