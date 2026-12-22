// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//
// News (P6-T34): what the bell in the header lists, what news.json serves
// to open pages and what feed.xml gives feed readers. Two kinds:
//   - a new version: one item per release note (src/content/changelog), so
//     a release needs nothing extra here;
//   - something new on the website: written by hand in SITE below.
// Write each one for people who use Steward, in plain words: what they can
// now see or do, not how it was built (AGENTS.md, release-notes rules).
import { getCollection } from "astro:content";
import { u } from "./url";

export interface NewsItem {
  /** Never changes once published: the bell remembers what was read by id. */
  id: string;
  kind: "version" | "site";
  /** YYYY-MM-DD */
  date: string;
  title: string;
  text: string;
  /** A path on this site (no base), or a full address. */
  href: string;
  /** Show it as a strip under the header too, until it is read. */
  banner?: boolean;
}

// Newest first. Add a line here when the website gains something worth a
// visit; keep the id for good once it is out.
const SITE: Omit<NewsItem, "kind">[] = [
  {
    id: "site-2026-12-22-news",
    date: "2026-12-22",
    title: "News, with a bell",
    text: "The bell at the top lists new versions of Steward and what's new on this website. Turn on notifications there to hear about them while the site is open, or follow the feed.",
    href: "",
  },
  {
    id: "site-2026-12-22-download",
    date: "2026-12-22",
    title: "A new download page",
    text: "Each download is a card in its system's colours, now with Arch Linux and CachyOS. On a phone you swipe through them, or send the page to your PC.",
    href: "download/",
  },
  {
    id: "site-2026-12-19-reviews",
    date: "2026-12-19",
    title: "Every review on the home page",
    text: "What people say about Steward now drifts across the home page, all of it, not just the newest.",
    href: "reviews/",
  },
  {
    id: "site-2026-12-17-search",
    date: "2026-12-17",
    title: "Search the whole website",
    text: "Find any page of the guide, the changelog or the download steps by typing a few words.",
    href: "search/",
  },
];

const ver = (v: string) => v.split(".").map(Number).reduce((n, x) => n * 1000 + x, 0);
const day = (d: Date) => d.toISOString().slice(0, 10);

/** Every item, newest first; the newest few versions only. */
export async function news(): Promise<NewsItem[]> {
  const releases = (await getCollection("changelog"))
    .sort((a, b) => b.data.date.valueOf() - a.data.date.valueOf() || ver(b.data.version) - ver(a.data.version))
    .slice(0, 6)
    .map((r): NewsItem => ({
      id: `v${r.data.version}`,
      kind: "version",
      date: day(r.data.date),
      title: `Steward ${r.data.version} is out`,
      text: r.data.summary,
      href: `changelog/#v${r.data.version}`,
    }));
  const site = SITE.map((s): NewsItem => ({ ...s, kind: "site" }));
  // Same day: a version first; versions keep their newest-first order.
  return [...releases, ...site].sort((a, b) => b.date.localeCompare(a.date) || (a.kind === b.kind ? 0 : a.kind === "version" ? -1 : 1));
}

/** The address of an item, under this site's base. */
export const link = (href: string) => (/^https?:/.test(href) ? href : u(href));
