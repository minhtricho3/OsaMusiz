import React from "react";
import {
  Home,
  Search,
  Library,
  Heart,
  Clock,
  ListMusic,
  Settings,
  PanelLeftClose,
  PanelLeftOpen,
  FolderPlus,
  User,
} from "lucide-react";
import { Logo } from "@/components/Logo";
import { usePlayerStore } from "@/stores/usePlayerStore";
import { api } from "@/services/api";
import { t } from "@/i18n";
import type { NavRoute } from "@/types";

interface NavItem {
  id: NavRoute;
  label: string;
  icon: React.FC<{ size?: number; className?: string }>;
}

const NAV_ITEMS: NavItem[] = [
  { id: "home", label: "Home", icon: Home },
  { id: "search", label: "Search", icon: Search },
  { id: "library", label: "Library", icon: Library },
  { id: "favorites", label: "Favorites", icon: Heart },
  { id: "recent", label: "Recently Played", icon: Clock },
  { id: "playlists", label: "Playlists", icon: ListMusic },
  { id: "settings", label: "Settings", icon: Settings },
];

export const Sidebar: React.FC = () => {
  const route = usePlayerStore((s) => s.route);
  const setRoute = usePlayerStore((s) => s.setRoute);
  const collapsed = usePlayerStore((s) => s.settings?.sidebar_collapsed ?? false);
  const lang = usePlayerStore((s) => s.settings?.language ?? "en");
  const updateSettings = usePlayerStore((s) => s.updateSettings);
  const showToast = usePlayerStore((s) => s.showToast);
  const serverStatus = usePlayerStore((s) => s.serverStatus);
  const setAccountModalOpen = usePlayerStore((s) => s.setAccountModalOpen);

  const toggleCollapse = () => {
    void updateSettings({ sidebar_collapsed: !collapsed });
  };

  const handleImport = async () => {
    try {
      const res = await api.pickAndImportFolder();
      if (res) {
        showToast(
          `Imported ${res.added} new track${res.added === 1 ? "" : "s"} (${res.total_in_library} total)`
        );
      }
    } catch (err) {
      showToast(String(err));
    }
  };

  return (
    <aside
      className={`h-full bg-[#090909] border-r border-white/[0.08] flex flex-col justify-between transition-[width] duration-200 ease-out shrink-0 select-none ${
        collapsed ? "w-[68px]" : "w-[226px]"
      }`}
    >
      <div className="flex flex-col gap-5 pt-4 px-3">
        {/* Brand Header */}
        <div className="flex items-center justify-between gap-1 min-h-[42px]">
          <button
            onClick={() => setRoute("home")}
            className="flex-1 min-w-0 text-left focus:outline-none cursor-pointer"
            title="OsaMusiz"
          >
            <Logo collapsed={collapsed} />
          </button>
          {!collapsed && (
            <button
              onClick={toggleCollapse}
              title="Collapse sidebar"
              className="p-1.5 rounded-lg text-[#A0A0A0] hover:text-white hover:bg-white/[0.06] transition-colors cursor-pointer"
            >
              <PanelLeftClose size={16} />
            </button>
          )}
        </div>

        {/* Navigation */}
        <nav className="flex flex-col gap-1">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const active = route === item.id;
            const label = t(lang, item.id);
            return (
              <button
                key={item.id}
                onClick={() => setRoute(item.id)}
                title={collapsed ? label : undefined}
                className={`group relative flex items-center gap-3 rounded-xl px-3 py-2.5 text-[13.5px] font-medium transition-all duration-150 cursor-pointer ${
                  collapsed ? "justify-center px-0" : ""
                } ${
                  active
                    ? "bg-[#D8F5C4]/[0.12] text-[#D8F5C4]"
                    : "text-[#A0A0A0] hover:text-white hover:bg-white/[0.05]"
                }`}
              >
                {active && (
                  <span className="absolute left-0 top-1/2 -translate-y-1/2 w-[3px] h-5 rounded-r-full bg-[#D8F5C4]" />
                )}
                <Icon
                  size={18}
                  className={
                    active
                      ? "text-[#D8F5C4] shrink-0"
                      : "text-[#8A8A8A] group-hover:text-white shrink-0"
                  }
                />
                {!collapsed && <span className="truncate">{label}</span>}
              </button>
            );
          })}
        </nav>
      </div>

      {/* Bottom Actions: Account + Server Status + Import */}
      <div className="p-3 border-t border-white/[0.06] flex flex-col gap-2">
        <button
          onClick={() => setAccountModalOpen(true)}
          title={
            serverStatus?.user
              ? `${serverStatus.user.username} (Cloud Sync)`
              : "Sign In / OsaMusiz Server"
          }
          className={`flex items-center gap-2.5 rounded-xl px-3 py-2 text-[12.5px] font-medium bg-[#121212] hover:bg-white/[0.08] text-white border border-white/[0.07] transition-all cursor-pointer ${
            collapsed ? "justify-center px-0" : ""
          }`}
        >
          <div className="relative shrink-0">
            <User size={16} className="text-[#D8F5C4]" />
            <span
              className={`absolute -right-0.5 -bottom-0.5 w-2 h-2 rounded-full border border-[#090909] ${
                serverStatus?.online ? "bg-[#D8F5C4]" : "bg-red-400"
              }`}
            />
          </div>
          {!collapsed && (
            <div className="min-w-0 text-left flex-1">
              <div className="truncate font-semibold leading-tight">
                {serverStatus?.user ? serverStatus.user.username : t(lang, "signIn")}
              </div>
              <div className="text-[10.5px] text-[#A0A0A0] truncate">
                {serverStatus?.user ? serverStatus.user.email : t(lang, "accountSync")}
              </div>
            </div>
          )}
        </button>

        <button
          onClick={handleImport}
          title={t(lang, "importFolder")}
          className={`flex items-center gap-2.5 rounded-xl px-3 py-2.5 text-[13px] font-medium bg-white/[0.04] hover:bg-[#D8F5C4]/[0.14] text-white/85 hover:text-[#D8F5C4] border border-white/[0.06] transition-colors cursor-pointer ${
            collapsed ? "justify-center px-0" : ""
          }`}
        >
          <FolderPlus size={17} className="shrink-0" />
          {!collapsed && <span className="truncate">{t(lang, "importFolder")}</span>}
        </button>

        {collapsed && (
          <button
            onClick={toggleCollapse}
            title="Expand sidebar"
            className="flex items-center justify-center p-2 rounded-xl text-[#A0A0A0] hover:text-white hover:bg-white/[0.06] transition-colors cursor-pointer"
          >
            <PanelLeftOpen size={16} />
          </button>
        )}
      </div>
    </aside>
  );
};
