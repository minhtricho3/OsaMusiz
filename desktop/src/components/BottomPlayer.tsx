import React, { useState } from "react";
import {
  Play,
  Pause,
  SkipBack,
  SkipForward,
  Shuffle,
  Repeat,
  Repeat1,
  Heart,
  Volume2,
  Volume1,
  VolumeX,
  ListMusic,
  Sliders,
  Mic2,
  PictureInPicture2,
  Loader2,
  Moon,
} from "lucide-react";
import { CrossfadeArtwork } from "@/components/CrossfadeArtwork";
import { PlayingIndicator } from "@/components/PlayingIndicator";
import { usePlayerStore } from "@/stores/usePlayerStore";
import { api, formatDuration } from "@/services/api";
import type { RepeatMode } from "@/types";

const ProgressBar: React.FC = () => {
  const positionMs = usePlayerStore((s) => s.positionMs);
  const durationMs = usePlayerStore(
    (s) => s.playback.duration_ms || s.playback.current_track?.duration_ms || 0
  );
  const seekTo = usePlayerStore((s) => s.seekTo);
  const [draggingMs, setDraggingMs] = useState<number | null>(null);

  const effectiveMs = draggingMs !== null ? draggingMs : positionMs;
  const pct = durationMs > 0 ? Math.min(100, (effectiveMs / durationMs) * 100) : 0;

  return (
    <div className="flex items-center gap-2.5 w-full max-w-[540px]">
      <span className="text-[11px] tabular-nums text-[#A0A0A0] w-9 text-right select-none">
        {formatDuration(effectiveMs)}
      </span>
      <div className="relative flex-1 flex items-center h-4">
        <div className="w-full h-1 rounded-full bg-white/[0.12] overflow-hidden">
          <div
            className="h-full bg-[#D8F5C4] rounded-full transition-[width] duration-75"
            style={{ width: `${pct}%` }}
          />
        </div>
        <input
          type="range"
          min={0}
          max={Math.max(durationMs, 1)}
          value={Math.min(effectiveMs, Math.max(durationMs, 1))}
          onChange={(e) => setDraggingMs(Number(e.target.value))}
          onMouseUp={() => {
            if (draggingMs !== null) {
              void seekTo(draggingMs);
              setDraggingMs(null);
            }
          }}
          onTouchEnd={() => {
            if (draggingMs !== null) {
              void seekTo(draggingMs);
              setDraggingMs(null);
            }
          }}
          aria-label="Seek track position"
          className="osa-slider absolute inset-0 w-full opacity-0 hover:opacity-100 transition-opacity"
        />
      </div>
      <span className="text-[11px] tabular-nums text-[#A0A0A0] w-9 select-none">
        {formatDuration(durationMs)}
      </span>
    </div>
  );
};

