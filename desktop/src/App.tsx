import React, { useEffect } from "react";
import { Sidebar } from "@/components/Sidebar";
import { BottomPlayer } from "@/components/BottomPlayer";
import { RightPanel } from "@/components/RightPanel";
import { FullscreenLyrics } from "@/components/FullscreenLyrics";
import { YouTubeEmbedPlayer } from "@/components/YouTubeEmbedPlayer";
import { AccountModal } from "@/components/AccountModal";
import { HomePage } from "@/pages/HomePage";
import { SearchPage } from "@/pages/SearchPage";
import { LibraryPage } from "@/pages/LibraryPage";
import { SettingsPage } from "@/pages/SettingsPage";
import { usePlayerStore } from "@/stores/usePlayerStore";
import { useKeyboardShortcuts } from "@/hooks/useKeyboardShortcuts";

export const App: React.FC = () => {
  const initListeners = usePlayerStore((s) => s.initListeners);
  const route = usePlayerStore((s) => s.route);
  const toast = usePlayerStore((s) => s.toast);

  useKeyboardShortcuts();

  useEffect(() => {
    let cleanup: (() => void) | undefined;
    void initListeners().then((fn) => {
      cleanup = fn;
    });
    return () => cleanup?.();
  }, []);

  const renderPage = () => {
    switch (route) {
      case "home":
        return <HomePage />;
      case "search":
        return <SearchPage />;
      case "library":
        return <LibraryPage initialTab="all" title="Library" />;
      case "favorites":
        return <LibraryPage initialTab="favorites" title="Favorites" />;
      case "recent":
        return <LibraryPage initialTab="recent" title="Recently Played" />;
      case "playlists":
        return <LibraryPage initialTab="playlists" title="Playlists" />;
      case "settings":
        return <SettingsPage />;
    }
  };

  return (
    <div className="h-screen w-screen bg-[#080808] text-white flex flex-col overflow-hidden">
      <div className="flex-1 flex min-h-0 overflow-hidden">
        <Sidebar />
        <main className="flex-1 min-w-0 overflow-y-auto px-7 pt-6">
          <div key={route} className="osa-page-enter">
            {renderPage()}
          </div>
        </main>
        <RightPanel />
      </div>

      <BottomPlayer />
      <FullscreenLyrics />
      <YouTubeEmbedPlayer />
      <AccountModal />

      {toast && (
        <div className="osa-toast-in fixed bottom-24 right-6 z-50 px-4 py-2.5 rounded-xl bg-[#181818] border border-[#D8F5C4]/30 text-[13px] text-white shadow-2xl">
          {toast}
        </div>
      )}
    </div>
  );
};
