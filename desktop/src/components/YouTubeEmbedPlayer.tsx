import React from "react";
import { X, ExternalLink, Youtube } from "lucide-react";
import { usePlayerStore } from "@/stores/usePlayerStore";
import { api } from "@/services/api";

/**
 * Official YouTube IFrame Player embed for YouTube Music search results.
 * Respects YouTube Terms of Service and never extracts or bypasses streams.
 */
export const YouTubeEmbedPlayer: React.FC = () => {
  const track = usePlayerStore((s) => s.activeYouTubeTrack);
  const clearYouTubeTrack = usePlayerStore((s) => s.clearYouTubeTrack);

  if (!track) return null;

  const embedUrl = `https://www.youtube.com/embed/${encodeURIComponent(
    track.source_id
  )}?autoplay=1&rel=0&modestbranding=1`;

  return (
    <div className="fixed bottom-24 right-6 z-40 w-[340px] rounded-2xl bg-[#111111] border border-white/[0.12] shadow-2xl overflow-hidden">
      <div className="px-3.5 py-2.5 bg-[#0C0C0C] border-b border-white/[0.08] flex items-center justify-between gap-2">
        <div className="flex items-center gap-2 min-w-0">
          <Youtube size={16} className="text-red-400 shrink-0" />
          <div className="min-w-0">
            <div className="text-[12.5px] font-semibold text-white truncate">
              {track.title}
            </div>
            <div className="text-[11px] text-[#A0A0A0] truncate">
              {track.artist} · YouTube Music
            </div>
          </div>
        </div>
        <div className="flex items-center gap-1 shrink-0">
          {track.permalink_url && (
            <button
              onClick={() => void api.openExternalUrl(track.permalink_url!)}
              title="Open on YouTube Music"
              className="p-1.5 rounded-lg text-[#A0A0A0] hover:text-[#D8F5C4] cursor-pointer"
            >
              <ExternalLink size={14} />
            </button>
          )}
          <button
            onClick={clearYouTubeTrack}
            title="Close YouTube Player"
            className="p-1.5 rounded-lg text-[#A0A0A0] hover:text-white cursor-pointer"
          >
            <X size={15} />
          </button>
        </div>
      </div>

      <div className="w-full aspect-video bg-black">
        <iframe
          key={track.source_id}
          src={embedUrl}
          title={track.title}
          allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture"
          allowFullScreen
          className="w-full h-full border-0"
        />
      </div>
    </div>
  );
};
