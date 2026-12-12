import React, { useEffect, useRef, useState } from "react";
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
import { CrossfadeArtwork } from "@/components/CrossfadeArtwork";
import { usePlayerStore } from "@/stores/usePlayerStore";
import { api } from "@/services/api";
import type { LyricsData, PlaybackStatus, Track } from "@/types";

interface YtMiniSyncPayload {
  track: Track | null;
  status: PlaybackStatus;
  positionMs: number;
  durationMs: number;
}

const SWEEP_GRADIENT =
  "linear-gradient(90deg, #D8F5C4 0%, #D8F5C4 42%, rgba(255,255,255,0.42) 58%, rgba(255,255,255,0.42) 100%)";
const EDGES_FADE =
  "linear-gradient(to right, transparent 0%, black 7%, black 93%, transparent 100%)";

const BreathingDots: React.FC = () => (
  <div className="flex items-center justify-center gap-1.5 h-full">
    {[0, 1, 2].map((i) => (
      <span
        key={i}
        className="osa-dot-breathe w-1.5 h-1.5 rounded-full bg-[#D8F5C4]"
        style={{ animationDelay: `${i * 220}ms` }}
      />
    ))}
  </div>
);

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

  // Smooth 60fps interpolated position clock (runs ONLY while playing -> 0% idle CPU)
  const [smoothPosMs, setSmoothPosMs] = useState(0);
  const anchorRef = useRef({ posMs: 0, perfNow: performance.now() });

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
  const isPlaying = status === "playing";

  useEffect(() => {
    anchorRef.current = { posMs: positionMs, perfNow: performance.now() };
    setSmoothPosMs(positionMs);
  }, [positionMs]);

  useEffect(() => {
    if (!isPlaying) return;
    let rafId = 0;
    const tick = () => {
      const elapsed = performance.now() - anchorRef.current.perfNow;
      setSmoothPosMs(anchorRef.current.posMs + elapsed);
      rafId = requestAnimationFrame(tick);
    };
    rafId = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(rafId);
  }, [isPlaying]);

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

  // Determine current synced lyric line & Braccato-style sweep progress
  let activeIdx = -1;
  if (lyrics?.synced.length) {
    for (let i = 0; i < lyrics.synced.length; i++) {
      if (smoothPosMs >= lyrics.synced[i].time_ms) activeIdx = i;
      else break;
    }
  }

  const currentLine = activeIdx >= 0 ? lyrics!.synced[activeIdx] : null;
  const nextLine =
    activeIdx >= 0 && lyrics?.synced[activeIdx + 1]
      ? lyrics.synced[activeIdx + 1]
      : null;

  let sweepPosPct = 100; // 100% = dim, 0% = fully lit bright
  if (currentLine) {
    const start = currentLine.time_ms;
    const end = nextLine ? nextLine.time_ms : start + 4500;
    const dur = Math.max(300, end - start);
    const frac = Math.max(0, Math.min(1, (smoothPosMs - start) / dur));
    sweepPosPct = (1 - frac) * 100;
  }

  // Auto-scroll long lyric text smoothly inside the tray
  const trayRef = useRef<HTMLDivElement | null>(null);
  const textRef = useRef<HTMLSpanElement | null>(null);
  const [scrollX, setScrollX] = useState(0);

  useEffect(() => {
    if (!trayRef.current || !textRef.current || !currentLine) {
      setScrollX(0);
      return;
    }
    const overflow = textRef.current.scrollWidth - (trayRef.current.clientWidth - 24);
    if (overflow <= 2) {
      setScrollX(0);
      return;
    }
    const progress = (100 - sweepPosPct) / 100;
    // Hold briefly at start and end like desktop-main OverlayLyricsTray
    const eased = Math.max(0, Math.min(1, (progress - 0.12) / 0.76));
    setScrollX(-overflow * eased);
  }, [sweepPosPct, currentLine?.time_ms]);

  const pct = durationMs > 0 ? Math.min(100, (smoothPosMs / durationMs) * 100) : 0;

  const handleDragStart = (e: React.MouseEvent) => {
    if (e.button !== 0) return;
    const target = e.target as HTMLElement;
    if (target.closest("button")) return;
    void getCurrentWindow().startDragging();
  };

  const handlePrev = () => {
    if (isYouTube) void emit("yt-mini-control", "prev");
    else void api.previous();
  };

  const handleToggle = () => {
    if (isYouTube) void emit("yt-mini-control", "toggle");
    else void api.togglePlayPause();
  };

  const handleNext = () => {
    if (isYouTube) void emit("yt-mini-control", "next");
    else void api.next();
  };

  return (
    <div
      onMouseDown={handleDragStart}
      className="w-full h-full p-2 bg-transparent select-none cursor-grab active:cursor-grabbing"
    >
      <div className="w-full h-full rounded-2xl bg-[#0B0B0B]/95 border border-white/[0.12] shadow-2xl flex flex-col justify-between overflow-hidden">
        {/* Top Card Area */}
        <div className="px-3.5 pt-3 pb-2 flex flex-col gap-2">
          <div className="flex items-center gap-3">
            <CrossfadeArtwork
              artworkPath={track?.artwork_path}
              artworkUrl={track?.artwork_url}
              alt={track?.title ?? "OsaMusiz"}
              className="w-11 h-11 rounded-xl pointer-events-none"
              iconSize={18}
            />

            <div key={track?.id ?? "mini-empty"} className="osa-lyric-swap min-w-0 flex-1">
              <div className="text-[13px] font-semibold text-white truncate">
                {track ? track.title : "OsaMusiz"}
              </div>
              <div className="text-[11.5px] text-[#A0A0A0] truncate">
                {track ? track.artist : "Ready to play"}
              </div>
            </div>

            <div className="flex items-center gap-0.5 shrink-0">
              <span title="Drag to move" className="p-1 text-white/30 pointer-events-none">
                <GripHorizontal size={14} />
              </span>
              {track && (
                <button
                  onClick={async () => {
                    if (isYouTube) {
                      setYtSync((prev) =>
                        prev && prev.track
                          ? {
                              ...prev,
                              track: {
                                ...prev.track,
                                is_favorite: !prev.track.is_favorite,
                              },
                            }
                          : prev
                      );
                      void emit("yt-mini-control", "favorite");
                    } else {
                      await toggleFavorite(track);
                    }
                  }}
                  title="Favorite"
                  className={`p-1.5 rounded-lg cursor-pointer transition-transform active:scale-90 ${
                    track.is_favorite ? "text-[#D8F5C4]" : "text-[#A0A0A0] hover:text-white"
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

          {/* Controls + Thin Progress */}
          <div className="flex items-center gap-3">
            <div className="flex items-center gap-1.5 shrink-0">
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

            <div className="flex-1 h-[3px] rounded-full bg-white/[0.1] overflow-hidden pointer-events-none">
              <div
                className="h-full bg-[#D8F5C4]"
                style={{ width: `${pct}%` }}
              />
            </div>
          </div>
        </div>

        {/* Dedicated Full-Width Animated Karaoke Lyrics Tray (desktop-main OverlayLyricsTray style) */}
        <div
          ref={trayRef}
          className="h-[32px] bg-black/80 border-t border-white/[0.07] px-3 flex items-center justify-center overflow-hidden pointer-events-none"
          style={{
            maskImage: EDGES_FADE,
            WebkitMaskImage: EDGES_FADE,
          }}
        >
          {lyrics?.synced.length ? (
            currentLine ? (
              <div
                key={`${track?.id}:${activeIdx}`}
                className="osa-lyric-swap w-full flex items-center justify-center"
              >
                <span
                  ref={textRef}
                  className="whitespace-nowrap text-[12.5px] font-semibold tracking-[-0.01em]"
                  style={{
                    transform: `translateX(${scrollX}px)`,
                    backgroundImage: SWEEP_GRADIENT,
                    backgroundSize: "240% 100%",
                    backgroundPosition: `${sweepPosPct}% 0`,
                    WebkitBackgroundClip: "text",
                    WebkitTextFillColor: "transparent",
                  }}
                >
                  {currentLine.text}
                </span>
              </div>
            ) : (
              <BreathingDots />
            )
          ) : (
            <span className="text-[11px] text-white/30 truncate">
              {track ? "♪ Playing on OsaMusiz" : "Select a song to start"}
            </span>
          )}
        </div>
      </div>
    </div>
  );
};