export const BottomPlayer: React.FC = () => {
  const track = usePlayerStore((s) => s.playback.current_track);
  const status = usePlayerStore((s) => s.playback.playback_status);
  const volume = usePlayerStore((s) => s.playback.volume);
  const shuffle = usePlayerStore((s) => s.playback.shuffle);
  const repeatMode = usePlayerStore((s) => s.playback.repeat_mode);
  const rightPanel = usePlayerStore((s) => s.rightPanel);
  const toggleRightPanel = usePlayerStore((s) => s.toggleRightPanel);
  const toggleFavorite = usePlayerStore((s) => s.toggleFavorite);
  const togglePlayPause = usePlayerStore((s) => s.togglePlayPause);
  const setVolume = usePlayerStore((s) => s.setVolume);
  const playNextInQueue = usePlayerStore((s) => s.playNextInQueue);
  const playPreviousInQueue = usePlayerStore((s) => s.playPreviousInQueue);
  const showToast = usePlayerStore((s) => s.showToast);
  const [prevVolume, setPrevVolume] = useState(0.8);
  const [sleepMinsLeft, setSleepMinsLeft] = useState<number | null>(null);

  React.useEffect(() => {
    if (sleepMinsLeft === null) return;
    if (sleepMinsLeft <= 0) {
      setSleepMinsLeft(null);
      if (usePlayerStore.getState().playback.playback_status === "playing") {
        void togglePlayPause();
      }
      showToast("Sleep timer finished · Playback paused");
      return;
    }
    const id = window.setTimeout(() => {
      setSleepMinsLeft((m) => (m !== null ? m - 1 : null));
    }, 60_000);
    return () => window.clearTimeout(id);
  }, [sleepMinsLeft]);

  const cycleSleepTimer = () => {
    const steps = [null, 15, 30, 45, 60];
    const idx = steps.indexOf(sleepMinsLeft);
    const next = steps[(idx + 1) % steps.length];
    setSleepMinsLeft(next);
    showToast(next ? `Sleep timer set: ${next} min` : "Sleep timer off");
  };

  const isPlaying = status === "playing";
  const isLoading = status === "loading" || status === "buffering";

  const cycleRepeat = () => {
    const next: RepeatMode =
      repeatMode === "off" ? "all" : repeatMode === "all" ? "one" : "off";
    void api.setRepeatMode(next);
  };

  const toggleMute = () => {
    if (volume > 0.01) {
      setPrevVolume(volume);
      void setVolume(0);
    } else {
      void setVolume(prevVolume > 0.05 ? prevVolume : 0.8);
    }
  };

  return (
    <footer className="h-[82px] bg-[#0B0B0B] border-t border-white/[0.08] px-5 flex items-center justify-between gap-4 shrink-0 select-none z-20">
      {/* Left: Current Track with Crossfade Cover & Smooth Title Swap */}
      <div className="flex items-center gap-3.5 w-[280px] min-w-0">
        <CrossfadeArtwork
          artworkPath={track?.artwork_path}
          artworkUrl={track?.artwork_url}
          alt={track?.title ?? "No track"}
          className="w-12 h-12 rounded-xl shadow-md"
        />
        <div
          key={track?.id ?? "empty"}
          className="osa-lyric-swap min-w-0 flex-1"
        >
          <div className="text-[13.5px] font-semibold text-white truncate flex items-center gap-2">
            {track && isPlaying && <PlayingIndicator playing={isPlaying} />}
            <span className="truncate">{track ? track.title : "Nothing playing"}</span>
          </div>
          <div className="text-[12px] text-[#A0A0A0] truncate flex items-center gap-1.5">
            <span>{track ? track.artist : "Select a song to start listening"}</span>
            {track?.availability === "PREVIEW" && (
              <span className="text-[10px] px-1.5 py-0.5 rounded bg-[#D8F5C4]/15 text-[#D8F5C4] font-medium">
                Preview
              </span>
            )}
          </div>
        </div>
        {track && (
          <button
            onClick={() => void toggleFavorite(track)}
            title={track.is_favorite ? "Remove from Favorites" : "Add to Favorites"}
            className={`p-1.5 rounded-lg transition-colors cursor-pointer ${
              track.is_favorite
                ? "text-[#D8F5C4]"
                : "text-[#A0A0A0] hover:text-white"
            }`}
          >
            <Heart
              size={17}
              fill={track.is_favorite ? "#D8F5C4" : "none"}
            />
          </button>
        )}
      </div>

      {/* Center: Transport + Progress */}
      <div className="flex flex-col items-center justify-center gap-1.5 flex-1 min-w-0">
        <div className="flex items-center gap-4">
          <button
            onClick={() => void api.setShuffle(!shuffle)}
            title="Shuffle"
            className={`p-1.5 rounded-lg transition-colors cursor-pointer ${
              shuffle ? "text-[#D8F5C4]" : "text-[#A0A0A0] hover:text-white"
            }`}
          >
            <Shuffle size={16} />
          </button>

          <button
            onClick={() => void playPreviousInQueue()}
            title="Previous"
            className="p-1.5 rounded-lg text-white/80 hover:text-white transition-colors cursor-pointer"
          >
            <SkipBack size={18} fill="currentColor" />
          </button>

          <button
            onClick={() => void togglePlayPause()}
            disabled={!track}
            title={isPlaying ? "Pause" : "Play"}
            className="w-9 h-9 rounded-full bg-[#D8F5C4] text-[#080808] flex items-center justify-center hover:brightness-105 active:scale-95 transition-all disabled:opacity-40 cursor-pointer shadow-[0_0_20px_rgba(216,245,196,0.22)]"
          >
            {isLoading ? (
              <Loader2 size={18} className="animate-spin" />
            ) : isPlaying ? (
              <Pause size={18} fill="currentColor" />
            ) : (
              <Play size={18} fill="currentColor" className="ml-0.5" />
            )}
          </button>

          <button
            onClick={() => void playNextInQueue(true)}
            title="Next"
            className="p-1.5 rounded-lg text-white/80 hover:text-white transition-colors cursor-pointer"
          >
            <SkipForward size={18} fill="currentColor" />
          </button>

          <button
            onClick={cycleRepeat}
            title={`Repeat: ${repeatMode}`}
            className={`p-1.5 rounded-lg transition-colors cursor-pointer ${
              repeatMode !== "off"
                ? "text-[#D8F5C4]"
                : "text-[#A0A0A0] hover:text-white"
            }`}
          >
            {repeatMode === "one" ? <Repeat1 size={16} /> : <Repeat size={16} />}
          </button>
        </div>

        <ProgressBar />
      </div>

      {/* Right: EQ, Queue, Lyrics, Sleep Timer, Volume, Mini Player */}
      <div className="flex items-center justify-end gap-1.5 w-[310px]">
        <button
          onClick={cycleSleepTimer}
          title={sleepMinsLeft ? `Sleep Timer: ${sleepMinsLeft}m left` : "Sleep Timer"}
          className={`relative p-2 rounded-lg transition-colors cursor-pointer ${
            sleepMinsLeft
              ? "text-[#D8F5C4] bg-[#D8F5C4]/10"
              : "text-[#A0A0A0] hover:text-white hover:bg-white/[0.05]"
          }`}
        >
          <Moon size={16} />
          {sleepMinsLeft && (
            <span className="absolute -top-0.5 -right-0.5 text-[9px] font-bold px-1 rounded-full bg-[#D8F5C4] text-[#080808]">
              {sleepMinsLeft}
            </span>
          )}
        </button>

        <button
          onClick={() => toggleRightPanel("eq")}
          title="Equalizer & Visualizer"
          className={`p-2 rounded-lg transition-colors cursor-pointer ${
            rightPanel === "eq"
              ? "text-[#D8F5C4] bg-[#D8F5C4]/10"
              : "text-[#A0A0A0] hover:text-white hover:bg-white/[0.05]"
          }`}
        >
          <Sliders size={16} />
        </button>

        <button
          onClick={() => toggleRightPanel("queue")}
          title="Queue"
          className={`p-2 rounded-lg transition-colors cursor-pointer ${
            rightPanel === "queue"
              ? "text-[#D8F5C4] bg-[#D8F5C4]/10"
              : "text-[#A0A0A0] hover:text-white hover:bg-white/[0.05]"
          }`}
        >
          <ListMusic size={16} />
        </button>

        <button
          onClick={() => toggleRightPanel("lyrics")}
          title="Lyrics"
          className={`p-2 rounded-lg transition-colors cursor-pointer ${
            rightPanel === "lyrics"
              ? "text-[#D8F5C4] bg-[#D8F5C4]/10"
              : "text-[#A0A0A0] hover:text-white hover:bg-white/[0.05]"
          }`}
        >
          <Mic2 size={16} />
        </button>

        <div className="flex items-center gap-1.5 ml-1">
          <button
            onClick={toggleMute}
            title={volume === 0 ? "Unmute" : "Mute"}
            className="p-1.5 rounded-lg text-[#A0A0A0] hover:text-white transition-colors cursor-pointer"
          >
            {volume === 0 ? (
              <VolumeX size={16} />
            ) : volume < 0.5 ? (
              <Volume1 size={16} />
            ) : (
              <Volume2 size={16} />
            )}
          </button>
          <input
            type="range"
            min={0}
            max={1}
            step={0.01}
            value={volume}
            onChange={(e) => void setVolume(Number(e.target.value))}
            aria-label="Volume"
            className="osa-slider w-20"
          />
        </div>

        <button
          onClick={() => void api.enterMiniPlayer()}
          title="Floating Mini Player"
          className="p-2 rounded-lg text-[#A0A0A0] hover:text-[#D8F5C4] hover:bg-white/[0.05] transition-colors cursor-pointer ml-1"
        >
          <PictureInPicture2 size={16} />
        </button>
      </div>
    </footer>
  );
};
