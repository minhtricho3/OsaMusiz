import React, { useEffect, useRef, useState } from "react";
import { X, Music } from "lucide-react";
import { Artwork } from "@/components/Artwork";
import { usePlayerStore } from "@/stores/usePlayerStore";
import { api } from "@/services/api";
import type { LyricsData } from "@/types";

export const FullscreenLyrics: React.FC = () => {
  const open = usePlayerStore((s) => s.fullscreenLyrics);
  const setOpen = usePlayerStore((s) => s.setFullscreenLyrics);
  const track = usePlayerStore((s) => s.playback.current_track);
  const positionMs = usePlayerStore((s) => s.positionMs);
  const seekTo = usePlayerStore((s) => s.seekTo);

  const [lyrics, setLyrics] = useState<LyricsData | null>(null);
  const [offsetMs, setOffsetMs] = useState(0);
  const activeRef = useRef<HTMLDivElement | null>(null);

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

  const effectivePos = positionMs + offsetMs;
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

  return (
    <div className="osa-page-enter fixed inset-0 z-50 bg-[#080808]/95 backdrop-blur-2xl flex flex-col">
      {/* Header */}
      <div className="h-16 px-8 flex items-center justify-between border-b border-white/[0.08]">
        <div className="flex items-center gap-3">
          <Artwork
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

      {/* Karaoke Lyrics Body */}
      <div className="flex-1 overflow-y-auto px-10 py-16 flex flex-col items-center">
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
            {lyrics.synced.map((line, i) => {
              const active = i === activeIdx;
              const isPast = i < activeIdx;
              const nextTime =
                lyrics.synced[i + 1]?.time_ms ?? line.time_ms + 4000;
              const lineDur = Math.max(400, nextTime - line.time_ms);
              const progressPct = active
                ? Math.max(0, Math.min(100, ((effectivePos - line.time_ms) / lineDur) * 100))
                : isPast
                ? 100
                : 0;

              return (
                <div
                  key={`${line.time_ms}-${i}`}
                  ref={active ? activeRef : null}
                  onClick={() => void seekTo(Math.max(0, line.time_ms - offsetMs))}
                  className={`cursor-pointer transition-all duration-300 ${
                    active
                      ? "text-[32px] font-bold leading-snug scale-[1.03]"
                      : isPast
                      ? "text-[21px] font-medium text-white/30 hover:text-white/70"
                      : "text-[21px] font-medium text-white/40 hover:text-white/80"
                  }`}
                >
                  {active ? (
                    <span
                      style={{
                        backgroundImage: `linear-gradient(90deg, #D8F5C4 ${progressPct}%, rgba(255,255,255,0.42) ${Math.min(
                          100,
                          progressPct + 8
                        )}%)`,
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
