import React, { useEffect, useRef, useState } from "react";
import {
  Search,
  X,
  Play,
  ListPlus,
  ExternalLink,
  Loader2,
  Clock,
  Disc3,
  WifiOff,
  CheckCircle2,
} from "lucide-react";
import { Artwork } from "@/components/Artwork";
import { TrackMenu } from "@/components/TrackMenu";
import { usePlayerStore } from "@/stores/usePlayerStore";
import { api, formatDuration } from "@/services/api";
import type { SearchResults, Track } from "@/types";

export const SearchPage: React.FC = () => {
  const [query, setQuery] = useState("");
  const [results, setResults] = useState<SearchResults | null>(null);
  const [recentSearches, setRecentSearches] = useState<string[]>([]);
  const [loading, setLoading] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  const reqIdRef = useRef(0);
  const playTrack = usePlayerStore((s) => s.playTrack);
  const showToast = usePlayerStore((s) => s.showToast);
  const serverStatus = usePlayerStore((s) => s.serverStatus);
  const setRoute = usePlayerStore((s) => s.setRoute);

  useEffect(() => {
    void api.getRecentSearches().then(setRecentSearches);
  }, []);

  // Debounced search with stale request cancellation
  useEffect(() => {
    const q = query.trim();
    if (!q) {
      setResults(null);
      setLoading(false);
      return;
    }

    const reqId = ++reqIdRef.current;
    setLoading(true);
    const timer = window.setTimeout(async () => {
      try {
        const res = await api.searchMusic(q, 20);
        if (reqId === reqIdRef.current) {
          setResults(res);
          void api.getRecentSearches().then(setRecentSearches);
        }
      } catch (err) {
        if (reqId === reqIdRef.current) {
          showToast(String(err));
        }
      } finally {
        if (reqId === reqIdRef.current) {
          setLoading(false);
        }
      }
    }, 350);

    return () => window.clearTimeout(timer);
  }, [query]);

  const handleLoadMore = async () => {
    const nextHref = results?.tracks.next_href;
    if (!nextHref || loadingMore) return;
    setLoadingMore(true);
    try {
      const next = await api.searchSoundCloudNext(nextHref, query.trim());
      setResults((prev) =>
        prev
          ? {
              ...prev,
              tracks: {
                items: [...prev.tracks.items, ...next.items],
                next_href: next.next_href,
                total: next.total,
              },
            }
          : prev
      );
    } catch (err) {
      showToast(String(err));
    } finally {
      setLoadingMore(false);
    }
  };

  const renderAvailability = (track: Track) => {
    if (track.availability === "PREVIEW") {
      return (
        <span className="px-2 py-0.5 rounded-full text-[10.5px] font-medium bg-amber-400/15 text-amber-300 border border-amber-400/25">
          Preview
        </span>
      );
    }
    if (track.availability === "BLOCKED") {
      return (
        <span className="px-2 py-0.5 rounded-full text-[10.5px] font-medium bg-red-500/15 text-red-300 border border-red-500/25">
          Unavailable
        </span>
      );
    }
    return (
      <span className="px-2 py-0.5 rounded-full text-[10.5px] font-medium bg-[#D8F5C4]/12 text-[#D8F5C4] border border-[#D8F5C4]/25">
        Playable
      </span>
    );
  };

  return (
    <div className="flex flex-col gap-6 pb-10">
      {/* Search Bar */}
      <div className="flex flex-col gap-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <h1 className="text-[26px] font-bold text-white tracking-tight">Search</h1>
          <button
            onClick={() => setRoute("settings")}
            className={`inline-flex items-center gap-2 px-3 py-1.5 rounded-full text-[12px] font-medium border cursor-pointer transition-colors ${
              serverStatus?.online
                ? "bg-[#D8F5C4]/10 border-[#D8F5C4]/25 text-[#D8F5C4]"
                : "bg-red-500/10 border-red-500/20 text-red-300 hover:bg-red-500/15"
            }`}
          >
            {serverStatus?.online ? (
              <>
                <CheckCircle2 size={13} /> Server Connected (Online Search Ready)
              </>
            ) : (
              <>
                <WifiOff size={13} /> Server Offline (Local Search Only — Configure Server)
              </>
            )}
          </button>
        </div>
        <div className="relative max-w-2xl">
          <Search
            size={18}
            className="absolute left-4 top-1/2 -translate-y-1/2 text-[#A0A0A0]"
          />
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search tracks, artists, playlists across Local, YouTube Music & SoundCloud..."
            autoFocus
            className="w-full h-12 pl-11 pr-10 rounded-2xl bg-[#111111] border border-white/[0.1] focus:border-[#D8F5C4]/50 focus:outline-none text-[14px] text-white placeholder:text-[#707070] transition-colors"
          />
          {query && (
            <button
              onClick={() => setQuery("")}
              className="absolute right-3.5 top-1/2 -translate-y-1/2 p-1 rounded-full text-[#A0A0A0] hover:text-white cursor-pointer"
            >
              <X size={16} />
            </button>
          )}
        </div>
      </div>

      {/* Recent Searches */}
      {!query && recentSearches.length > 0 && (
        <section className="flex flex-col gap-3">
          <div className="flex items-center justify-between max-w-2xl">
            <span className="text-[13px] font-semibold text-white/80 flex items-center gap-2">
              <Clock size={14} className="text-[#D8F5C4]" /> Recent Searches
            </span>
            <button
              onClick={async () => {
                await api.clearRecentSearches();
                setRecentSearches([]);
              }}
              className="text-[12px] text-[#A0A0A0] hover:text-white cursor-pointer"
            >
              Clear
            </button>
          </div>
          <div className="flex flex-wrap gap-2 max-w-2xl">
            {recentSearches.map((q) => (
              <button
                key={q}
                onClick={() => setQuery(q)}
                className="px-3.5 py-1.5 rounded-full bg-[#111111] hover:bg-white/[0.08] border border-white/[0.08] text-[12.5px] text-white/85 cursor-pointer transition-colors"
              >
                {q}
              </button>
            ))}
          </div>
        </section>
      )}

      {loading && (
        <div className="flex items-center gap-2.5 text-[#A0A0A0] text-[13.5px] py-8">
          <Loader2 size={18} className="animate-spin text-[#D8F5C4]" />
          Searching library & SoundCloud...
        </div>
      )}

      {!loading && results && (
        <div className="flex flex-col gap-8">
          {/* Tracks */}
          <section className="flex flex-col gap-3">
            <h2 className="text-[17px] font-bold text-white">
              Tracks ({results.tracks.items.length})
            </h2>
            {results.tracks.items.length === 0 ? (
              <div className="p-6 rounded-2xl bg-[#111111] border border-white/[0.07] text-[13px] text-[#A0A0A0]">
                No matching tracks found. Make sure local folders are imported or SoundCloud is connected in Settings.
              </div>
            ) : (
              <div className="flex flex-col gap-1.5">
                {results.tracks.items.map((track) => (
                  <div
                    key={track.id}
                    onClick={() => {
                      if (track.availability !== "BLOCKED") {
                        void playTrack(track, results.tracks.items);
                      }
                    }}
                    className="group flex items-center gap-3.5 p-2.5 rounded-xl bg-[#111111]/70 hover:bg-[#171717] border border-white/[0.05] transition-colors cursor-pointer"
                  >
                    <Artwork
                      artworkPath={track.artwork_path}
                      artworkUrl={track.artwork_url}
                      alt={track.title}
                      className="w-11 h-11 rounded-lg"
                    />
                    <div className="min-w-0 flex-1">
                      <div className="text-[13.5px] font-medium text-white truncate">
                        {track.title}
                      </div>
                      <div className="text-[12px] text-[#A0A0A0] truncate">
                        {track.artist}
                      </div>
                    </div>

                    <span className="px-2 py-0.5 rounded-md text-[10.5px] uppercase tracking-wider bg-white/[0.06] text-white/70">
                      {track.source_type === "youtube"
                        ? "YouTube Music"
                        : track.source_type === "soundcloud"
                        ? "SoundCloud"
                        : "Local"}
                    </span>

                    {renderAvailability(track)}

                    <span className="text-[12px] tabular-nums text-[#A0A0A0] w-11 text-right">
                      {formatDuration(track.duration_ms)}
                    </span>

                    <div className="flex items-center gap-1" onClick={(e) => e.stopPropagation()}>
                      {track.availability === "BLOCKED" && track.permalink_url ? (
                        <button
                          onClick={() => void api.openExternalUrl(track.permalink_url!)}
                          title="Open on SoundCloud"
                          className="p-1.5 rounded-lg text-[#D8F5C4] hover:bg-white/[0.08] cursor-pointer"
                        >
                          <ExternalLink size={15} />
                        </button>
                      ) : (
                        <>
                          <button
                            onClick={() => void playTrack(track, results.tracks.items)}
                            title="Play"
                            className="p-1.5 rounded-lg text-[#D8F5C4] hover:bg-[#D8F5C4]/15 cursor-pointer"
                          >
                            <Play size={15} fill="currentColor" />
                          </button>
                          <button
                            onClick={() => {
                              void api.addToQueue(track);
                              showToast(`Added "${track.title}" to queue`);
                            }}
                            title="Add to Queue"
                            className="p-1.5 rounded-lg text-[#A0A0A0] hover:text-white hover:bg-white/[0.08] cursor-pointer"
                          >
                            <ListPlus size={15} />
                          </button>
                        </>
                      )}
                      <TrackMenu track={track} queueContext={results.tracks.items} />
                    </div>
                  </div>
                ))}

                {/* Pagination strictly via API next_href */}
                {results.tracks.next_href && (
                  <div className="pt-3 flex justify-center">
                    <button
                      onClick={() => void handleLoadMore()}
                      disabled={loadingMore}
                      className="inline-flex items-center gap-2 px-5 py-2 rounded-full bg-white/[0.07] hover:bg-white/[0.12] text-[13px] font-medium text-white cursor-pointer disabled:opacity-50"
                    >
                      {loadingMore && <Loader2 size={14} className="animate-spin" />}
                      Load More Results
                    </button>
                  </div>
                )}
              </div>
            )}
          </section>

          {/* Artists */}
          {results.artists.length > 0 && (
            <section className="flex flex-col gap-3">
              <h2 className="text-[17px] font-bold text-white">Artists</h2>
              <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-5 gap-4">
                {results.artists.map((artist) => (
                  <div
                    key={artist.id}
                    onClick={() => {
                      if (artist.permalink_url) {
                        void api.openExternalUrl(artist.permalink_url);
                      }
                    }}
                    className="p-4 rounded-2xl bg-[#111111] border border-white/[0.06] hover:bg-[#171717] flex flex-col items-center gap-2.5 text-center cursor-pointer"
                  >
                    <Artwork
                      artworkUrl={artist.artwork_url}
                      alt={artist.name}
                      className="w-20 h-20 rounded-full"
                      iconSize={26}
                    />
                    <div className="text-[13px] font-semibold text-white truncate w-full">
                      {artist.name}
                    </div>
                    <div className="text-[11px] text-[#A0A0A0]">
                      {artist.track_count} tracks · {artist.source_type}
                    </div>
                  </div>
                ))}
              </div>
            </section>
          )}

          {/* Playlists */}
          {results.playlists.length > 0 && (
            <section className="flex flex-col gap-3">
              <h2 className="text-[17px] font-bold text-white">Playlists</h2>
              <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 gap-4">
                {results.playlists.map((pl) => (
                  <div
                    key={pl.id}
                    onClick={() => {
                      if (pl.permalink_url) void api.openExternalUrl(pl.permalink_url);
                    }}
                    className="p-3.5 rounded-2xl bg-[#111111] border border-white/[0.06] hover:bg-[#171717] flex items-center gap-3 cursor-pointer"
                  >
                    <Artwork
                      artworkPath={pl.artwork_path}
                      artworkUrl={pl.artwork_url}
                      alt={pl.name}
                      className="w-12 h-12 rounded-xl"
                    />
                    <div className="min-w-0">
                      <div className="text-[13px] font-semibold text-white truncate">
                        {pl.name}
                      </div>
                      <div className="text-[11.5px] text-[#A0A0A0]">
                        {pl.track_count} tracks
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            </section>
          )}
        </div>
      )}

      {!query && recentSearches.length === 0 && (
        <div className="py-16 text-center text-[#A0A0A0] flex flex-col items-center gap-3">
          <Disc3 size={38} className="text-white/15" />
          <p className="text-[14px]">
            Type a song, artist, or genre to search your local library and SoundCloud.
          </p>
        </div>
      )}
    </div>
  );
};
