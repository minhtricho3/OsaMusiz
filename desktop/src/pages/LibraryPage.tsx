import React, { useEffect, useState } from "react";
import {
  Play,
  Heart,
  FolderPlus,
  Plus,
  Trash2,
  ListMusic,
  ArrowLeft,
  RefreshCw,
} from "lucide-react";
import { Artwork } from "@/components/Artwork";
import { TrackMenu } from "@/components/TrackMenu";
import { usePlayerStore } from "@/stores/usePlayerStore";
import { api, formatDuration } from "@/services/api";
import type { Album, Artist, Playlist, Track } from "@/types";

export type LibraryTab =
  | "all"
  | "local"
  | "albums"
  | "artists"
  | "playlists"
  | "favorites"
  | "recent";

interface LibraryPageProps {
  initialTab?: LibraryTab;
  title?: string;
}

const TABS: { id: LibraryTab; label: string }[] = [
  { id: "all", label: "All Music" },
  { id: "local", label: "Local Music" },
  { id: "albums", label: "Albums" },
  { id: "artists", label: "Artists" },
  { id: "playlists", label: "Playlists" },
  { id: "favorites", label: "Favorites" },
  { id: "recent", label: "Recently Played" },
];

export const LibraryPage: React.FC<LibraryPageProps> = ({
  initialTab = "all",
  title = "Library",
}) => {
  const [tab, setTab] = useState<LibraryTab>(initialTab);
  const [tracks, setTracks] = useState<Track[]>([]);
  const [albums, setAlbums] = useState<Album[]>([]);
  const [artists, setArtists] = useState<Artist[]>([]);
  const [playlists, setPlaylists] = useState<Playlist[]>([]);
  const [selectedPlaylist, setSelectedPlaylist] = useState<Playlist | null>(null);
  const [playlistTracks, setPlaylistTracks] = useState<Track[]>([]);
  const [newPlName, setNewPlName] = useState("");
  const [scanning, setScanning] = useState(false);

  const libraryRevision = usePlayerStore((s) => s.libraryRevision);
  const activePlaylistId = usePlayerStore((s) => s.activePlaylistId);
  const currentTrackId = usePlayerStore((s) => s.playback.current_track?.id);
  const playTrack = usePlayerStore((s) => s.playTrack);
  const toggleFavorite = usePlayerStore((s) => s.toggleFavorite);
  const showToast = usePlayerStore((s) => s.showToast);

  useEffect(() => {
    setTab(initialTab);
    setSelectedPlaylist(null);
  }, [initialTab]);

  useEffect(() => {
    let active = true;
    const load = async () => {
      if (tab === "all") {
        const res = await api.getTracks(null, 500, 0);
        if (active) setTracks(res);
      } else if (tab === "local") {
        const res = await api.getTracks("local", 500, 0);
        if (active) setTracks(res);
      } else if (tab === "favorites") {
        const res = await api.getFavorites();
        if (active) setTracks(res);
      } else if (tab === "recent") {
        const res = await api.getRecentlyPlayed(100);
        if (active) setTracks(res);
      } else if (tab === "albums") {
        const res = await api.getAlbums();
        if (active) setAlbums(res);
      } else if (tab === "artists") {
        const res = await api.getArtists();
        if (active) setArtists(res);
      } else if (tab === "playlists") {
        const res = await api.getPlaylists();
        if (active) {
          setPlaylists(res);
          if (activePlaylistId) {
            const found = res.find((p) => p.id === activePlaylistId);
            if (found) {
              setSelectedPlaylist(found);
              const pts = await api.getPlaylistTracks(found.id);
              if (active) setPlaylistTracks(pts);
            }
          }
        }
      }
    };
    void load();
    return () => {
      active = false;
    };
  }, [tab, libraryRevision, activePlaylistId]);

  const openPlaylist = async (pl: Playlist) => {
    setSelectedPlaylist(pl);
    const pts = await api.getPlaylistTracks(pl.id);
    setPlaylistTracks(pts);
  };

  const handleCreatePlaylist = async (e: React.FormEvent) => {
    e.preventDefault();
    const trimmed = newPlName.trim();
    if (!trimmed) {
      showToast("Please enter a playlist name");
      return;
    }
    try {
      const created = await api.createPlaylist(trimmed);
      setPlaylists((prev) => [created, ...prev]);
      setNewPlName("");
      showToast(`Created playlist "${created.name}"`);
    } catch (err) {
      showToast(String(err));
    }
  };

  const handleImport = async () => {
    setScanning(true);
    try {
      const res = await api.pickAndImportFolder();
      if (res) {
        showToast(`Imported ${res.added} tracks (${res.total_in_library} total)`);
      }
    } catch (err) {
      showToast(String(err));
    } finally {
      setScanning(false);
    }
  };

  const handleRescan = async () => {
    setScanning(true);
    try {
      const res = await api.rescanAllFolders();
      const added = res.reduce((acc, r) => acc + r.added, 0);
      showToast(`Rescan complete (+${added} new tracks)`);
    } catch (err) {
      showToast(String(err));
    } finally {
      setScanning(false);
    }
  };

  const renderTrackTable = (list: Track[], removeFromPlId?: string) => {
    if (list.length === 0) {
      return (
        <div className="py-16 text-center rounded-2xl bg-[#111111] border border-white/[0.06] text-[#A0A0A0] text-[13.5px]">
          No tracks here yet. Import a local folder or save tracks from Search.
        </div>
      );
    }

    return (
      <div className="flex flex-col gap-1">
        <div className="grid grid-cols-[1fr_180px_70px_80px] gap-3 px-3 py-2 text-[11px] uppercase tracking-wider text-[#787878] border-b border-white/[0.06]">
          <span>Track</span>
          <span className="hidden md:block">Album</span>
          <span className="text-right">Time</span>
          <span />
        </div>
        {list.map((t) => {
          const isCurrent = currentTrackId === t.id;
          return (
            <div
              key={t.id}
              onClick={() => void playTrack(t, list)}
              className={`group grid grid-cols-[1fr_180px_70px_80px] items-center gap-3 px-3 py-2 rounded-xl cursor-pointer transition-colors ${
                isCurrent
                  ? "bg-[#D8F5C4]/[0.1] border border-[#D8F5C4]/20"
                  : "hover:bg-white/[0.05] border border-transparent"
              }`}
            >
              <div className="flex items-center gap-3 min-w-0">
                <div className="relative shrink-0">
                  <Artwork
                    artworkPath={t.artwork_path}
                    artworkUrl={t.artwork_url}
                    alt={t.title}
                    className="w-10 h-10 rounded-lg"
                    iconSize={16}
                  />
                  <div className="absolute inset-0 rounded-lg bg-black/55 opacity-0 group-hover:opacity-100 flex items-center justify-center transition-opacity">
                    <Play size={15} fill="#D8F5C4" className="text-[#D8F5C4] ml-0.5" />
                  </div>
                </div>
                <div className="min-w-0">
                  <div
                    className={`text-[13.5px] font-medium truncate ${
                      isCurrent ? "text-[#D8F5C4]" : "text-white"
                    }`}
                  >
                    {t.title}
                  </div>
                  <div className="text-[12px] text-[#A0A0A0] truncate">{t.artist}</div>
                </div>
              </div>

              <div className="hidden md:block text-[12.5px] text-[#A0A0A0] truncate">
                {t.album}
              </div>

              <div className="text-[12px] tabular-nums text-[#A0A0A0] text-right">
                {formatDuration(t.duration_ms)}
              </div>

              <div
                className="flex items-center justify-end gap-1"
                onClick={(e) => e.stopPropagation()}
              >
                <button
                  onClick={() => void toggleFavorite(t)}
                  className={`p-1.5 rounded-lg cursor-pointer ${
                    t.is_favorite ? "text-[#D8F5C4]" : "text-[#A0A0A0] hover:text-white"
                  }`}
                >
                  <Heart size={14} fill={t.is_favorite ? "#D8F5C4" : "none"} />
                </button>
                {removeFromPlId ? (
                  <button
                    onClick={async () => {
                      await api.removeTrackFromPlaylist(removeFromPlId, t.id);
                      const updated = await api.getPlaylistTracks(removeFromPlId);
                      setPlaylistTracks(updated);
                    }}
                    title="Remove from playlist"
                    className="p-1.5 rounded-lg text-[#A0A0A0] hover:text-red-400 cursor-pointer"
                  >
                    <Trash2 size={14} />
                  </button>
                ) : (
                  <TrackMenu track={t} queueContext={list} />
                )}
              </div>
            </div>
          );
        })}
      </div>
    );
  };

  return (
    <div className="flex flex-col gap-6 pb-10">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <h1 className="text-[26px] font-bold text-white tracking-tight">{title}</h1>
        <div className="flex items-center gap-2.5">
          <button
            onClick={() => void handleRescan()}
            disabled={scanning}
            className="inline-flex items-center gap-2 px-3.5 py-2 rounded-xl bg-white/[0.06] hover:bg-white/[0.11] text-[12.5px] font-medium text-white cursor-pointer disabled:opacity-50"
          >
            <RefreshCw size={14} className={scanning ? "animate-spin" : ""} />
            Rescan
          </button>
          <button
            onClick={() => void handleImport()}
            disabled={scanning}
            className="inline-flex items-center gap-2 px-4 py-2 rounded-xl bg-[#D8F5C4] text-[#080808] text-[12.5px] font-semibold hover:brightness-105 cursor-pointer disabled:opacity-50"
          >
            <FolderPlus size={15} />
            Import Folder
          </button>
        </div>
      </div>

      {/* Tabs */}
      {title === "Library" && (
        <div className="flex flex-wrap gap-2 border-b border-white/[0.08] pb-3">
          {TABS.map((t) => (
            <button
              key={t.id}
              onClick={() => {
                setTab(t.id);
                setSelectedPlaylist(null);
              }}
              className={`px-3.5 py-1.5 rounded-full text-[12.5px] font-medium transition-colors cursor-pointer ${
                tab === t.id
                  ? "bg-[#D8F5C4] text-[#080808]"
                  : "bg-white/[0.05] text-[#A0A0A0] hover:text-white hover:bg-white/[0.09]"
              }`}
            >
              {t.label}
            </button>
          ))}
        </div>
      )}

      {/* Track list tabs */}
      {(tab === "all" || tab === "local" || tab === "favorites" || tab === "recent") &&
        renderTrackTable(tracks)}

      {/* Albums grid */}
      {tab === "albums" && (
        <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
          {albums.length === 0 ? (
            <div className="col-span-full py-14 text-center text-[#A0A0A0] text-[13.5px]">
              No albums found.
            </div>
          ) : (
            albums.map((al) => (
              <div
                key={al.id}
                className="p-3.5 rounded-2xl bg-[#111111] border border-white/[0.06] flex flex-col gap-2.5"
              >
                <Artwork
                  artworkPath={al.artwork_path}
                  artworkUrl={al.artwork_url}
                  alt={al.title}
                  className="w-full aspect-square rounded-xl"
                  iconSize={30}
                />
                <div className="min-w-0">
                  <div className="text-[13.5px] font-semibold text-white truncate">
                    {al.title}
                  </div>
                  <div className="text-[12px] text-[#A0A0A0] truncate">
                    {al.artist} · {al.track_count} tracks
                  </div>
                </div>
              </div>
            ))
          )}
        </div>
      )}

      {/* Artists grid */}
      {tab === "artists" && (
        <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
          {artists.length === 0 ? (
            <div className="col-span-full py-14 text-center text-[#A0A0A0] text-[13.5px]">
              No artists found.
            </div>
          ) : (
            artists.map((ar) => (
              <div
                key={ar.id}
                className="p-4 rounded-2xl bg-[#111111] border border-white/[0.06] flex flex-col items-center gap-2.5 text-center"
              >
                <Artwork
                  artworkUrl={ar.artwork_url}
                  alt={ar.name}
                  className="w-20 h-20 rounded-full"
                  iconSize={26}
                />
                <div className="text-[13.5px] font-semibold text-white truncate w-full">
                  {ar.name}
                </div>
                <div className="text-[11.5px] text-[#A0A0A0]">
                  {ar.track_count} track{ar.track_count === 1 ? "" : "s"}
                </div>
              </div>
            ))
          )}
        </div>
      )}

      {/* Playlists */}
      {tab === "playlists" &&
        (selectedPlaylist ? (
          <div className="flex flex-col gap-5">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-3">
                <button
                  onClick={() => setSelectedPlaylist(null)}
                  className="p-2 rounded-xl bg-white/[0.06] hover:bg-white/[0.12] text-white cursor-pointer"
                >
                  <ArrowLeft size={16} />
                </button>
                <div>
                  <h2 className="text-[20px] font-bold text-white">
                    {selectedPlaylist.name}
                  </h2>
                  <p className="text-[12px] text-[#A0A0A0]">
                    {playlistTracks.length} track{playlistTracks.length === 1 ? "" : "s"}
                  </p>
                </div>
              </div>
              {playlistTracks.length > 0 && (
                <button
                  onClick={() => void playTrack(playlistTracks[0], playlistTracks)}
                  className="inline-flex items-center gap-2 px-5 py-2 rounded-full bg-[#D8F5C4] text-[#080808] text-[13px] font-semibold cursor-pointer"
                >
                  <Play size={15} fill="currentColor" /> Play All
                </button>
              )}
            </div>
            {renderTrackTable(playlistTracks, selectedPlaylist.id)}
          </div>
        ) : (
          <div className="flex flex-col gap-5">
            <form onSubmit={handleCreatePlaylist} className="flex gap-2.5 max-w-md">
              <input
                type="text"
                value={newPlName}
                onChange={(e) => setNewPlName(e.target.value)}
                placeholder="New playlist name..."
                className="flex-1 h-10 px-3.5 rounded-xl bg-[#111111] border border-white/[0.1] focus:border-[#D8F5C4]/50 focus:outline-none text-[13px] text-white"
              />
              <button
                type="submit"
                className="inline-flex items-center gap-1.5 px-4 h-10 rounded-xl bg-[#D8F5C4] text-[#080808] text-[13px] font-semibold cursor-pointer"
              >
                <Plus size={15} /> Create
              </button>
            </form>

            <div className="grid grid-cols-1 sm:grid-cols-2 md:grid-cols-3 lg:grid-cols-4 gap-4">
              {playlists.map((pl) => (
                <div
                  key={pl.id}
                  onClick={() => void openPlaylist(pl)}
                  className="group p-4 rounded-2xl bg-[#111111] border border-white/[0.06] hover:bg-[#171717] flex items-center justify-between gap-3 cursor-pointer"
                >
                  <div className="flex items-center gap-3 min-w-0">
                    <div className="w-12 h-12 rounded-xl bg-[#D8F5C4]/10 border border-[#D8F5C4]/20 flex items-center justify-center text-[#D8F5C4] shrink-0">
                      <ListMusic size={20} />
                    </div>
                    <div className="min-w-0">
                      <div className="text-[14px] font-semibold text-white truncate">
                        {pl.name}
                      </div>
                      <div className="text-[12px] text-[#A0A0A0]">
                        {pl.track_count} track{pl.track_count === 1 ? "" : "s"}
                      </div>
                    </div>
                  </div>
                  <button
                    onClick={async (e) => {
                      e.stopPropagation();
                      try {
                        await api.deletePlaylist(pl.id);
                        setPlaylists((prev) => prev.filter((p) => p.id !== pl.id));
                        showToast(`Deleted "${pl.name}"`);
                      } catch (err) {
                        showToast(String(err));
                      }
                    }}
                    title="Delete playlist"
                    className="opacity-0 group-hover:opacity-100 p-1.5 rounded-lg text-[#A0A0A0] hover:text-red-400 cursor-pointer"
                  >
                    <Trash2 size={15} />
                  </button>
                </div>
              ))}
            </div>
          </div>
        ))}
    </div>
  );
};
