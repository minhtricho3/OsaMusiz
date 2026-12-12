import { create } from "zustand";
import { listen } from "@tauri-apps/api/event";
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

    return () => {
      unlistenState();
      unlistenPos();
      unlistenVis();
      unlistenLib();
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
      try {
        await api.playTrack(track, finalQueue);
      } catch {
        // Expected YOUTUBE_EMBED signal from Rust backend (records history in SQLite)
      }
      return;
    }
    ytController.stop();
    set({ activeYouTubeTrack: null });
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
    const { activeYouTubeTrack, playback, playTrack } = get();
    if (!activeYouTubeTrack) {
      await api.next();
      return;
    }
    const q = playback.queue;
    if (q.length === 0) return;
    const cur = playback.queue_index ?? 0;

    if (!userTriggered && playback.repeat_mode === "one") {
      ytController.seekMs(0);
      ytController.play();
      return;
    }

    let nextIdx: number | null = null;
    if (playback.shuffle && q.length > 1) {
      nextIdx = Math.floor(Math.random() * q.length);
      if (nextIdx === cur) nextIdx = (cur + 1) % q.length;
    } else if (cur + 1 < q.length) {
      nextIdx = cur + 1;
    } else if (playback.repeat_mode === "all") {
      nextIdx = 0;
    }

    if (nextIdx !== null && q[nextIdx]) {
      await playTrack(q[nextIdx], q);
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

  syncYouTubeStatus: (status) =>
    set((s) => ({
      playback: { ...s.playback, playback_status: status },
    })),

  syncYouTubeProgress: (posMs, durMs) =>
    set((s) => ({
      positionMs: posMs,
      playback:
        durMs > 0 && durMs !== s.playback.duration_ms
          ? { ...s.playback, duration_ms: durMs }
          : s.playback,
    })),

  clearYouTubeTrack: () => {
    ytController.stop();
    set({ activeYouTubeTrack: null });
  },

  toggleFavorite: async (track) => {
    try {
      const nextFav = await api.toggleFavorite(track);
      set((s) => {
        const cur = s.playback.current_track;
        if (cur && cur.id === track.id) {
          return {
            playback: {
              ...s.playback,
              current_track: { ...cur, is_favorite: nextFav },
            },
          };
        }
        return {};
      });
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
