// The guide's look (P6-T22): an icon for every page and section, and the
// screenshot that shows each page's subject, where there is one. Icons are
// drawn here as plain 24×24 line paths, in the site's own style.
export const SECTIONS = [
  { name: "Start", blurb: "Install Steward and find your way around.", icon: "M5 21V4h11l-2 4 2 4H5" },
  { name: "Everyday", blurb: "Browsing, finding, moving and tidying up as you go.", icon: "M4 5h16v15H4zM4 10h16M9 3v4M15 3v4" },
  { name: "Tools", blurb: "The bigger helpers: Tidy, Free Up Space, workspaces and more.", icon: "M14.7 6.3a4 4 0 0 0-5.4 5.4L3 18l3 3 6.3-6.3a4 4 0 0 0 5.4-5.4l-2.6 2.6-2.4-.6-.6-2.4z" },
  { name: "Reference", blurb: "Every setting and shortcut, and what to do when something is off.", icon: "M4 4h6a3 3 0 0 1 3 3v13a2.5 2.5 0 0 0-2.5-2.5H4zM20 4h-4a3 3 0 0 0-3 3v13a2.5 2.5 0 0 1 2.5-2.5H20z" },
] as const;

export const ICONS: Record<string, string> = {
  install: "M12 3v12M7 10l5 5 5-5M5 21h14",
  tips: "M9 18h6M10 21h4M12 3a6 6 0 0 0-4 10.5c.7.7 1 1.5 1 2.5h6c0-1 .3-1.8 1-2.5A6 6 0 0 0 12 3z",
  window: "M3 5h18v14H3zM3 9h18M9 9v10",
  admin: "M12 3l7 3v6c0 4.5-3 7.6-7 9-4-1.4-7-4.5-7-9V6zM12 9v4M12 16h.01",
  archives: "M3 6h18v4H3zM5 10v10h14V10M10 14h4",
  browse: "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z",
  "copy-move": "M8 8h11v13H8zM5 16V3h11",
  "folder-symbols": "M3 6h6l2 2h10v11H3zM12 11l1 2 2 .3-1.5 1.4.4 2.1-1.9-1-1.9 1 .4-2.1L9 13.3l2-.3z",
  palette: "M4 17l6-6-6-6M12 19h8",
  peek: "M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12zM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z",
  "rename-trash-undo": "M9 14L4 9l5-5M4 9h10a6 6 0 0 1 0 12h-3",
  search: "M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zM21 21l-5-5",
  sidebar: "M3 4h18v16H3zM9 4v16M5 8h2M5 11h2",
  tabs: "M3 9h18v11H3zM3 9V5h7v4M10 6h6v3",
  tags: "M3 12V3h9l9 9-9 9zM7.5 7.5h.01",
  versions: "M3 12a9 9 0 1 0 3-6.7M3 4v5h5M12 7v5l3 2",
  "about-this-computer": "M3 4h18v12H3zM8 20h8M12 16v4",
  assistants: "M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8zM19 16l.7 1.8L21.5 18.5l-1.8.7L19 21l-.7-1.8-1.8-.7 1.8-.7z",
  "dual-pane": "M3 4h18v16H3zM12 4v16M6 9h3M15 9h3",
  "free-up-space": "M12 3a9 9 0 1 0 9 9h-9zM15 3.5A9 9 0 0 1 20.5 9H15z",
  installed: "M12 3l8 4.5v9L12 21l-8-4.5v-9zM12 12l8-4.5M12 12v9M12 12L4 7.5",
  tidy: "M4 6h16M4 12h10M4 18h7M17 15l2 2 3-4",
  workspaces: "M12 3l9 5-9 5-9-5zM3 13l9 5 9-5",
  preferences: "M4 6h9M17 6h3M4 12h3M11 12h9M4 18h11M19 18h1M15 4v4M9 10v4M17 16v4",
  shortcuts: "M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M7 14h10",
  troubleshooting: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.6V14M12 17h.01",
};
const FALLBACK = "M6 3h9l4 4v14H6zM14 3v5h5";
export const iconFor = (slug: string) => ICONS[slug] ?? FALLBACK;
export const svg = (path: string, cls = "g-ic") =>
  `<svg class="${cls}" viewBox="0 0 24 24" aria-hidden="true" focusable="false"><path d="${path}" /></svg>`;

// The screenshot for a page: its subject, from docs/screenshots.
export const SHOTS: Record<string, { light: string; dark?: string; alt: string; width?: number; height?: number }> = {
  window: { light: "overview.png", alt: "Steward's window: the sidebar, the toolbar and a folder of cards", width: 1920, height: 1200 },
  tabs: { light: "tabs-light.png", alt: "Several folders open as tabs, one of them pinned" },
  browse: { light: "columns-light.png", alt: "The column view, each folder along the path in its own column" },
  palette: { light: "palette-light.png", alt: "The command palette with a few letters typed" },
  archives: { light: "archive-light.png", alt: "A zip archive opened like a folder, with Extract All" },
  "dual-pane": { light: "dual-pane-light.png", alt: "Two folders side by side" },
  tags: { light: "tags-light.png", alt: "Files with colour dots, and the tags in the sidebar" },
  search: { light: "search-light.png", alt: "The search box over a folder, with results ranked as you type" },
  "free-up-space": { light: "free-up-space-light.png", alt: "Free Up Space: a disk ring and suggestions in two groups" },
  installed: { light: "installed-light.png", alt: "The Installed page listing packages from apt, Snap and Flatpak" },
  tidy: { light: "tidy-light.png", alt: "The Tidy plan: files grouped under the folders they will move into" },
  "about-this-computer": { light: "about-light.png", alt: "About This Computer" },
  "folder-symbols": { light: "folder-light.png", dark: "folder-dark.png", alt: "Folders as cards, tinted and with symbols" },
  preferences: { light: "aqua-splash.png", alt: "Steward in the Aqua Splash palette, one of the colour choices in Preferences", width: 1920, height: 1200 },
};

// The three pages a newcomer should read first.
export const START_HERE = ["install", "window", "tidy"];
