import React, { useEffect, useState } from "react";
import {
  Play,
  SlidersHorizontal,
  Heart,
  FolderPlus,
  Search,
  ListMusic,
} from "lucide-react";
import { Artwork } from "@/components/Artwork";
import { TrackMenu } from "@/components/TrackMenu";
import { usePlayerStore } from "@/stores/usePlayerStore";
import { api, formatDuration } from "@/services/api";
import type { HomeData, Track } from "@/types";

const WAVE_BARS = [
  24, 42, 68, 52, 86, 62, 38, 74, 94, 58, 44, 82, 98, 66, 48, 76, 88, 54, 34, 64,
  78, 46, 30, 56, 40,
];

export const HomePage: React.FC = () => {
  const [data, setData] = useState<HomeData | null>(null);
  const [loading, setLoading] = useState(true);
  const libraryRevision = usePlayerStore((s) => s.libraryRevision);
  const currentTrackId = usePlayerStore((s) => s.playback.current_track?.id);
  const playTrack = usePlayerStore((s) => s.playTrack);
  const toggleFavorite = usePlayerStore((s) => s.toggleFavorite);
  const setRoute = usePlayerStore((s) => s.setRoute);
  const toggleRightPanel = usePlayerStore((s) => s.toggleRightPanel);
  const showToast = usePlayerStore((s) => s.showToast);

  useEffect(() => {
    let active = true;
    void api
      .getHomeData()
      .then((res) => {
        if (active) setData(res);
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [libraryRevision]);

  const allHeroTracks: Track[] =
    data?.listening_now.length
      ? data.listening_now
      : data?.recently_added ?? [];

  const handlePlayAll = () => {
    if (allHeroTracks.length > 0) {
      void playTrack(allHeroTracks[0], allHeroTracks);
    } else {
      showToast("Import a music folder or search SoundCloud to start playing.");
    }
  };

  const handleImport = async () => {
    try {
      const res = await api.pickAndImportFolder();
      if (res) {
        showToast(`Imported ${res.added} new tracks (${res.total_in_library} total)`);
      }
    } catch (err) {
      showToast(String(err));
    }
  };

  const isEmpty =
    !loading &&
    data &&
    data.listening_now.length === 0 &&
    data.jump_back_in.length === 0 &&
    data.most_saved.length === 0 &&
    data.recently_added.length === 0;

  return (
    <div className="flex flex-col gap-9 pb-10">
      {/* HERO SECTION — My Wave reference */}
      <section className="relative overflow-hidden rounded-3xl bg-[#111111] border border-white/[0.08] px-8 py-9 flex items-center justify-between gap-6">
        {/* Subtle pastel-green radial ambient glow */}
        <div
          className="pointer-events-none absolute -top-24 -left-16 w-[380px] h-[300px] rounded-full opacity-25 blur-3xl"
          style={{
            background:
              "radial-gradient(circle, rgba(216,245,196,0.55) 0%, rgba(16,16,16,0) 70%)",
          }}
        />
        <div
          className="pointer-events-none absolute -bottom-24 right-10 w-[340px] h-[260px] rounded-full opacity-15 blur-3xl"
          style={{
            background:
              "radial-gradient(circle, rgba(216,245,196,0.45) 0%, rgba(16,16,16,0) 70%)",
          }}
        />

        <div className="relative z-10 flex flex-col gap-5 max-w-lg">
          <div className="inline-flex items-center gap-2 text-[11.5px] font-medium tracking-wider uppercase text-[#D8F5C4]/80">
            <span className="w-1.5 h-1.5 rounded-full bg-[#D8F5C4]" />
            Personal Mix · OsaMusiz
          </div>

          <h1 className="text-[46px] leading-[1.05] font-bold tracking-tight text-white">
            My <span className="text-[#D8F5C4]">Wave</span>
          </h1>

          <p className="text-[13.5px] text-[#A0A0A0] leading-relaxed">
            Your local Hi-Fi library and SoundCloud stream, unified in one ultra-lightweight desktop player.
          </p>

          <div className="flex items-center gap-3 pt-1">
            <button
              onClick={handlePlayAll}
              className="inline-flex items-center gap-2.5 px-6 py-2.5 rounded-full bg-[#D8F5C4] text-[#080808] text-[13.5px] font-semibold hover:brightness-105 active:scale-[0.98] transition-all cursor-pointer shadow-[0_0_24px_rgba(216,245,196,0.22)]"
            >
              <Play size={16} fill="currentColor" />
              Play All
            </button>

            <button
              onClick={() => toggleRightPanel("eq")}
              className="inline-flex items-center gap-2 px-4 py-2.5 rounded-full bg-white/[0.06] hover:bg-white/[0.11] text-white/90 text-[13px] font-medium border border-white/[0.08] transition-colors cursor-pointer"
            >
              <SlidersHorizontal size={15} />
              Quick Settings
            </button>
          </div>
        </div>

        {/* Decorative Waveform on Right (smooth GPU breathing animation) */}
        <div
          className="relative z-10 hidden md:flex items-center gap-[5px] h-[116px] pr-2"
          aria-hidden="true"
        >
          {WAVE_BARS.map((h, i) => (
            <div
              key={i}
              className="osa-wave-bar w-[5px] rounded-full"
              style={{
                height: `${h}%`,
                animationDelay: `${(i * 90) % 1800}ms`,
                background:
                  i % 4 === 0
                    ? "linear-gradient(180deg, #D8F5C4 0%, rgba(216,245,196,0.2) 100%)"
                    : "linear-gradient(180deg, rgba(216,245,196,0.55) 0%, rgba(255,255,255,0.08) 100%)",
              }}
            />
          ))}
        </div>
      </section>

      {/* Empty Library Onboarding (Real State — No Mock Data) */}
      {isEmpty && (
        <section className="rounded-2xl bg-[#111111] border border-white/[0.08] p-8 flex flex-col sm:flex-row items-center justify-between gap-6">
          <div className="flex flex-col gap-1.5">
            <h2 className="text-[18px] font-semibold text-white">
              Your OsaMusiz library is ready
            </h2>
            <p className="text-[13px] text-[#A0A0A0] max-w-md">
              Import a local music folder (MP3, FLAC, WAV, OGG, AAC) for offline Hi-Fi playback, or search SoundCloud directly.
            </p>
          </div>
          <div className="flex items-center gap-3 shrink-0">
            <button
              onClick={handleImport}
              className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-[#D8F5C4] text-[#080808] text-[13px] font-semibold hover:brightness-105 cursor-pointer"
            >
              <FolderPlus size={16} /> Import Local Folder
            </button>
            <button
              onClick={() => setRoute("search")}
              className="inline-flex items-center gap-2 px-4 py-2.5 rounded-xl bg-white/[0.07] hover:bg-white/[0.12] text-white text-[13px] font-medium cursor-pointer"
            >
              <Search size={16} /> Search SoundCloud
            </button>
          </div>
        </section>
      )}

      {/* LISTENING RIGHT NOW — 3-column grid */}
      {data && data.listening_now.length > 0 && (
        <section className="flex flex-col gap-4">
          <div className="flex items-center justify-between">
            <h2 className="text-[19px] font-bold text-white tracking-tight">
              Listening Right Now
            </h2>
            <button
              onClick={() => setRoute("library")}
              className="text-[12.5px] text-[#A0A0A0] hover:text-[#D8F5C4] transition-colors cursor-pointer"
            >
              View All
            </button>
          </div>

          <div className="grid grid-cols-1 md:grid-cols-2 xl:grid-cols-3 gap-2.5">
            {data.listening_now.slice(0, 9).map((track) => {
              const isPlaying = currentTrackId === track.id;
              return (
                <div
                  key={track.id}
                  onClick={() => void playTrack(track, data.listening_now)}
                  className={`group flex items-center gap-3 p-2.5 rounded-xl border transition-all cursor-pointer ${
                    isPlaying
                      ? "bg-[#D8F5C4]/[0.08] border-[#D8F5C4]/25"
                      : "bg-[#111111]/80 border-white/[0.05] hover:bg-[#171717] hover:border-white/[0.1]"
                  }`}
                >
                  <div className="relative shrink-0">
                    <Artwork
                      artworkPath={track.artwork_path}
                      artworkUrl={track.artwork_url}
                      alt={track.title}
                      className="w-12 h-12 rounded-lg"
                    />
                    <div className="absolute inset-0 rounded-lg bg-black/55 opacity-0 group-hover:opacity-100 flex items-center justify-center transition-opacity">
                      <Play size={18} fill="#D8F5C4" className="text-[#D8F5C4] ml-0.5" />
                    </div>
                  </div>

                  <div className="min-w-0 flex-1">
                    <div
                      className={`text-[13.5px] font-medium truncate ${
                        isPlaying ? "text-[#D8F5C4]" : "text-white"
                      }`}
                    >
                      {track.title}
                    </div>
                    <div className="text-[12px] text-[#A0A0A0] truncate">
                      {track.artist}
                    </div>
                  </div>

                  <button
                    onClick={(e) => {
                      e.stopPropagation();
                      void toggleFavorite(track);
                    }}
                    className={`opacity-0 group-hover:opacity-100 p-1 rounded-lg transition-all cursor-pointer ${
                      track.is_favorite
                        ? "opacity-100 text-[#D8F5C4]"
                        : "text-[#A0A0A0] hover:text-white"
                    }`}
                    title="Favorite"
                  >
                    <Heart
                      size={14}
                      fill={track.is_favorite ? "#D8F5C4" : "none"}
                    />
                  </button>

                  <span className="text-[11.5px] tabular-nums text-[#A0A0A0] shrink-0">
                    {formatDuration(track.duration_ms)}
                  </span>

                  <TrackMenu track={track} queueContext={data.listening_now} />
                </div>
              );
            })}
          </div>
        </section>
      )}

      {/* JUMP BACK IN — Square artwork cards of recently played */}
      {data && data.jump_back_in.length > 0 && (
        <section className="flex flex-col gap-4">
          <div className="flex items-center justify-between">
            <h2 className="text-[19px] font-bold text-white tracking-tight">
              Jump Back In
            </h2>
            <button
              onClick={() => setRoute("recent")}
              className="text-[12.5px] text-[#A0A0A0] hover:text-[#D8F5C4] transition-colors cursor-pointer"
            >
              See History
            </button>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-4">
            {data.jump_back_in.slice(0, 6).map((track) => (
              <div
                key={track.id}
                onClick={() => void playTrack(track, data.jump_back_in)}
                className="osa-card group p-3 rounded-2xl bg-[#111111] border border-white/[0.06] hover:bg-[#171717] hover:border-white/[0.11] cursor-pointer flex flex-col gap-2.5"
              >
                <div className="relative aspect-square w-full overflow-hidden rounded-xl">
                  <Artwork
                    artworkPath={track.artwork_path}
                    artworkUrl={track.artwork_url}
                    alt={track.title}
                    className="w-full h-full rounded-xl"
                    iconSize={28}
                  />
                  <div className="absolute right-2.5 bottom-2.5 w-9 h-9 rounded-full bg-[#D8F5C4] text-[#080808] flex items-center justify-center shadow-lg opacity-0 translate-y-1 group-hover:opacity-100 group-hover:translate-y-0 transition-all">
                    <Play size={16} fill="currentColor" className="ml-0.5" />
                  </div>
                </div>
                <div className="min-w-0">
                  <div className="text-[13px] font-semibold text-white truncate">
                    {track.title}
                  </div>
                  <div className="text-[11.5px] text-[#A0A0A0] truncate">
                    {track.artist}
                  </div>
                </div>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* MOST SAVED — Favorites cards */}
      {data && data.most_saved.length > 0 && (
        <section className="flex flex-col gap-4">
          <div className="flex items-center justify-between">
            <h2 className="text-[19px] font-bold text-white tracking-tight">
              Most Saved
            </h2>
            <button
              onClick={() => setRoute("favorites")}
              className="text-[12.5px] text-[#A0A0A0] hover:text-[#D8F5C4] transition-colors cursor-pointer"
            >
              All Favorites
            </button>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-4">
            {data.most_saved.slice(0, 6).map((track) => (
              <div
                key={track.id}
                onClick={() => void playTrack(track, data.most_saved)}
                className="group p-3 rounded-2xl bg-[#111111] border border-white/[0.06] hover:bg-[#171717] transition-all cursor-pointer flex flex-col gap-2.5"
              >
                <div className="relative aspect-square w-full overflow-hidden rounded-xl">
                  <Artwork
                    artworkPath={track.artwork_path}
                    artworkUrl={track.artwork_url}
                    alt={track.title}
                    className="w-full h-full rounded-xl"
                    iconSize={28}
                  />
                  <div className="absolute right-2.5 bottom-2.5 w-9 h-9 rounded-full bg-[#D8F5C4] text-[#080808] flex items-center justify-center shadow-lg opacity-0 translate-y-1 group-hover:opacity-100 group-hover:translate-y-0 transition-all">
                    <Play size={16} fill="currentColor" className="ml-0.5" />
                  </div>
                </div>
                <div className="min-w-0">
                  <div className="text-[13px] font-semibold text-white truncate">
                    {track.title}
                  </div>
                  <div className="text-[11.5px] text-[#A0A0A0] truncate">
                    {track.artist}
                  </div>
                </div>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* RECENTLY ADDED */}
      {data && data.recently_added.length > 0 && (
        <section className="flex flex-col gap-4">
          <div className="flex items-center justify-between">
            <h2 className="text-[19px] font-bold text-white tracking-tight">
              Recently Added
            </h2>
            <button
              onClick={() => setRoute("library")}
              className="text-[12.5px] text-[#A0A0A0] hover:text-[#D8F5C4] transition-colors cursor-pointer"
            >
              Open Library
            </button>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-4">
            {data.recently_added.slice(0, 6).map((track) => (
              <div
                key={track.id}
                onClick={() => void playTrack(track, data.recently_added)}
                className="group p-3 rounded-2xl bg-[#111111] border border-white/[0.06] hover:bg-[#171717] transition-all cursor-pointer flex flex-col gap-2.5"
              >
                <div className="relative aspect-square w-full overflow-hidden rounded-xl">
                  <Artwork
                    artworkPath={track.artwork_path}
                    artworkUrl={track.artwork_url}
                    alt={track.title}
                    className="w-full h-full rounded-xl"
                    iconSize={28}
                  />
                  <div className="absolute right-2.5 bottom-2.5 w-9 h-9 rounded-full bg-[#D8F5C4] text-[#080808] flex items-center justify-center shadow-lg opacity-0 translate-y-1 group-hover:opacity-100 group-hover:translate-y-0 transition-all">
                    <Play size={16} fill="currentColor" className="ml-0.5" />
                  </div>
                </div>
                <div className="min-w-0">
                  <div className="text-[13px] font-semibold text-white truncate">
                    {track.title}
                  </div>
                  <div className="text-[11.5px] text-[#A0A0A0] truncate">
                    {track.artist}
                  </div>
                </div>
              </div>
            ))}
          </div>
        </section>
      )}

      {/* YOUR PLAYLISTS */}
      {data && data.playlists.length > 0 && (
        <section className="flex flex-col gap-4">
          <div className="flex items-center justify-between">
            <h2 className="text-[19px] font-bold text-white tracking-tight">
              Your Playlists
            </h2>
            <button
              onClick={() => setRoute("playlists")}
              className="text-[12.5px] text-[#A0A0A0] hover:text-[#D8F5C4] transition-colors cursor-pointer"
            >
              Manage
            </button>
          </div>

          <div className="grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 gap-4">
            {data.playlists.slice(0, 5).map((pl) => (
              <div
                key={pl.id}
                onClick={() => setRoute("playlists", pl.id)}
                className="group p-3.5 rounded-2xl bg-[#111111] border border-white/[0.06] hover:bg-[#171717] transition-all cursor-pointer flex items-center gap-3"
              >
                {pl.artwork_path || pl.artwork_url ? (
                  <Artwork
                    artworkPath={pl.artwork_path}
                    artworkUrl={pl.artwork_url}
                    alt={pl.name}
                    className="w-12 h-12 rounded-xl"
                  />
                ) : (
                  <div className="w-12 h-12 rounded-xl bg-[#D8F5C4]/10 border border-[#D8F5C4]/20 flex items-center justify-center text-[#D8F5C4] shrink-0">
                    <ListMusic size={20} />
                  </div>
                )}
                <div className="min-w-0">
                  <div className="text-[13.5px] font-semibold text-white truncate">
                    {pl.name}
                  </div>
                  <div className="text-[11.5px] text-[#A0A0A0]">
                    {pl.track_count} track{pl.track_count === 1 ? "" : "s"}
                  </div>
                </div>
              </div>
            ))}
          </div>
        </section>
      )}
    </div>
  );
};
