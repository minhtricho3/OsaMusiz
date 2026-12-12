import React, { useEffect, useRef, useState } from "react";
import {
  X,
  Trash2,
  Maximize2,
  RotateCcw,
  Activity,
  Music,
} from "lucide-react";
import { Artwork } from "@/components/Artwork";
import { usePlayerStore } from "@/stores/usePlayerStore";
import { api, formatDuration } from "@/services/api";
import type { LyricsData } from "@/types";

const EQ_LABELS = ["31", "62", "125", "250", "500", "1K", "2K", "4K", "8K", "16K"];

const EQ_PRESETS: Record<string, number[]> = {
  Flat: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
  "Bass Boost": [6, 5, 4, 2, 0, 0, 0, 1, 2, 2],
  Electronic: [4, 3, 1, 0, -1, 1, 2, 3, 4, 4],
  Vocal: [-2, -1, 0, 2, 4, 4, 3, 1, 0, -1],
  Acoustic: [2, 2, 1, 0, 1, 1, 2, 3, 2, 1],
  "Late Night": [3, 2, 1, 0, 0, 0, -1, -2, -2, -3],
};

const VisualizerCanvas: React.FC<{ mode: string }> = ({ mode }) => {
  const bins = usePlayerStore((s) => s.visualizerBins);
  const canvasRef = useRef<HTMLCanvasElement | null>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;

    const w = canvas.width;
    const h = canvas.height;
    ctx.clearRect(0, 0, w, h);

    if (mode === "waveform") {
      ctx.beginPath();
      ctx.strokeStyle = "#D8F5C4";
      ctx.lineWidth = 2;
      bins.forEach((v, i) => {
        const x = (i / Math.max(bins.length - 1, 1)) * w;
        const y = h / 2 + (i % 2 === 0 ? -1 : 1) * v * (h * 0.42);
        if (i === 0) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      });
      ctx.stroke();
    } else if (mode === "spectrum") {
      ctx.beginPath();
      ctx.moveTo(0, h);
      bins.forEach((v, i) => {
        const x = (i / Math.max(bins.length - 1, 1)) * w;
        const y = h - Math.max(2, v * h * 0.9);
        ctx.lineTo(x, y);
      });
      ctx.lineTo(w, h);
      ctx.closePath();
      const grad = ctx.createLinearGradient(0, 0, 0, h);
      grad.addColorStop(0, "rgba(216, 245, 196, 0.75)");
      grad.addColorStop(1, "rgba(216, 245, 196, 0.05)");
      ctx.fillStyle = grad;
      ctx.fill();
    } else {
      const gap = 3;
      const barW = Math.max(2, (w - gap * (bins.length - 1)) / bins.length);
      bins.forEach((v, i) => {
        const bh = Math.max(3, v * h * 0.92);
        const x = i * (barW + gap);
        const y = h - bh;
        ctx.fillStyle = i % 3 === 0 ? "#D8F5C4" : "rgba(216, 245, 196, 0.6)";
        ctx.fillRect(x, y, barW, bh);
      });
    }
  }, [bins, mode]);

  return (
    <canvas
      ref={canvasRef}
      width={280}
      height={76}
      className="w-full h-[76px] rounded-xl bg-[#080808] border border-white/[0.07]"
    />
  );
};

