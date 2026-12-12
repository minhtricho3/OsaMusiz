import React, { useState } from "react";
import {
  X,
  User,
  LogIn,
  UserPlus,
  LogOut,
  CloudUpload,
  CloudDownload,
  Server,
  Loader2,
  CheckCircle2,
  WifiOff,
} from "lucide-react";
import { Logo } from "@/components/Logo";
import { usePlayerStore } from "@/stores/usePlayerStore";
import { api } from "@/services/api";

export const AccountModal: React.FC = () => {
  const open = usePlayerStore((s) => s.accountModalOpen);
  const setOpen = usePlayerStore((s) => s.setAccountModalOpen);
  const serverStatus = usePlayerStore((s) => s.serverStatus);
  const refreshServerStatus = usePlayerStore((s) => s.refreshServerStatus);
  const setRoute = usePlayerStore((s) => s.setRoute);
  const showToast = usePlayerStore((s) => s.showToast);

  const [mode, setMode] = useState<"login" | "register">("login");
  const [username, setUsername] = useState("");
  const [email, setEmail] = useState("");
  const [identifier, setIdentifier] = useState("");
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [googlePolling, setGooglePolling] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!open) return null;

  const user = serverStatus?.user ?? null;
  const online = serverStatus?.online ?? false;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      if (mode === "register") {
        await api.serverRegister(username, email, password);
        showToast("Account created & signed in!");
      } else {
        await api.serverLogin(identifier, password);
        showToast("Signed in to OsaMusiz!");
      }
      setPassword("");
      await refreshServerStatus();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleSyncPush = async () => {
    setBusy(true);
    setError(null);
    try {
      await api.serverSyncPush();
      showToast("Uploaded Favorites & Playlists to OsaMusiz Cloud!");
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleSyncPull = async () => {
    setBusy(true);
    setError(null);
    try {
      const count = await api.serverSyncPull();
      showToast(`Synced ${count} items from OsaMusiz Cloud!`);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleLogout = async () => {
    setBusy(true);
    try {
      await api.serverLogout();
      await refreshServerStatus();
      showToast("Signed out");
    } finally {
      setBusy(false);
    }
  };

  const handleGoogleLogin = async () => {
    setError(null);
    setGooglePolling(true);
    try {
      const stateId = await api.serverStartGoogleLogin();
      showToast("Opened Google Sign-In in your browser...");
      const started = Date.now();
      const poll = async () => {
        if (Date.now() - started > 120_000) {
          setGooglePolling(false);
          setError("Google sign-in timed out. Please try again.");
          return;
        }
        try {
          const loggedIn = await api.serverPollGoogleLogin(stateId);
          if (loggedIn) {
            setGooglePolling(false);
            await refreshServerStatus();
            showToast(`Signed in as ${loggedIn.username}!`);
            return;
          }
        } catch (err) {
          setGooglePolling(false);
          setError(String(err));
          return;
        }
        window.setTimeout(() => void poll(), 1500);
      };
      window.setTimeout(() => void poll(), 1500);
    } catch (err) {
      setGooglePolling(false);
      setError(String(err));
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 bg-black/75 backdrop-blur-md flex items-center justify-center p-4"
      onClick={() => setOpen(false)}
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="osa-modal-pop w-full max-w-md rounded-3xl bg-[#111111] border border-white/[0.1] shadow-2xl overflow-hidden"
      >
        {/* Header */}
        <div className="px-6 pt-5 pb-4 border-b border-white/[0.08] flex items-center justify-between">
          <div className="flex items-center gap-2.5">
            <User size={18} className="text-[#D8F5C4]" />
            <h2 className="text-[16px] font-bold text-white">OsaMusiz Account</h2>
          </div>
          <button
            onClick={() => setOpen(false)}
            className="p-1.5 rounded-xl text-[#A0A0A0] hover:text-white hover:bg-white/[0.08] cursor-pointer"
          >
            <X size={17} />
          </button>
        </div>

        <div className="p-6 flex flex-col gap-5">
          <Logo variant="about" className="py-1" />

          {/* Server Status Pill */}
          <div className="flex items-center justify-between px-3.5 py-2.5 rounded-xl bg-[#090909] border border-white/[0.07] text-[12px]">
            <div className="flex items-center gap-2 min-w-0">
              {online ? (
                <CheckCircle2 size={15} className="text-[#D8F5C4] shrink-0" />
              ) : (
                <WifiOff size={15} className="text-red-400 shrink-0" />
              )}
              <span className="truncate text-white/85">
                {online
                  ? `Server Online · ${serverStatus?.server_url}`
                  : "Server Offline — Configure in Settings"}
              </span>
            </div>
            <button
              onClick={() => {
                setOpen(false);
                setRoute("settings");
              }}
              className="text-[#D8F5C4] hover:underline shrink-0 ml-2 cursor-pointer"
            >
              Settings
            </button>
          </div>

          {!online ? (
            <div className="text-center py-4 flex flex-col items-center gap-3 text-[13px] text-[#A0A0A0]">
              <Server size={28} className="text-white/20" />
              <p>
                Connect to your OsaMusiz Backend Server to create an account, sign in, search online music, and sync playlists.
              </p>
              <button
                onClick={() => void refreshServerStatus()}
                className="px-4 py-2 rounded-xl bg-white/[0.08] hover:bg-white/[0.14] text-white text-[12.5px] font-medium cursor-pointer"
              >
                Retry Connection
              </button>
            </div>
          ) : user ? (
            /* Logged-in Profile & Cloud Sync */
            <div className="flex flex-col gap-4">
              <div className="p-4 rounded-2xl bg-[#090909] border border-[#D8F5C4]/20 flex items-center gap-3.5">
                <div className="w-12 h-12 rounded-full bg-[#D8F5C4]/15 border border-[#D8F5C4]/30 flex items-center justify-center text-[#D8F5C4] text-[18px] font-bold">
                  {user.username.slice(0, 1).toUpperCase()}
                </div>
                <div className="min-w-0">
                  <div className="text-[15px] font-semibold text-white truncate">
                    {user.username}
                  </div>
                  <div className="text-[12px] text-[#A0A0A0] truncate">
                    {user.email}
                  </div>
                </div>
              </div>

              <div className="grid grid-cols-2 gap-2.5">
                <button
                  onClick={() => void handleSyncPush()}
                  disabled={busy}
                  className="flex items-center justify-center gap-2 py-2.5 rounded-xl bg-[#D8F5C4] text-[#080808] text-[12.5px] font-semibold hover:brightness-105 cursor-pointer disabled:opacity-50"
                >
                  {busy ? <Loader2 size={14} className="animate-spin" /> : <CloudUpload size={15} />}
                  Upload Sync
                </button>
                <button
                  onClick={() => void handleSyncPull()}
                  disabled={busy}
                  className="flex items-center justify-center gap-2 py-2.5 rounded-xl bg-white/[0.08] hover:bg-white/[0.14] text-white text-[12.5px] font-medium cursor-pointer disabled:opacity-50"
                >
                  {busy ? <Loader2 size={14} className="animate-spin" /> : <CloudDownload size={15} />}
                  Download Sync
                </button>
              </div>

              {error && <div className="text-[12px] text-red-400">{error}</div>}

              <button
                onClick={() => void handleLogout()}
                disabled={busy}
                className="flex items-center justify-center gap-2 py-2 rounded-xl bg-red-500/12 hover:bg-red-500/20 text-red-300 text-[12.5px] font-medium cursor-pointer"
              >
                <LogOut size={14} /> Sign Out
              </button>
            </div>
          ) : (
            /* Login / Register Form */
            <form onSubmit={handleSubmit} className="flex flex-col gap-3.5">
              <button
                type="button"
                onClick={() => void handleGoogleLogin()}
                disabled={busy || googlePolling}
                className="h-11 rounded-xl bg-white text-[#080808] hover:bg-white/90 active:scale-[0.99] transition-all text-[13.5px] font-semibold flex items-center justify-center gap-2.5 cursor-pointer disabled:opacity-60"
              >
                {googlePolling ? (
                  <>
                    <Loader2 size={15} className="animate-spin" />
                    Waiting for Google Sign-In...
                  </>
                ) : (
                  <>
                    <span className="font-bold text-[15px]">G</span>
                    Continue with Google
                  </>
                )}
              </button>

              <div className="flex items-center gap-3 text-[11px] text-[#787878]">
                <div className="h-px flex-1 bg-white/[0.08]" />
                <span>or with email</span>
                <div className="h-px flex-1 bg-white/[0.08]" />
              </div>

              <div className="grid grid-cols-2 gap-1.5 p-1 rounded-xl bg-[#090909] border border-white/[0.07]">
                <button
                  type="button"
                  onClick={() => {
                    setMode("login");
                    setError(null);
                  }}
                  className={`py-2 rounded-lg text-[12.5px] font-semibold flex items-center justify-center gap-1.5 transition-colors cursor-pointer ${
                    mode === "login"
                      ? "bg-[#D8F5C4] text-[#080808]"
                      : "text-[#A0A0A0] hover:text-white"
                  }`}
                >
                  <LogIn size={14} /> Sign In
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setMode("register");
                    setError(null);
                  }}
                  className={`py-2 rounded-lg text-[12.5px] font-semibold flex items-center justify-center gap-1.5 transition-colors cursor-pointer ${
                    mode === "register"
                      ? "bg-[#D8F5C4] text-[#080808]"
                      : "text-[#A0A0A0] hover:text-white"
                  }`}
                >
                  <UserPlus size={14} /> Create Account
                </button>
              </div>

              {mode === "register" ? (
                <>
                  <input
                    type="text"
                    required
                    value={username}
                    onChange={(e) => setUsername(e.target.value)}
                    placeholder="Username (min 3 chars)"
                    className="h-11 px-3.5 rounded-xl bg-[#090909] border border-white/[0.1] focus:border-[#D8F5C4]/50 focus:outline-none text-[13px] text-white"
                  />
                  <input
                    type="email"
                    required
                    value={email}
                    onChange={(e) => setEmail(e.target.value)}
                    placeholder="Email address"
                    className="h-11 px-3.5 rounded-xl bg-[#090909] border border-white/[0.1] focus:border-[#D8F5C4]/50 focus:outline-none text-[13px] text-white"
                  />
                </>
              ) : (
                <input
                  type="text"
                  required
                  value={identifier}
                  onChange={(e) => setIdentifier(e.target.value)}
                  placeholder="Username or Email"
                  className="h-11 px-3.5 rounded-xl bg-[#090909] border border-white/[0.1] focus:border-[#D8F5C4]/50 focus:outline-none text-[13px] text-white"
                />
              )}

              <input
                type="password"
                required
                minLength={6}
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                placeholder="Password (min 6 chars)"
                className="h-11 px-3.5 rounded-xl bg-[#090909] border border-white/[0.1] focus:border-[#D8F5C4]/50 focus:outline-none text-[13px] text-white"
              />

              {error && (
                <div className="text-[12px] text-red-400 bg-red-500/10 border border-red-500/20 rounded-xl px-3 py-2">
                  {error}
                </div>
              )}

              <button
                type="submit"
                disabled={busy}
                className="h-11 rounded-xl bg-[#D8F5C4] text-[#080808] text-[13.5px] font-semibold hover:brightness-105 active:scale-[0.99] transition-all flex items-center justify-center gap-2 cursor-pointer disabled:opacity-50"
              >
                {busy && <Loader2 size={15} className="animate-spin" />}
                {mode === "register" ? "Create Account" : "Sign In"}
              </button>
            </form>
          )}
        </div>
      </div>
    </div>
  );
};
