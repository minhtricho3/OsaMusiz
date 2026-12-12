export type Locale = "en" | "vi";

const DICT: Record<Locale, Record<string, string>> = {
  en: {
    home: "Home",
    search: "Search",
    library: "Library",
    favorites: "Favorites",
    recent: "Recently Played",
    playlists: "Playlists",
    settings: "Settings",
    importFolder: "Import Folder",
    signIn: "Sign In",
    accountSync: "Account & Sync",
  },
  vi: {
    home: "Trang chủ",
    search: "Tìm kiếm",
    library: "Thư viện",
    favorites: "Yêu thích",
    recent: "Nghe gần đây",
    playlists: "Danh sách phát",
    settings: "Cài đặt",
    importFolder: "Nhập thư mục nhạc",
    signIn: "Đăng nhập",
    accountSync: "Tài khoản & Đồng bộ",
  },
};

export function t(locale: string | undefined, key: string): string {
  const lang: Locale = locale === "vi" ? "vi" : "en";
  return DICT[lang][key] ?? DICT.en[key] ?? key;
}