export const RightPanel: React.FC = () => {
  const rightPanel = usePlayerStore((s) => s.rightPanel);
  const setRightPanel = usePlayerStore((s) => s.setRightPanel);
  const setFullscreenLyrics = usePlayerStore((s) => s.setFullscreenLyrics);
  const playback = usePlayerStore((s) => s.playback);
  const positionMs = usePlayerStore((s) => s.positionMs);
  const settings = usePlayerStore((s) => s.settings);
  const updateSettings = usePlayerStore((s) => s.updateSettings);

  const [lyrics, setLyrics] = useState<LyricsData | null>(null);
  const [lyricOffsetMs, setLyricOffsetMs] = useState(0);
  const activeLineRef = useRef<HTMLDivElement | null>(null);
  const seekTo = usePlayerStore((s) => s.seekTo);

  useEffect(() => {
    if (rightPanel !== "lyrics") return;
    const track = playback.current_track;
    if (!track) {
      setLyrics(null);
      return;
    }
    let cancelled = false;
    void api.getTrackLyrics(track).then((data) => {
      if (!cancelled) setLyrics(data);
    });
    return () => {
      cancelled = true;
    };
  }, [rightPanel, playback.current_track?.id]);

  // Compute active synced lyric line index (with user timing offset)
  let activeLyricIdx = -1;
  const effectivePos = positionMs + lyricOffsetMs;
  if (lyrics?.synced.length) {
    for (let i = 0; i < lyrics.synced.length; i++) {
      if (effectivePos >= lyrics.synced[i].time_ms) {
        activeLyricIdx = i;
      } else {
        break;
      }
    }
  }

  useEffect(() => {
    if (rightPanel === "lyrics" && activeLineRef.current) {
      activeLineRef.current.scrollIntoView({ behavior: "smooth", block: "center" });
    }
  }, [activeLyricIdx, rightPanel]);

  if (rightPanel === "none") return null;

  const eqEnabled = settings?.eq_enabled ?? playback.eq_enabled;
  const eqBands = settings?.eq_bands ?? playback.eq_bands;
  const bassBoost = settings?.bass_boost ?? playback.bass_boost;
  const visEnabled = settings?.visualizer_enabled ?? playback.visualizer_enabled;
  const visMode = settings?.visualizer_mode ?? "bars";

  const applyEq = (enabled: boolean, bands: number[], bass: number, preset = "Custom") => {
    void updateSettings({
      eq_enabled: enabled,
      eq_bands: bands,
      bass_boost: bass,
      eq_preset: preset,
    });
  };

  return (
    <aside className="osa-panel-enter w-[320px] h-full bg-[#0C0C0C] border-l border-white/[0.08] flex flex-col shrink-0 select-none">
      {/* Header */}
      <div className="h-14 px-4 border-b border-white/[0.08] flex items-center justify-between">
        <h3 className="text-[14px] font-semibold text-white">
          {rightPanel === "queue"
            ? `Queue (${playback.queue.length})`
            : rightPanel === "lyrics"
            ? "Lyrics"
            : "Equalizer & Visualizer"}
        </h3>
        <div className="flex items-center gap-1">
          {rightPanel === "queue" && playback.queue.length > 0 && (
            <button
              onClick={() => void api.clearQueue()}
              title="Clear Queue"
              className="p-1.5 rounded-lg text-[#A0A0A0] hover:text-red-400 hover:bg-white/[0.05] cursor-pointer"
            >
              <Trash2 size={15} />
            </button>
          )}
          {rightPanel === "lyrics" && (
            <button
              onClick={() => setFullscreenLyrics(true)}
              title="Fullscreen Lyrics"
              className="p-1.5 rounded-lg text-[#A0A0A0] hover:text-[#D8F5C4] hover:bg-white/[0.05] cursor-pointer"
            >
              <Maximize2 size={15} />
            </button>
          )}
          <button
            onClick={() => setRightPanel("none")}
            title="Close"
            className="p-1.5 rounded-lg text-[#A0A0A0] hover:text-white hover:bg-white/[0.05] cursor-pointer"
          >
            <X size={16} />
          </button>
        </div>
      </div>

      {/* Body */}
      <div className="flex-1 overflow-y-auto p-4">
        {rightPanel === "queue" && (
          <div className="flex flex-col gap-1.5">
            {playback.queue.length === 0 ? (
              <div className="text-center py-14 text-[#A0A0A0] text-[13px]">
                Queue is empty. Play a song or add tracks to queue.
              </div>
            ) : (
              playback.queue.map((t, idx) => {
                const isCurrent = playback.queue_index === idx;
                return (
                  <div
                    key={`${t.id}-${idx}`}
                    onClick={() => void api.playQueueIndex(idx)}
                    className={`group flex items-center gap-2.5 p-2 rounded-xl cursor-pointer transition-colors ${
                      isCurrent
                        ? "bg-[#D8F5C4]/[0.12] border border-[#D8F5C4]/25"
                        : "hover:bg-white/[0.05]"
                    }`}
                  >
                    <Artwork
                      artworkPath={t.artwork_path}
                      artworkUrl={t.artwork_url}
                      alt={t.title}
                      className="w-9 h-9 rounded-lg"
                      iconSize={14}
                    />
                    <div className="min-w-0 flex-1">
                      <div
                        className={`text-[13px] font-medium truncate ${
                          isCurrent ? "text-[#D8F5C4]" : "text-white"
                        }`}
                      >
                        {t.title}
                      </div>
                      <div className="text-[11.5px] text-[#A0A0A0] truncate">
                        {t.artist}
                      </div>
                    </div>
                    <span className="text-[11px] text-[#A0A0A0] tabular-nums">
                      {formatDuration(t.duration_ms)}
                    </span>
                    <button
                      onClick={(e) => {
                        e.stopPropagation();
                        void api.removeFromQueue(idx);
                      }}
                      className="opacity-0 group-hover:opacity-100 p-1 text-[#A0A0A0] hover:text-red-400 cursor-pointer"
                      title="Remove from queue"
                    >
                      <X size={13} />
                    </button>
                  </div>
                );
              })
            )}
          </div>
        )}

        {rightPanel === "lyrics" && (
          <div className="flex flex-col h-full">
            {!playback.current_track ? (
              <div className="text-center py-14 text-[#A0A0A0] text-[13px]">
                Play a track to view lyrics.
              </div>
            ) : !lyrics ? (
              <div className="text-center py-14 text-[#A0A0A0] text-[13px] flex flex-col items-center gap-2">
                <Music size={28} className="text-white/20" />
                <p>No lyrics available for this track.</p>
                <p className="text-[11.5px] text-white/40 max-w-[220px]">
                  Place a matching .lrc file next to your audio file or embed lyrics in tags.
                </p>
              </div>
            ) : lyrics.synced.length > 0 ? (
              <div className="flex flex-col gap-3 py-2">
                {/* Lyrics Timing Offset Control */}
                <div className="flex items-center justify-between text-[11px] bg-[#141414] border border-white/[0.07] rounded-xl px-2.5 py-1.5 mb-1">
                  <span className="text-[#A0A0A0]">Sync Offset</span>
                  <div className="flex items-center gap-1.5">
                    <button
                      onClick={() => setLyricOffsetMs((o) => o - 500)}
                      className="px-1.5 py-0.5 rounded bg-white/[0.08] hover:bg-white/[0.15] text-white cursor-pointer"
                    >
                      -0.5s
                    </button>
                    <span className="tabular-nums text-[#D8F5C4] w-10 text-center">
                      {(lyricOffsetMs / 1000).toFixed(1)}s
                    </span>
                    <button
                      onClick={() => setLyricOffsetMs((o) => o + 500)}
                      className="px-1.5 py-0.5 rounded bg-white/[0.08] hover:bg-white/[0.15] text-white cursor-pointer"
                    >
                      +0.5s
                    </button>
                    {lyricOffsetMs !== 0 && (
                      <button
                        onClick={() => setLyricOffsetMs(0)}
                        className="text-[#A0A0A0] hover:text-white ml-1 cursor-pointer"
                      >
                        Reset
                      </button>
                    )}
                  </div>
                </div>
                {lyrics.synced.map((line, i) => {
                  const active = i === activeLyricIdx;
                  return (
                    <div
                      key={`${line.time_ms}-${i}`}
                      ref={active ? activeLineRef : null}
                      onClick={() => void seekTo(Math.max(0, line.time_ms - lyricOffsetMs))}
                      className={`text-[14px] leading-relaxed cursor-pointer transition-all duration-150 ${
                        active
                          ? "text-[#D8F5C4] font-semibold scale-[1.02] origin-left"
                          : "text-white/45 hover:text-white/80"
                      }`}
                    >
                      {line.text}
                    </div>
                  );
                })}
                <div className="text-[11px] text-white/30 pt-4">
                  Source: {lyrics.source}
                </div>
              </div>
            ) : (
              <pre className="whitespace-pre-wrap font-sans text-[13.5px] leading-relaxed text-white/80">
                {lyrics.plain}
              </pre>
            )}
          </div>
        )}

        {rightPanel === "eq" && (
          <div className="flex flex-col gap-5">
            {/* EQ Enable + Reset */}
            <div className="flex items-center justify-between">
              <label className="flex items-center gap-2.5 text-[13px] font-medium text-white cursor-pointer">
                <input
                  type="checkbox"
                  checked={eqEnabled}
                  onChange={(e) =>
                    applyEq(e.target.checked, eqBands, bassBoost, settings?.eq_preset ?? "Custom")
                  }
                  className="accent-[#D8F5C4] w-4 h-4"
                />
                10-Band Equalizer
              </label>
              <button
                onClick={() => applyEq(eqEnabled, [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 0, "Flat")}
                className="flex items-center gap-1 text-[11.5px] text-[#A0A0A0] hover:text-white cursor-pointer"
              >
                <RotateCcw size={12} /> Reset
              </button>
            </div>

            {/* Presets */}
            <div className="flex flex-wrap gap-1.5">
              {Object.entries(EQ_PRESETS).map(([name, bands]) => {
                const active = settings?.eq_preset === name;
                return (
                  <button
                    key={name}
                    onClick={() => applyEq(true, [...bands], bassBoost, name)}
                    className={`px-2.5 py-1 rounded-lg text-[11.5px] font-medium transition-colors cursor-pointer ${
                      active
                        ? "bg-[#D8F5C4] text-[#080808]"
                        : "bg-white/[0.06] text-white/75 hover:bg-white/[0.12]"
                    }`}
                  >
                    {name}
                  </button>
                );
              })}
            </div>

            {/* 10 Sliders */}
            <div className="grid grid-cols-5 gap-3 bg-[#111111] p-3 rounded-xl border border-white/[0.07]">
              {EQ_LABELS.map((label, idx) => (
                <div key={label} className="flex flex-col items-center gap-1.5">
                  <span className="text-[10px] tabular-nums text-[#D8F5C4]">
                    {eqBands[idx] > 0 ? `+${eqBands[idx].toFixed(0)}` : eqBands[idx].toFixed(0)}
                  </span>
                  <input
                    type="range"
                    min={-12}
                    max={12}
                    step={1}
                    value={eqBands[idx]}
                    onChange={(e) => {
                      const next = [...eqBands];
                      next[idx] = Number(e.target.value);
                      applyEq(true, next, bassBoost, "Custom");
                    }}
                    className="osa-slider w-12"
                    aria-label={`${label} Hz`}
                  />
                  <span className="text-[10px] text-[#A0A0A0]">{label}</span>
                </div>
              ))}
            </div>

            {/* Bass Boost */}
            <div className="flex flex-col gap-1.5">
              <div className="flex justify-between text-[12px]">
                <span className="text-white/85 font-medium">Bass Boost</span>
                <span className="text-[#D8F5C4] tabular-nums">+{bassBoost.toFixed(1)} dB</span>
              </div>
              <input
                type="range"
                min={0}
                max={12}
                step={0.5}
                value={bassBoost}
                onChange={(e) =>
                  applyEq(eqEnabled, eqBands, Number(e.target.value), settings?.eq_preset ?? "Custom")
                }
                className="osa-slider w-full"
              />
            </div>

            {/* Visualizer (OFF by default for 0% idle CPU) */}
            <div className="pt-3 border-t border-white/[0.08] flex flex-col gap-3">
              <div className="flex items-center justify-between">
                <span className="flex items-center gap-2 text-[13px] font-medium text-white">
                  <Activity size={15} className="text-[#D8F5C4]" /> Visualizer
                </span>
                <button
                  onClick={() => void updateSettings({ visualizer_enabled: !visEnabled })}
                  className={`px-3 py-1 rounded-full text-[11.5px] font-semibold transition-colors cursor-pointer ${
                    visEnabled
                      ? "bg-[#D8F5C4] text-[#080808]"
                      : "bg-white/[0.08] text-[#A0A0A0]"
                  }`}
                >
                  {visEnabled ? "ON" : "OFF"}
                </button>
              </div>

              {visEnabled ? (
                <>
                  <VisualizerCanvas mode={visMode} />
                  <div className="flex gap-1.5">
                    {["bars", "spectrum", "waveform"].map((m) => (
                      <button
                        key={m}
                        onClick={() => void updateSettings({ visualizer_mode: m })}
                        className={`flex-1 py-1 rounded-lg text-[11.5px] capitalize cursor-pointer ${
                          visMode === m
                            ? "bg-[#D8F5C4]/20 text-[#D8F5C4] border border-[#D8F5C4]/30"
                            : "bg-white/[0.05] text-[#A0A0A0] hover:text-white"
                        }`}
                      >
                        {m}
                      </button>
                    ))}
                  </div>
                </>
              ) : (
                <p className="text-[11.5px] text-[#A0A0A0]">
                  Visualizer is disabled by default to keep CPU usage near zero.
                </p>
              )}
            </div>
          </div>
        )}
      </div>
    </aside>
  );
};
