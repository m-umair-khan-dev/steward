// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The same news as an Atom feed (P6-T34): a feed reader tells people about
// a new version or a website change even when no page of the site is open,
// with no server and no sign-up on our side.
import { news, link } from "../lib/news";
import { u } from "../lib/url";

const esc = (t: string) => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");

export async function GET({ site }: { site: URL }) {
  const items = await news();
  const abs = (href: string) => new URL(link(href), site).href;
  const updated = `${items[0]?.date ?? "2026-01-01"}T12:00:00Z`;
  const entries = items.map((n) => `  <entry>
    <id>${esc(abs("") + "#" + n.id)}</id>
    <title>${esc(n.title)}</title>
    <updated>${n.date}T12:00:00Z</updated>
    <link href="${esc(abs(n.href))}" />
    <category term="${n.kind}" />
    <summary>${esc(n.text)}</summary>
  </entry>`).join("\n");
  const xml = `<?xml version="1.0" encoding="utf-8"?>
<feed xmlns="http://www.w3.org/2005/Atom">
  <id>${esc(abs(""))}</id>
  <title>Steward news</title>
  <subtitle>New versions of Steward and what's new on its website</subtitle>
  <link href="${esc(abs(""))}" />
  <link rel="self" href="${esc(new URL(u("feed.xml"), site).href)}" />
  <updated>${updated}</updated>
  <author><name>Steward</name></author>
${entries}
</feed>
`;
  return new Response(xml, { headers: { "content-type": "application/atom+xml" } });
}
