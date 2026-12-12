import React, { useEffect, useState } from "react";
import {
  FolderPlus,
  Trash2,
  RefreshCw,
  CheckCircle2,
  XCircle,
  Cloud,
  Server,
  HardDrive,
} from "lucide-react";
import { Logo } from "@/components/Logo";
import { usePlayerStore } from "@/stores/usePlayerStore";
import { api } from "@/services/api";
import type { AudioDeviceInfo, SoundCloudAuthStatus, WatchedFolder } from "@/types";

export const SettingsPage: React.FC = () => {
  const settings = usePlayerStore((s) => s.settings);
  const updateSettings = usePlayerStore((s) => s.updateSettings);
  const showToast = usePlayerStore((s) => s.showToast);
  const refreshServerStatus = usePlayerStore((s) => s.refreshServerStatus);

  const [folders, setFolders] = useState<WatchedFolder[]>([]);
  const [devices, setDevices] = useState<AudioDeviceInfo[]>([]);
  const [scStatus, setScStatus] = useState<SoundCloudAuthStatus | null>(null);
  const [cacheStats, setCacheStats] = useState<{
    cache_bytes: number;
    total_tracks: number;
    db_path: string;
  } | null>(null);
  const [serverTestMsg, setServerTestMsg] = useState<string | null>(null);
  const [serverOk, setServerOk] = useState<boolean | null>(null);

  const loadAux = async () => {
    const [f, d, sc, cs] = await Promise.all([
      api.getWatchedFolders(),
      api.listAudioDevices(),
      api.getSoundCloudAuthStatus(),
      api.getCacheStats(),
    ]);
    setFolders(f);
    setDevices(d);
    setScStatus(sc);
    setCacheStats(cs);
  };

  useEffect(() => {
    void loadAux();
  }, []);

  if (!settings) {
    return <div className="text-[#A0A0A0] text-[13px]">Loading settings...</div>;
  }

  const handleTestServer = async () => {
    setServerTestMsg("Testing connection...");
    setServerOk(null);
    try {
      const res = await api.testServerConnection();
      setServerOk(true);
      setServerTestMsg(`Connected · status: ${String(res.status ?? "ok")}`);
      await refreshServerStatus();
    } catch (err) {
      setServerOk(false);
      setServerTestMsg(String(err));
    }
  };

  const handleScLogin = async () => {
    try {
      await api.startSoundCloudLogin();
      showToast("Opened SoundCloud login in your browser. Complete sign-in to connect.");
    } catch (err) {
      showToast(String(err));
    }
  };

  return (
    <div className="flex flex-col gap-7 pb-12 max-w-4xl">
      <h1 className="text-[26px] font-bold text-white tracking-tight">Settings</h1>

      {/* GENERAL */}
      <section className="rounded-2xl bg-[#111111] border border-white/[0.08] p-6 flex flex-col gap-4">
        <h2 className="text-[13px] font-bold uppercase tracking-wider text-[#D8F5C4]">
          General
        </h2>

        <div className="grid sm:grid-cols-2 gap-4">
          <label className="flex flex-col gap-1.5 text-[13px]">
            <span className="text-[#A0A0A0]">Language</span>
            <select
              value={settings.language}
              onChange={(e) => void updateSettings({ language: e.target.value })}
              className="h-10 px-3 rounded-xl bg-[#090909] border border-white/[0.1] text-white"
            >
              <option value="en">English</option>
              <option value="vi">Tiếng Việt</option>
            </select>
          </label>

          <label className="flex flex-col gap-1.5 text-[13px]">
            <span className="text-[#A0A0A0]">Minimize Behavior</span>
            <select
              value={settings.minimize_to_mini ? "mini" : "taskbar"}
              onChange={(e) =>
                void updateSettings({ minimize_to_mini: e.target.value === "mini" })
              }
              className="h-10 px-3 rounded-xl bg-[#090909] border border-white/[0.1] text-white"
            >
              <option value="mini">Switch to Floating Mini Player</option>
              <option value="taskbar">Minimize to Taskbar</option>
            </select>
          </label>
        </div>

        <label className="flex items-center justify-between pt-1 cursor-pointer">
          <span className="text-[13.5px] text-white">Launch OsaMusiz on Windows startup</span>
          <input
            type="checkbox"
            checked={settings.launch_on_startup}
            onChange={(e) => void updateSettings({ launch_on_startup: e.target.checked })}
            className="accent-[#D8F5C4] w-4 h-4"
          />
        </label>

        <label className="flex items-center justify-between cursor-pointer">
          <div>
            <div className="text-[13.5px] text-white">Discord Rich Presence</div>
            <div className="text-[11.5px] text-[#A0A0A0]">
              Show currently playing track & artwork on your Discord profile
            </div>
          </div>
          <input
            type="checkbox"
            checked={settings.discord_rpc_enabled ?? true}
            onChange={(e) =>
              void updateSettings({ discord_rpc_enabled: e.target.checked })
            }
            className="accent-[#D8F5C4] w-4 h-4"
          />
        </label>
      </section>

      {/* PLAYBACK & AUDIO */}
      <section className="rounded-2xl bg-[#111111] border border-white/[0.08] p-6 flex flex-col gap-4">
        <h2 className="text-[13px] font-bold uppercase tracking-wider text-[#D8F5C4]">
          Playback & Audio
        </h2>

        <div className="grid sm:grid-cols-2 gap-4">
          <label className="flex flex-col gap-1.5 text-[13px]">
            <span className="text-[#A0A0A0]">Output Device</span>
            <select
              value={settings.output_device ?? ""}
              onChange={(e) =>
                void updateSettings({ output_device: e.target.value || null })
              }
              className="h-10 px-3 rounded-xl bg-[#090909] border border-white/[0.1] text-white"
            >
              <option value="">System Default</option>
              {devices.map((d) => (
                <option key={d.name} value={d.name}>
                  {d.name} {d.is_default ? "(Default)" : ""}
                </option>
              ))}
            </select>
          </label>

          <label className="flex flex-col gap-1.5 text-[13px]">
            <span className="text-[#A0A0A0]">Streaming Quality</span>
            <select
              value={settings.audio_quality}
              onChange={(e) => void updateSettings({ audio_quality: e.target.value })}
              className="h-10 px-3 rounded-xl bg-[#090909] border border-white/[0.1] text-white"
            >
              <option value="high">High (Best Available)</option>
              <option value="standard">Standard (128 kbps)</option>
            </select>
          </label>
        </div>

        <div className="flex flex-col gap-1.5">
          <div className="flex justify-between text-[13px]">
            <span className="text-white">Crossfade</span>
            <span className="text-[#D8F5C4] tabular-nums">
              {settings.crossfade_secs.toFixed(1)}s
            </span>
          </div>
          <input
            type="range"
            min={0}
            max={10}
            step={0.5}
            value={settings.crossfade_secs}
            onChange={(e) =>
              void updateSettings({ crossfade_secs: Number(e.target.value) })
            }
            className="osa-slider w-full"
          />
        </div>

        <label className="flex items-center justify-between cursor-pointer">
          <span className="text-[13.5px] text-white">Gapless Playback</span>
          <input
            type="checkbox"
            checked={settings.gapless}
            onChange={(e) => void updateSettings({ gapless: e.target.checked })}
            className="accent-[#D8F5C4] w-4 h-4"
          />
        </label>
      </section>

      {/* LIBRARY */}
      <section className="rounded-2xl bg-[#111111] border border-white/[0.08] p-6 flex flex-col gap-4">
        <div className="flex items-center justify-between">
          <h2 className="text-[13px] font-bold uppercase tracking-wider text-[#D8F5C4] flex items-center gap-2">
            <HardDrive size={14} /> Local Music Library
          </h2>
          <div className="flex items-center gap-2">
            <button
              onClick={async () => {
                await api.rescanAllFolders();
                await loadAux();
                showToast("All folders rescanned");
              }}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-white/[0.06] hover:bg-white/[0.1] text-[12px] text-white cursor-pointer"
            >
              <RefreshCw size={13} /> Rescan
            </button>
            <button
              onClick={async () => {
                const res = await api.pickAndImportFolder();
                if (res) {
                  await loadAux();
                  showToast(`Added ${res.added} tracks`);
                }
              }}
              className="inline-flex items-center gap-1.5 px-3 py-1.5 rounded-lg bg-[#D8F5C4] text-[#080808] text-[12px] font-semibold cursor-pointer"
            >
              <FolderPlus size={13} /> Add Folder
            </button>
          </div>
        </div>

        <div className="flex flex-col gap-2">
          {folders.length === 0 ? (
            <div className="text-[12.5px] text-[#A0A0A0]">
              No music folders watched yet.
            </div>
          ) : (
            folders.map((f) => (
              <div
                key={f.id}
                className="flex items-center justify-between p-3 rounded-xl bg-[#090909] border border-white/[0.06]"
              >
                <div className="min-w-0">
                  <div className="text-[13px] text-white truncate">{f.path}</div>
                  <div className="text-[11.5px] text-[#A0A0A0]">
                    {f.track_count} tracks · File watcher active
                  </div>
                </div>
                <button
                  onClick={async () => {
                    await api.removeWatchedFolder(f.path);
                    await loadAux();
                    showToast("Folder removed");
                  }}
                  className="p-1.5 rounded-lg text-[#A0A0A0] hover:text-red-400 cursor-pointer"
                >
                  <Trash2 size={15} />
                </button>
              </div>
            ))
          )}
        </div>

        <div className="flex items-center justify-between pt-2 border-t border-white/[0.06]">
          <div className="text-[12.5px] text-[#A0A0A0]">
            Artwork cache:{" "}
            <span className="text-white">
              {((cacheStats?.cache_bytes ?? 0) / (1024 * 1024)).toFixed(2)} MB
            </span>{" "}
            · Library tracks:{" "}
            <span className="text-white">{cacheStats?.total_tracks ?? 0}</span>
          </div>
          <button
            onClick={async () => {
              const freed = await api.clearArtworkCache();
              await loadAux();
              showToast(`Cleared ${(freed / (1024 * 1024)).toFixed(2)} MB artwork cache`);
            }}
            className="px-3 py-1.5 rounded-lg bg-white/[0.06] hover:bg-red-500/20 hover:text-red-300 text-[12px] text-white/85 cursor-pointer"
          >
            Clear Cache
          </button>
        </div>
      </section>

      {/* YOUTUBE MUSIC */}
      <section className="rounded-2xl bg-[#111111] border border-white/[0.08] p-6 flex flex-col gap-4">
        <h2 className="text-[13px] font-bold uppercase tracking-wider text-[#D8F5C4] flex items-center gap-2">
          <Cloud size={14} /> YouTube Music (Official Data API v3 · Free)
        </h2>

        <p className="text-[12.5px] text-[#A0A0A0]">
          Get a free YouTube Data API v3 key from Google Cloud Console (10,000 free units/day, no paid plan needed), or configure YOUTUBE_API_KEY on your Pterodactyl Backend Server.
        </p>

        <label className="flex flex-col gap-1.5 text-[13px]">
          <span className="text-[#A0A0A0]">YouTube Data API v3 Key</span>
          <input
            type="password"
            value={settings.youtube_api_key ?? ""}
            onChange={(e) =>
              void updateSettings({ youtube_api_key: e.target.value })
            }
            placeholder="AIzaSy..."
            className="h-10 px-3.5 rounded-xl bg-[#090909] border border-white/[0.1] text-white focus:border-[#D8F5C4]/50 focus:outline-none"
          />
        </label>
      </section>

      {/* SOUNDCLOUD */}
      <section className="rounded-2xl bg-[#111111] border border-white/[0.08] p-6 flex flex-col gap-4">
        <h2 className="text-[13px] font-bold uppercase tracking-wider text-[#D8F5C4] flex items-center gap-2">
          <Cloud size={14} /> SoundCloud (Official OAuth 2.1 + PKCE)
        </h2>

        <div className="flex items-center justify-between p-3.5 rounded-xl bg-[#090909] border border-white/[0.06]">
          <div>
            <div className="text-[13.5px] font-medium text-white">
              {scStatus?.connected
                ? `Connected as ${scStatus.username ?? "SoundCloud User"}`
                : "Not connected"}
            </div>
            <div className="text-[11.5px] text-[#A0A0A0]">
              OAuth PKCE never embeds any Client Secret in the desktop executable.
            </div>
          </div>
          {scStatus?.connected ? (
            <button
              onClick={async () => {
                await api.disconnectSoundCloud();
                await loadAux();
                showToast("Disconnected SoundCloud");
              }}
              className="px-4 py-2 rounded-xl bg-red-500/15 text-red-300 hover:bg-red-500/25 text-[12.5px] font-medium cursor-pointer"
            >
              Disconnect
            </button>
          ) : (
            <button
              onClick={() => void handleScLogin()}
              className="px-4 py-2 rounded-xl bg-[#D8F5C4] text-[#080808] text-[12.5px] font-semibold cursor-pointer"
            >
              Connect SoundCloud
            </button>
          )}
        </div>

        <label className="flex flex-col gap-1.5 text-[13px]">
          <span className="text-[#A0A0A0]">
            SoundCloud Public Client ID (for PKCE OAuth)
          </span>
          <input
            type="text"
            value={settings.soundcloud_client_id}
            onChange={(e) =>
              void updateSettings({ soundcloud_client_id: e.target.value })
            }
            placeholder="Paste your SoundCloud App Client ID..."
            className="h-10 px-3.5 rounded-xl bg-[#090909] border border-white/[0.1] text-white focus:border-[#D8F5C4]/50 focus:outline-none"
          />
        </label>
      </section>

      {/* BACKEND SERVER */}
      <section className="rounded-2xl bg-[#111111] border border-white/[0.08] p-6 flex flex-col gap-4">
        <h2 className="text-[13px] font-bold uppercase tracking-wider text-[#D8F5C4] flex items-center gap-2">
          <Server size={14} /> OsaMusiz Backend Server
        </h2>

        <label className="flex items-center justify-between cursor-pointer">
          <span className="text-[13.5px] text-white">
            Enable Online Music (works fully offline when disabled)
          </span>
          <input
            type="checkbox"
            checked={settings.enable_online_music}
            onChange={(e) =>
              void updateSettings({ enable_online_music: e.target.checked })
            }
            className="accent-[#D8F5C4] w-4 h-4"
          />
        </label>

        <div className="flex gap-2.5">
          <input
            type="url"
            value={settings.server_url}
            onChange={(e) => void updateSettings({ server_url: e.target.value })}
            placeholder="https://api.yourdomain.com"
            className="flex-1 h-10 px-3.5 rounded-xl bg-[#090909] border border-white/[0.1] text-[13px] text-white focus:border-[#D8F5C4]/50 focus:outline-none"
          />
          <button
            onClick={() => void handleTestServer()}
            className="px-4 h-10 rounded-xl bg-white/[0.08] hover:bg-white/[0.14] text-[13px] font-medium text-white cursor-pointer"
          >
            Test Connection
          </button>
        </div>

        {serverTestMsg && (
          <div
            className={`flex items-center gap-2 text-[12.5px] ${
              serverOk === true
                ? "text-[#D8F5C4]"
                : serverOk === false
                ? "text-red-400"
                : "text-[#A0A0A0]"
            }`}
          >
            {serverOk === true && <CheckCircle2 size={15} />}
            {serverOk === false && <XCircle size={15} />}
            <span>{serverTestMsg}</span>
          </div>
        )}
      </section>

      {/* PERFORMANCE */}
      <section className="rounded-2xl bg-[#111111] border border-white/[0.08] p-6 flex flex-col gap-4">
        <h2 className="text-[13px] font-bold uppercase tracking-wider text-[#D8F5C4]">
          Performance (RAM & CPU Optimization)
        </h2>

        <label className="flex items-center justify-between cursor-pointer">
          <div>
            <div className="text-[13.5px] text-white">Audio Visualizer</div>
            <div className="text-[11.5px] text-[#A0A0A0]">
              Default OFF for minimal CPU usage on low-spec systems
            </div>
          </div>
          <input
            type="checkbox"
            checked={settings.visualizer_enabled}
            onChange={(e) =>
              void updateSettings({ visualizer_enabled: e.target.checked })
            }
            className="accent-[#D8F5C4] w-4 h-4"
          />
        </label>

        <label className="flex items-center justify-between cursor-pointer">
          <span className="text-[13.5px] text-white">Hardware Acceleration</span>
          <input
            type="checkbox"
            checked={settings.hardware_acceleration}
            onChange={(e) =>
              void updateSettings({ hardware_acceleration: e.target.checked })
            }
            className="accent-[#D8F5C4] w-4 h-4"
          />
        </label>

        <div className="flex flex-col gap-1.5">
          <div className="flex justify-between text-[13px]">
            <span className="text-white">Artwork Cache Limit</span>
            <span className="text-[#D8F5C4] tabular-nums">
              {settings.artwork_cache_limit_mb} MB
            </span>
          </div>
          <input
            type="range"
            min={32}
            max={512}
            step={32}
            value={settings.artwork_cache_limit_mb}
            onChange={(e) =>
              void updateSettings({ artwork_cache_limit_mb: Number(e.target.value) })
            }
            className="osa-slider w-full"
          />
        </div>
      </section>

      {/* ABOUT OSA MUSIZ */}
      <section className="rounded-2xl bg-[#111111] border border-white/[0.08] p-6 flex flex-col items-center gap-3 text-center">
        <Logo variant="about" />
        <p className="text-[13px] text-[#A0A0A0]">
          OsaMusiz Desktop v1.0.0 · Rust + Tauri 2 + Symphonia Audio Engine
        </p>
        <p className="text-[11.5px] text-white/40">
          Built for speed, Hi-Fi local audio, and official SoundCloud integration.
        </p>
      </section>
    </div>
  );
};
