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
  ShieldCheck,
  Mail,
  KeyRound,
  Copy,
  Check,
} from "lucide-react";
import { Logo } from "@/components/Logo";
import { usePlayerStore } from "@/stores/usePlayerStore";
import { api } from "@/services/api";

export const AccountModal: React.FC = () => {
  const open = usePlayerStore((s) => s.accountModalOpen);
  const setOpen = usePlayerStore((s) => s.setAccountModalOpen);
  const serverStatus = usePlayerStore((s) => s.serverStatus);
  const refreshServerStatus = usePlayerStore((s) => s.refreshServerStatus);
  const showToast = usePlayerStore((s) => s.showToast);

  // Auth form state
  const [mode, setMode] = useState<"login" | "register">("login");
  const [username, setUsername] = useState("");
  const [email, setEmail] = useState("");
  const [identifier, setIdentifier] = useState("");
  const [password, setPassword] = useState("");
  const [loginTotp, setLoginTotp] = useState("");
  const [needs2fa, setNeeds2fa] = useState(false);

  // Logged-in account management tabs
  const [tab, setTab] = useState<"profile" | "email" | "security">("profile");
  const [newUsername, setNewUsername] = useState("");
  const [curPass, setCurPass] = useState("");
  const [newPass, setNewPass] = useState("");
  const [newEmail, setNewEmail] = useState("");
  const [emailPass, setEmailPass] = useState("");
  const [emailCodeSent, setEmailCodeSent] = useState(false);
  const [emailCode, setEmailCode] = useState("");

  // 2FA setup state
  const [totpSecret, setTotpSecret] = useState<string | null>(null);
  const [totpCode, setTotpCode] = useState("");
  const [copiedSecret, setCopiedSecret] = useState(false);

  const [busy, setBusy] = useState(false);
  const [googlePolling, setGooglePolling] = useState(false);
  const [error, setError] = useState<string | null>(null);

  if (!open) return null;

  const user = serverStatus?.user ?? null;
  const online = serverStatus?.online ?? false;

  const handleAuthSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      if (mode === "register") {
        await api.serverRegister(username, email, password);
        showToast("Account created & signed in!");
      } else {
        await api.serverLogin(identifier, password, needs2fa ? loginTotp : undefined);
        showToast("Signed in to OsaMusiz!");
      }
      setPassword("");
      setLoginTotp("");
      setNeeds2fa(false);
      await refreshServerStatus();
    } catch (err) {
      const msg = String(err);
      if (msg.includes("REQUIRES_2FA")) {
        setNeeds2fa(true);
        setError("Enter the 6-digit code from your authenticator app.");
      } else {
        setError(msg);
      }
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

  const handleChangeUsername = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!newUsername.trim()) return;
    setError(null);
    setBusy(true);
    try {
      const updated = await api.serverChangeUsername(newUsername.trim());
      setNewUsername("");
      await refreshServerStatus();
      showToast(`Username updated to ${updated.username}`);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleChangePassword = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      await api.serverChangePassword(curPass, newPass);
      setCurPass("");
      setNewPass("");
      showToast("Password updated successfully!");
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleRequestEmailChange = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      const msg = await api.serverRequestEmailChange(newEmail, emailPass);
      setEmailCodeSent(true);
      showToast(msg);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleConfirmEmailChange = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      const updated = await api.serverConfirmEmailChange(emailCode);
      setEmailCodeSent(false);
      setEmailCode("");
      setNewEmail("");
      setEmailPass("");
      await refreshServerStatus();
      showToast(`Email verified & updated to ${updated.email}`);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleSetup2fa = async () => {
    setError(null);
    setBusy(true);
    try {
      const [secret] = await api.serverSetup2fa();
      setTotpSecret(secret);
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleEnable2fa = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      await api.serverEnable2fa(totpCode);
      setTotpSecret(null);
      setTotpCode("");
      await refreshServerStatus();
      showToast("2FA is now enabled on your account!");
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleDisable2fa = async (e: React.FormEvent) => {
    e.preventDefault();
    setError(null);
    setBusy(true);
    try {
      await api.serverDisable2fa(totpCode);
      setTotpCode("");
      await refreshServerStatus();
      showToast("2FA has been disabled");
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

  return (
    <div
      className="fixed inset-0 z-50 bg-black/75 backdrop-blur-md flex items-center justify-center p-4"
      onClick={() => setOpen(false)}
    >
      <div
        onClick={(e) => e.stopPropagation()}
        className="osa-modal-pop w-full max-w-[460px] max-h-[88vh] overflow-y-auto rounded-3xl bg-[#111111] border border-white/[0.1] shadow-2xl"
      >
        {/* Header */}
        <div className="px-6 pt-5 pb-4 border-b border-white/[0.08] flex items-center justify-between sticky top-0 bg-[#111111] z-10">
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
          {!online ? (
            <div className="text-center py-6 flex flex-col items-center gap-3 text-[13px] text-[#A0A0A0]">
              <Server size={28} className="text-white/20" />
              <p>Unable to connect right now. Check your internet connection and retry.</p>
              <button
                onClick={() => void refreshServerStatus()}
                className="px-4 py-2 rounded-xl bg-white/[0.08] hover:bg-white/[0.14] text-white text-[12.5px] font-medium cursor-pointer"
              >
                Retry Connection
              </button>
            </div>
          ) : user ? (
            /* Logged-in Account Center */
            <div className="flex flex-col gap-4">
              {/* User Banner */}
              <div className="p-4 rounded-2xl bg-[#090909] border border-[#D8F5C4]/20 flex items-center gap-3.5">
                <div className="w-12 h-12 rounded-full bg-[#D8F5C4]/15 border border-[#D8F5C4]/30 flex items-center justify-center text-[#D8F5C4] text-[18px] font-bold shrink-0">
                  {user.username.slice(0, 1).toUpperCase()}
                </div>
                <div className="min-w-0 flex-1">
                  <div className="text-[15px] font-semibold text-white truncate flex items-center gap-2">
                    {user.username}
                    {user.totp_enabled && (
                      <span className="px-1.5 py-0.5 rounded text-[10px] bg-[#D8F5C4]/15 text-[#D8F5C4]">
                        2FA
                      </span>
                    )}
                  </div>
                  <div className="text-[12px] text-[#A0A0A0] truncate">{user.email}</div>
                </div>
              </div>

              {/* Management Tabs */}
              <div className="grid grid-cols-3 gap-1.5 p-1 rounded-xl bg-[#090909] border border-white/[0.07]">
                <button
                  onClick={() => {
                    setTab("profile");
                    setError(null);
                  }}
                  className={`py-2 rounded-lg text-[12px] font-semibold flex items-center justify-center gap-1.5 cursor-pointer ${
                    tab === "profile"
                      ? "bg-[#D8F5C4] text-[#080808]"
                      : "text-[#A0A0A0] hover:text-white"
                  }`}
                >
                  <User size={13} /> Profile
                </button>
                <button
                  onClick={() => {
                    setTab("email");
                    setError(null);
                  }}
                  className={`py-2 rounded-lg text-[12px] font-semibold flex items-center justify-center gap-1.5 cursor-pointer ${
                    tab === "email"
                      ? "bg-[#D8F5C4] text-[#080808]"
                      : "text-[#A0A0A0] hover:text-white"
                  }`}
                >
                  <Mail size={13} /> Email
                </button>
                <button
                  onClick={() => {
                    setTab("security");
                    setError(null);
                  }}
                  className={`py-2 rounded-lg text-[12px] font-semibold flex items-center justify-center gap-1.5 cursor-pointer ${
                    tab === "security"
                      ? "bg-[#D8F5C4] text-[#080808]"
                      : "text-[#A0A0A0] hover:text-white"
                  }`}
                >
                  <ShieldCheck size={13} /> Security
                </button>
              </div>

              {error && (
                <div className="text-[12px] text-red-400 bg-red-500/10 border border-red-500/20 rounded-xl px-3 py-2">
                  {error}
                </div>
              )}

              {/* TAB 1: PROFILE & CLOUD SYNC */}
              {tab === "profile" && (
                <div className="flex flex-col gap-4">
                  <form onSubmit={handleChangeUsername} className="flex flex-col gap-2">
                    <label className="text-[12px] text-[#A0A0A0]">Change Username</label>
                    <div className="flex gap-2">
                      <input
                        type="text"
                        required
                        minLength={3}
                        value={newUsername}
                        onChange={(e) => setNewUsername(e.target.value)}
                        placeholder={user.username}
                        className="flex-1 h-10 px-3 rounded-xl bg-[#090909] border border-white/[0.1] focus:border-[#D8F5C4]/50 focus:outline-none text-[13px] text-white"
                      />
                      <button
                        type="submit"
                        disabled={busy}
                        className="px-4 h-10 rounded-xl bg-white/[0.1] hover:bg-[#D8F5C4] hover:text-[#080808] text-[12.5px] font-semibold text-white transition-colors cursor-pointer disabled:opacity-50"
                      >
                        Save
                      </button>
                    </div>
                  </form>

                  <div className="pt-2 border-t border-white/[0.08] flex flex-col gap-2">
                    <span className="text-[12px] text-[#A0A0A0]">Cloud Sync (Favorites & Playlists)</span>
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
                  </div>

                  <button
                    onClick={() => void handleLogout()}
                    disabled={busy}
                    className="flex items-center justify-center gap-2 py-2.5 rounded-xl bg-red-500/12 hover:bg-red-500/20 text-red-300 text-[12.5px] font-medium cursor-pointer mt-1"
                  >
                    <LogOut size={14} /> Sign Out
                  </button>
                </div>
              )}

              {/* TAB 2: CHANGE EMAIL WITH SMTP VERIFICATION */}
              {tab === "email" && (
                <div className="flex flex-col gap-3.5">
                  <p className="text-[12px] text-[#A0A0A0]">
                    Changing your email sends a 6-digit verification code to the new address via SMTP.
                  </p>
                  {!emailCodeSent ? (
                    <form onSubmit={handleRequestEmailChange} className="flex flex-col gap-2.5">
                      <input
                        type="email"
                        required
                        value={newEmail}
                        onChange={(e) => setNewEmail(e.target.value)}
                        placeholder="New email address"
                        className="h-10 px-3.5 rounded-xl bg-[#090909] border border-white/[0.1] focus:border-[#D8F5C4]/50 focus:outline-none text-[13px] text-white"
                      />
                      <input
                        type="password"
                        required
                        value={emailPass}
                        onChange={(e) => setEmailPass(e.target.value)}
                        placeholder="Current password"
                        className="h-10 px-3.5 rounded-xl bg-[#090909] border border-white/[0.1] focus:border-[#D8F5C4]/50 focus:outline-none text-[13px] text-white"
                      />
                      <button
                        type="submit"
                        disabled={busy}
                        className="h-10 rounded-xl bg-[#D8F5C4] text-[#080808] text-[13px] font-semibold flex items-center justify-center gap-2 cursor-pointer disabled:opacity-50"
                      >
                        {busy && <Loader2 size={14} className="animate-spin" />}
                        Send Verification Code
                      </button>
                    </form>
                  ) : (
                    <form onSubmit={handleConfirmEmailChange} className="flex flex-col gap-2.5">
                      <div className="text-[12px] text-[#D8F5C4]">
                        Enter the 6-digit code sent to <b>{newEmail}</b>:
                      </div>
                      <input
                        type="text"
                        required
                        maxLength={6}
                        value={emailCode}
                        onChange={(e) => setEmailCode(e.target.value)}
                        placeholder="123456"
                        className="h-11 px-3.5 rounded-xl bg-[#090909] border border-[#D8F5C4]/40 text-center tracking-[0.4em] text-[16px] font-bold text-white focus:outline-none"
                      />
                      <div className="flex gap-2">
                        <button
                          type="button"
                          onClick={() => setEmailCodeSent(false)}
                          className="flex-1 h-10 rounded-xl bg-white/[0.08] text-white text-[12.5px] cursor-pointer"
                        >
                          Back
                        </button>
                        <button
                          type="submit"
                          disabled={busy}
                          className="flex-1 h-10 rounded-xl bg-[#D8F5C4] text-[#080808] text-[13px] font-semibold cursor-pointer disabled:opacity-50"
                        >
                          Verify & Update
                        </button>
                      </div>
                    </form>
                  )}
                </div>
              )}

              {/* TAB 3: PASSWORD & 2FA (TOTP) */}
              {tab === "security" && (
                <div className="flex flex-col gap-5">
                  <form onSubmit={handleChangePassword} className="flex flex-col gap-2.5">
                    <div className="text-[12.5px] font-semibold text-white flex items-center gap-1.5">
                      <KeyRound size={14} className="text-[#D8F5C4]" /> Change Password
                    </div>
                    <input
                      type="password"
                      required
                      value={curPass}
                      onChange={(e) => setCurPass(e.target.value)}
                      placeholder="Current password"
                      className="h-10 px-3.5 rounded-xl bg-[#090909] border border-white/[0.1] focus:border-[#D8F5C4]/50 focus:outline-none text-[13px] text-white"
                    />
                    <input
                      type="password"
                      required
                      minLength={6}
                      value={newPass}
                      onChange={(e) => setNewPass(e.target.value)}
                      placeholder="New password (min 6 chars)"
                      className="h-10 px-3.5 rounded-xl bg-[#090909] border border-white/[0.1] focus:border-[#D8F5C4]/50 focus:outline-none text-[13px] text-white"
                    />
                    <button
                      type="submit"
                      disabled={busy}
                      className="h-10 rounded-xl bg-white/[0.1] hover:bg-[#D8F5C4] hover:text-[#080808] text-white text-[12.5px] font-semibold transition-colors cursor-pointer disabled:opacity-50"
                    >
                      Update Password
                    </button>
                  </form>

                  <div className="pt-4 border-t border-white/[0.08] flex flex-col gap-3">
                    <div className="flex items-center justify-between">
                      <span className="text-[12.5px] font-semibold text-white flex items-center gap-1.5">
                        <ShieldCheck size={14} className="text-[#D8F5C4]" /> Two-Factor Auth (2FA)
                      </span>
                      <span
                        className={`text-[11px] px-2 py-0.5 rounded-full font-semibold ${
                          user.totp_enabled
                            ? "bg-[#D8F5C4]/15 text-[#D8F5C4]"
                            : "bg-white/[0.08] text-[#A0A0A0]"
                        }`}
                      >
                        {user.totp_enabled ? "Enabled" : "Disabled"}
                      </span>
                    </div>

                    {user.totp_enabled ? (
                      <form onSubmit={handleDisable2fa} className="flex gap-2">
                        <input
                          type="text"
                          required
                          maxLength={6}
                          value={totpCode}
                          onChange={(e) => setTotpCode(e.target.value)}
                          placeholder="6-digit code to disable"
                          className="flex-1 h-10 px-3 rounded-xl bg-[#090909] border border-white/[0.1] text-[13px] text-white"
                        />
                        <button
                          type="submit"
                          disabled={busy}
                          className="px-4 h-10 rounded-xl bg-red-500/15 hover:bg-red-500/25 text-red-300 text-[12.5px] font-semibold cursor-pointer"
                        >
                          Disable
                        </button>
                      </form>
                    ) : totpSecret ? (
                      <form onSubmit={handleEnable2fa} className="flex flex-col gap-2.5">
                        <div className="p-3 rounded-xl bg-[#090909] border border-white/[0.08] text-[12px] flex flex-col gap-1.5">
                          <span className="text-[#A0A0A0]">
                            Add this secret key in Google Authenticator or Authy:
                          </span>
                          <div className="flex items-center justify-between gap-2">
                            <code className="text-[#D8F5C4] font-mono text-[12.5px] break-all">
                              {totpSecret}
                            </code>
                            <button
                              type="button"
                              onClick={() => {
                                void navigator.clipboard.writeText(totpSecret);
                                setCopiedSecret(true);
                                window.setTimeout(() => setCopiedSecret(false), 2000);
                              }}
                              className="p-1.5 rounded-lg bg-white/[0.08] text-white cursor-pointer shrink-0"
                            >
                              {copiedSecret ? <Check size={14} className="text-[#D8F5C4]" /> : <Copy size={14} />}
                            </button>
                          </div>
                        </div>
                        <div className="flex gap-2">
                          <input
                            type="text"
                            required
                            maxLength={6}
                            value={totpCode}
                            onChange={(e) => setTotpCode(e.target.value)}
                            placeholder="Enter 6-digit code"
                            className="flex-1 h-10 px-3 rounded-xl bg-[#090909] border border-white/[0.1] text-[13px] text-white"
                          />
                          <button
                            type="submit"
                            disabled={busy}
                            className="px-4 h-10 rounded-xl bg-[#D8F5C4] text-[#080808] text-[12.5px] font-semibold cursor-pointer"
                          >
                            Verify & Enable
                          </button>
                        </div>
                      </form>
                    ) : (
                      <button
                        type="button"
                        onClick={() => void handleSetup2fa()}
                        disabled={busy}
                        className="h-10 rounded-xl bg-[#D8F5C4] text-[#080808] text-[12.5px] font-semibold cursor-pointer disabled:opacity-50"
                      >
                        Set Up Authenticator 2FA
                      </button>
                    )}
                  </div>
                </div>
              )}
            </div>
          ) : (
            /* Sign In / Create Account Form */
            <form onSubmit={handleAuthSubmit} className="flex flex-col gap-3.5">
              <Logo variant="about" className="py-1" />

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
                    setNeeds2fa(false);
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
                    setNeeds2fa(false);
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

              {needs2fa && mode === "login" && (
                <input
                  type="text"
                  required
                  maxLength={6}
                  value={loginTotp}
                  onChange={(e) => setLoginTotp(e.target.value)}
                  placeholder="6-digit 2FA Authenticator Code"
                  className="h-11 px-3.5 rounded-xl bg-[#090909] border border-[#D8F5C4]/50 text-center tracking-[0.35em] font-bold text-[15px] text-white focus:outline-none"
                />
              )}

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
