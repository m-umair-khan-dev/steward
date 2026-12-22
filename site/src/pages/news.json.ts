// SPDX-FileCopyrightText: 2026 Muhammad Umair Khan <umair.ims19@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
//
// The news the bell reads (P6-T34, public/news.js). Built with the site, so
// it changes on every deploy; an open page asks for it again now and then.
import { news, link } from "../lib/news";

export async function GET() {
  const items = (await news()).map((n) => ({ ...n, href: link(n.href) }));
  return new Response(JSON.stringify({ items }), { headers: { "content-type": "application/json" } });
}
