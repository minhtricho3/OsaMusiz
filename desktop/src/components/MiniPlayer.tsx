import React, { useEffect, useState } from "react";
import {
  Play,
  Pause,
  SkipBack,
  SkipForward,
  Heart,
  Maximize2,
  GripHorizontal,
} from "lucide-react";
import { emit, listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Artwork } from "@/components/Artwork";
import { usePlayerStore } from "@/stores/usePlayerStore";
import { api } from "@/services/api";
import type { LyricsData, PlaybackStatus, Track } from "@/types";

interface YtMiniSyncPayload {
  track: Track | null;
  status: PlaybackStatus;
  positionMs: number;
  durationMs: number;
}

export const MiniPlayer: React.FC = () => {
  const initListeners = usePlayerStore((s) => s.initListeners);
  const localTrack = usePlayerStore((s) => s.playback.current_track);
  const localStatus = usePlayerStore((s) => s.playback.playback_status);
  const localPositionMs = usePlayerStore((s) => s.positionMs);
  const localDurationMs = usePlayerStore(
    (s) => s.playback.duration_ms || s.playback.current_track?.duration_ms || 0
  );
  const toggleFavorite = usePlayerStore((s) => s.toggleFavorite);

  const [ytSync, setYtSync] = useState<YtMiniSyncPayload | null>(null);
  const [lyrics, setLyrics] = useState<LyricsData | null>(null);

  useEffect(() => {
    let cleanup: (() => void) | undefined;
    void initListeners().then((fn) => {
      cleanup = fn;
    });

    let unlistenYt: (() => void) | undefined;
    void listen<YtMiniSyncPayload>("yt-mini-sync", (ev) => {
      setYtSync(ev.payload.track ? ev.payload : null);
    }).then((fn) => {
      unlistenYt = fn;
      // Request immediate snapshot from main window
      void emit("yt-mini-request-sync", null);
    });

    return () => {
      cleanup?.();
      unlistenYt?.();
    };
  }, []);

  const isYouTube = Boolean(ytSync?.track);
  const track = isYouTube ? ytSync!.track : localTrack;
  const status = isYouTube ? ytSync!.status : localStatus;
  const positionMs = isYouTube ? ytSync!.positionMs : localPositionMs;
  const durationMs = isYouTube
    ? ytSync!.durationMs || ytSync!.track?.duration_ms || 0
    : localDurationMs;

  useEffect(() => {
    if (!track) {
      setLyrics(null);
      return;
    }
    let active = true;
    void api.getTrackLyrics(track).then((d) => {
      if (active) setLyrics(d);
    });
    return () => {
      active = false;
    };
  }, [track?.id]);

  let currentLyricLine: string | null = null;
  if (lyrics?.synced.length) {
    for (let i = 0; i < lyrics.synced.length; i++) {
      if (positionMs >= lyrics.synced[i].time_ms) {
        currentLyricLine = lyrics.synced[i].text;
      } else {
        break;
      }
    }
  }

  const pct = durationMs > 0 ? Math.min(100, (positionMs / durationMs) * 100) : 0;
  const isPlaying = status === "playing";

  const handleDragStart = (e: React.MouseEvent) => {
    // Only drag on left-click outside buttons
    if (e.button !== 0) return;
    const target = e.target as HTMLElement;
    if (target.closest("button")) return;
    void getCurrentWindow().startDragging();
  };

  const handlePrev = () => {
    if (isYouTube) {
      void emit("yt-mini-control", "prev");
    } else {
      void api.previous();
    }
  };

  const handleToggle = () => {
    if (isYouTube) {
      void emit("yt-mini-control", "toggle");
    } else {
      void api.togglePlayPause();
    }
  };

  const handleNext = () => {
    if (isYouTube) {
      void emit("yt-mini-control", "next");
    } else {
      void api.next();
    }
  };

  return (
    <div
      onMouseDown={handleDragStart}
      className="w-full h-full p-2 bg-transparent select-none cursor-grab active:cursor-grabbing"
    >
      <div className="w-full h-full rounded-2xl bg-[#0D0D0D]/95 border border-white/[0.12] shadow-2xl px-3.5 py-2.5 flex flex-col justify-between overflow-hidden">
        {/* Top Row: Artwork + Title/Artist + Grip & Restore */}
        <div className="flex items-center gap-3">
          <Artwork
            artworkPath={track?.artwork_path}
            artworkUrl={track?.artwork_url}
            alt={track?.title ?? "OsaMusiz"}
            className="w-11 h-11 rounded-xl pointer-events-none"
            iconSize={18}
          />

          <div className="min-w-0 flex-1">
            <div className="text-[13px] font-semibold text-white truncate">
              {track ? track.title : "OsaMusiz"}
            </div>
            <div className="text-[11.5px] text-[#A0A0A0] truncate">
              {track ? track.artist : "Ready to play"}
            </div>
          </div>

          <div className="flex items-center gap-0.5 shrink-0">
            <span
              title="Drag to move"
              className="p-1 text-white/30 pointer-events-none"
            >
              <GripHorizontal size={14} />
            </span>
            {track && (
              <button
                onClick={() => void toggleFavorite(track)}
                title="Favorite"
                className={`p-1.5 rounded-lg cursor-pointer ${
                  track.is_favorite
                    ? "text-[#D8F5C4]"
                    : "text-[#A0A0A0] hover:text-white"
                }`}
              >
                <Heart size={14} fill={track.is_favorite ? "#D8F5C4" : "none"} />
              </button>
            )}
            <button
              onClick={() => void api.exitMiniPlayer()}
              title="Restore Main Window"
              className="p-1.5 rounded-lg text-[#A0A0A0] hover:text-[#D8F5C4] cursor-pointer"
            >
              <Maximize2 size={14} />
            </button>
          </div>
        </div>

        {/* Bottom row: Controls + Synced Lyric Line */}
        <div className="flex items-center justify-between gap-2 pt-1">
          <div className="flex items-center gap-1.5">
            <button
              onClick={handlePrev}
              title="Previous"
              className="p-1 text-white/80 hover:text-white cursor-pointer"
            >
              <SkipBack size={15} fill="currentColor" />
            </button>
            <button
              onClick={handleToggle}
              title={isPlaying ? "Pause" : "Play"}
              className="w-7 h-7 rounded-full bg-[#D8F5C4] text-[#080808] flex items-center justify-center cursor-pointer"
            >
              {isPlaying ? (
                <Pause size={14} fill="currentColor" />
              ) : (
                <Play size={14} fill="currentColor" className="ml-0.5" />
              )}
            </button>
            <button
              onClick={handleNext}
              title="Next"
              className="p-1 text-white/80 hover:text-white cursor-pointer"
            >
              <SkipForward size={15} fill="currentColor" />
            </button>
          </div>

          <div className="text-[11px] text-[#D8F5C4]/90 truncate text-right flex-1 pointer-events-none">
            {currentLyricLine ?? ""}
          </div>
        </div>

        {/* Thin progress line */}
        <div className="w-full h-[3px] rounded-full bg-white/[0.1] overflow-hidden mt-1 pointer-events-none">
          <div
            className="h-full bg-[#D8F5C4] transition-[width] duration-150"
            style={{ width: `${pct}%` }}
          />
        </div>
      </div>
    </div>
  );
};
