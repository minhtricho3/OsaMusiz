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
  const [lyrics, setLyrics] = useState<LyricsData | null>(null);
  const activeRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open || !track) return;
    let cancelled = false;
    void api.getTrackLyrics(track).then((d) => {
      if (!cancelled) setLyrics(d);
    });
    return () => {
      cancelled = true;
    };
  }, [open, track?.id]);

  let activeIdx = -1;
  if (lyrics?.synced.length) {
    for (let i = 0; i < lyrics.synced.length; i++) {
      if (positionMs >= lyrics.synced[i].time_ms) activeIdx = i;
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
    <div className="fixed inset-0 z-50 bg-[#080808]/95 backdrop-blur-2xl flex flex-col">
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
            <div className="text-[12px] text-[#A0A0A0]">{track?.artist}</div>
          </div>
        </div>
        <button
          onClick={() => setOpen(false)}
          className="p-2 rounded-full bg-white/[0.08] text-white hover:bg-white/[0.16] cursor-pointer"
        >
          <X size={18} />
        </button>
      </div>

      <div className="flex-1 overflow-y-auto px-10 py-14 flex flex-col items-center">
        {!lyrics ? (
          <div className="my-auto text-center text-[#A0A0A0] flex flex-col items-center gap-3">
            <Music size={42} className="text-white/20" />
            <p className="text-[16px]">No lyrics found for this track.</p>
            <p className="text-[13px] text-white/40">
              Add a matching .lrc file alongside your audio file for synced lyrics.
            </p>
          </div>
        ) : lyrics.synced.length > 0 ? (
          <div className="max-w-2xl w-full flex flex-col gap-5 text-center">
            {lyrics.synced.map((line, i) => {
              const active = i === activeIdx;
              return (
                <div
                  key={`${line.time_ms}-${i}`}
                  ref={active ? activeRef : null}
                  onClick={() => void api.seek(line.time_ms)}
                  className={`cursor-pointer transition-all duration-200 ${
                    active
                      ? "text-[28px] font-bold text-[#D8F5C4] leading-snug"
                      : "text-[20px] font-medium text-white/35 hover:text-white/75"
                  }`}
                >
                  {line.text}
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
