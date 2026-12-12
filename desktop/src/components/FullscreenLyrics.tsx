import React, { useEffect, useRef, useState } from "react";
import { X, Music } from "lucide-react";
import { CrossfadeArtwork } from "@/components/CrossfadeArtwork";
import { usePlayerStore } from "@/stores/usePlayerStore";
import { api, resolveArtworkSrc } from "@/services/api";
import type { LyricsData } from "@/types";

const SWEEP_GRADIENT =
  "linear-gradient(90deg, #D8F5C4 0%, #D8F5C4 42%, rgba(255,255,255,0.38) 58%, rgba(255,255,255,0.38) 100%)";

export const FullscreenLyrics: React.FC = () => {
  const open = usePlayerStore((s) => s.fullscreenLyrics);
  const setOpen = usePlayerStore((s) => s.setFullscreenLyrics);
  const track = usePlayerStore((s) => s.playback.current_track);
  const status = usePlayerStore((s) => s.playback.playback_status);
  const positionMs = usePlayerStore((s) => s.positionMs);
  const seekTo = usePlayerStore((s) => s.seekTo);

  const [lyrics, setLyrics] = useState<LyricsData | null>(null);
  const [offsetMs, setOffsetMs] = useState(0);
  const [smoothPosMs, setSmoothPosMs] = useState(0);
  const anchorRef = useRef({ posMs: 0, perfNow: performance.now() });
  const activeRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    anchorRef.current = { posMs: positionMs, perfNow: performance.now() };
    setSmoothPosMs(positionMs);
  }, [positionMs]);

  useEffect(() => {
    if (!open || status !== "playing") return;
    let rafId = 0;
    const tick = () => {
      const elapsed = performance.now() - anchorRef.current.perfNow;
      setSmoothPosMs(anchorRef.current.posMs + elapsed);
      rafId = requestAnimationFrame(tick);
    };
    rafId = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(rafId);
  }, [open, status]);

  useEffect(() => {
    setOffsetMs(0);
    if (!open || !track) return;
    let cancelled = false;
    void api.getTrackLyrics(track).then((d) => {
      if (!cancelled) setLyrics(d);
    });
    return () => {
      cancelled = true;
    };
  }, [open, track?.id]);

  const effectivePos = smoothPosMs + offsetMs;
  let activeIdx = -1;
  if (lyrics?.synced.length) {
    for (let i = 0; i < lyrics.synced.length; i++) {
      if (effectivePos >= lyrics.synced[i].time_ms) activeIdx = i;
      else break;
    }
  }

  useEffect(() => {
    if (open && activeRef.current) {
      activeRef.current.scrollIntoView({ behavior: "smooth", block: "center" });
    }
  }, [activeIdx, open]);

  if (!open) return null;

  const backdropSrc = resolveArtworkSrc(track?.artwork_path, track?.artwork_url);

  return (
    <div className="osa-page-enter fixed inset-0 z-50 bg-[#080808] flex flex-col overflow-hidden">
      {/* Dynamic Blurred Album Art Ambient Backdrop (desktop-main style) */}
      {backdropSrc && (
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-0 overflow-hidden"
        >
          <img
            src={backdropSrc}
            alt=""
            className="w-full h-full object-cover scale-125 blur-[72px] opacity-28 saturate-150 transition-opacity duration-700"
          />
          <div className="absolute inset-0 bg-gradient-to-b from-[#080808]/75 via-[#080808]/65 to-[#080808]/90" />
        </div>
      )}

      {/* Header */}
      <div className="relative z-10 h-16 px-8 flex items-center justify-between border-b border-white/[0.08]">
        <div className="flex items-center gap-3">
          <CrossfadeArtwork
            artworkPath={track?.artwork_path}
            artworkUrl={track?.artwork_url}
            alt={track?.title ?? ""}
            className="w-10 h-10 rounded-lg"
          />
          <div>
            <div className="text-[14px] font-semibold text-white">
              {track?.title ?? "No track playing"}
            </div>
            <div className="text-[12px] text-[#A0A0A0]">
              {track?.artist}
              {lyrics?.source ? ` · ${lyrics.source}` : ""}
            </div>
          </div>
        </div>

        <div className="flex items-center gap-3">
          {lyrics?.synced.length ? (
            <div className="flex items-center gap-1.5 text-[11.5px] bg-white/[0.06] border border-white/[0.08] rounded-full px-3 py-1">
              <span className="text-[#A0A0A0]">Sync</span>
              <button
                onClick={() => setOffsetMs((o) => o - 500)}
                className="px-1.5 rounded hover:bg-white/[0.12] text-white cursor-pointer"
              >
                -0.5s
              </button>
              <span className="tabular-nums text-[#D8F5C4] w-9 text-center">
                {(offsetMs / 1000).toFixed(1)}s
              </span>
              <button
                onClick={() => setOffsetMs((o) => o + 500)}
                className="px-1.5 rounded hover:bg-white/[0.12] text-white cursor-pointer"
              >
                +0.5s
              </button>
            </div>
          ) : null}

          <button
            onClick={() => setOpen(false)}
            className="p-2 rounded-full bg-white/[0.08] text-white hover:bg-white/[0.16] cursor-pointer"
          >
            <X size={18} />
          </button>
        </div>
      </div>

      {/* 60fps Braccato-style Karaoke Lyrics Body */}
      <div className="relative z-10 flex-1 overflow-y-auto px-10 py-16 flex flex-col items-center">
        {!lyrics ? (
          <div className="my-auto text-center text-[#A0A0A0] flex flex-col items-center gap-3">
            <Music size={42} className="text-white/20" />
            <p className="text-[16px]">No lyrics found for this track.</p>
            <p className="text-[13px] text-white/40">
              OsaMusiz automatically searches local .lrc files, embedded tags, and LRCLIB.
            </p>
          </div>
        ) : lyrics.synced.length > 0 ? (
          <div className="max-w-3xl w-full flex flex-col gap-6 text-center">
            {activeIdx === -1 && (
              <div className="flex items-center justify-center gap-2 py-4">
                {[0, 1, 2].map((i) => (
                  <span
                    key={i}
                    className="osa-dot-breathe w-2.5 h-2.5 rounded-full bg-[#D8F5C4]"
                    style={{ animationDelay: `${i * 220}ms` }}
                  />
                ))}
              </div>
            )}
            {lyrics.synced.map((line, i) => {
              const active = i === activeIdx;
              const isPast = i < activeIdx;
              const nextTime =
                lyrics.synced[i + 1]?.time_ms ?? line.time_ms + 4500;
              const lineDur = Math.max(300, nextTime - line.time_ms);
              const frac = active
                ? Math.max(0, Math.min(1, (effectivePos - line.time_ms) / lineDur))
                : isPast
                ? 1
                : 0;
              const sweepPosPct = (1 - frac) * 100;

              return (
                <div
                  key={`${line.time_ms}-${i}`}
                  ref={active ? activeRef : null}
                  onClick={() => void seekTo(Math.max(0, line.time_ms - offsetMs))}
                  className={`cursor-pointer transition-all duration-300 ${
                    active
                      ? "text-[34px] font-bold leading-snug scale-[1.04] drop-shadow-[0_0_24px_rgba(216,245,196,0.28)]"
                      : isPast
                      ? "text-[21px] font-medium text-white/25 hover:text-white/70"
                      : "text-[21px] font-medium text-white/40 hover:text-white/80"
                  }`}
                >
                  {active ? (
                    <span
                      style={{
                        backgroundImage: SWEEP_GRADIENT,
                        backgroundSize: "240% 100%",
                        backgroundPosition: `${sweepPosPct}% 0`,
                        WebkitBackgroundClip: "text",
                        WebkitTextFillColor: "transparent",
                      }}
                    >
                      {line.text}
                    </span>
                  ) : (
                    line.text
                  )}
                </div>
              );
            })}
          </div>
        ) : (
          <pre className="max-w-2xl whitespace-pre-wrap font-sans text-[19px] leading-relaxed text-white/85 text-center">
            {lyrics.plain}
          </pre>
        )}
      </div>
    </div>
  );
};
