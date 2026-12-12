import React, { useEffect, useRef, useState } from "react";
import {
  MoreHorizontal,
  Play,
  ListPlus,
  Heart,
  ExternalLink,
  FolderPlus,
  Share2,
} from "lucide-react";
import { api } from "@/services/api";
import { usePlayerStore } from "@/stores/usePlayerStore";
import type { Playlist, Track } from "@/types";

interface TrackMenuProps {
  track: Track;
  queueContext?: Track[];
}

export const TrackMenu: React.FC<TrackMenuProps> = ({ track, queueContext }) => {
  const [open, setOpen] = useState(false);
  const [playlists, setPlaylists] = useState<Playlist[]>([]);
  const [showPlaylists, setShowPlaylists] = useState(false);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const playTrack = usePlayerStore((s) => s.playTrack);
  const toggleFavorite = usePlayerStore((s) => s.toggleFavorite);
  const showToast = usePlayerStore((s) => s.showToast);

  useEffect(() => {
    if (!open) return;
    const onDocClick = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) {
        setOpen(false);
        setShowPlaylists(false);
      }
    };
    document.addEventListener("mousedown", onDocClick);
    return () => document.removeEventListener("mousedown", onDocClick);
  }, [open]);

  const openPlaylistPicker = async () => {
    const pls = await api.getPlaylists();
    setPlaylists(pls);
    setShowPlaylists(true);
  };

  return (
    <div ref={menuRef} className="relative" onClick={(e) => e.stopPropagation()}>
      <button
        onClick={() => setOpen((o) => !o)}
        title="More options"
        className="p-1.5 rounded-lg text-[#A0A0A0] hover:text-white hover:bg-white/[0.08] transition-colors cursor-pointer"
      >
        <MoreHorizontal size={16} />
      </button>

      {open && (
        <div className="absolute right-0 top-8 z-50 w-48 rounded-xl bg-[#161616] border border-white/[0.1] shadow-2xl py-1.5 text-[12.5px]">
          <button
            onClick={() => {
              setOpen(false);
              void playTrack(track, queueContext);
            }}
            className="w-full px-3 py-2 flex items-center gap-2.5 text-white/90 hover:bg-white/[0.07] cursor-pointer"
          >
            <Play size={14} /> Play Now
          </button>

          <button
            onClick={() => {
              setOpen(false);
              void api.addToQueue(track);
              showToast(`Added "${track.title}" to queue`);
            }}
            className="w-full px-3 py-2 flex items-center gap-2.5 text-white/90 hover:bg-white/[0.07] cursor-pointer"
          >
            <ListPlus size={14} /> Add to Queue
          </button>

          <button
            onClick={() => {
              setOpen(false);
              void toggleFavorite(track);
            }}
            className="w-full px-3 py-2 flex items-center gap-2.5 text-white/90 hover:bg-white/[0.07] cursor-pointer"
          >
            <Heart
              size={14}
              className={track.is_favorite ? "text-[#D8F5C4]" : ""}
              fill={track.is_favorite ? "#D8F5C4" : "none"}
            />
            {track.is_favorite ? "Remove Favorite" : "Add to Favorites"}
          </button>

          <button
            onClick={() => void openPlaylistPicker()}
            className="w-full px-3 py-2 flex items-center gap-2.5 text-white/90 hover:bg-white/[0.07] cursor-pointer"
          >
            <FolderPlus size={14} /> Add to Playlist
          </button>

          {showPlaylists && (
            <div className="border-t border-white/[0.08] mt-1 pt-1 max-h-36 overflow-y-auto">
              {playlists.length === 0 ? (
                <div className="px-3 py-1.5 text-[#A0A0A0] text-[11.5px]">
                  No playlists yet
                </div>
              ) : (
                playlists.map((pl) => (
                  <button
                    key={pl.id}
                    onClick={async () => {
                      await api.addTrackToPlaylist(pl.id, track);
                      showToast(`Added to "${pl.name}"`);
                      setOpen(false);
                      setShowPlaylists(false);
                    }}
                    className="w-full px-3 py-1.5 text-left text-white/80 hover:text-[#D8F5C4] hover:bg-white/[0.06] truncate cursor-pointer"
                  >
                    + {pl.name}
                  </button>
                ))
              )}
            </div>
          )}

          {track.permalink_url && (
            <>
              <button
                onClick={() => {
                  setOpen(false);
                  void navigator.clipboard.writeText(track.permalink_url!);
                  showToast("Copied track link to clipboard!");
                }}
                className="w-full px-3 py-2 flex items-center gap-2.5 text-white/90 hover:bg-white/[0.07] border-t border-white/[0.08] mt-1 cursor-pointer"
              >
                <Share2 size={14} /> Copy Share Link
              </button>
              <button
                onClick={() => {
                  setOpen(false);
                  void api.openExternalUrl(track.permalink_url!);
                }}
                className="w-full px-3 py-2 flex items-center gap-2.5 text-[#D8F5C4] hover:bg-white/[0.07] cursor-pointer"
              >
                <ExternalLink size={14} /> Open Source Link
              </button>
            </>
          )}
        </div>
      )}
    </div>
  );
};
