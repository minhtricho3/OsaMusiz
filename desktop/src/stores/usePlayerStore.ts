import { create } from "zustand";
import { listen } from "@tauri-apps/api/event";
import { api } from "@/services/api";
import type {
  AppSettings,
  NavRoute,
  PlaybackStateSnapshot,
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

  initListeners: () => Promise<() => void>;
  setRoute: (route: NavRoute, playlistId?: string | null) => void;
  setRightPanel: (panel: "none" | "queue" | "lyrics" | "eq") => void;
  toggleRightPanel: (panel: "queue" | "lyrics" | "eq") => void;
  setFullscreenLyrics: (open: boolean) => void;
  loadSettings: () => Promise<void>;
  updateSettings: (patch: Partial<AppSettings>) => Promise<void>;
  playTrack: (track: Track, queue?: Track[]) => Promise<void>;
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

  initListeners: async () => {
    try {
      const [snap, settings] = await Promise.all([
        api.getPlaybackState(),
        api.getSettings(),
      ]);
      set({ playback: snap, positionMs: snap.current_position_ms, settings });
    } catch {
      // Ignore if running outside Tauri during static preview
    }

    const unlistenState = await listen<PlaybackStateSnapshot>(
      "playback-state",
      (ev) => {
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
      get().showToast("This track is unavailable for streaming on SoundCloud.");
      return;
    }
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
