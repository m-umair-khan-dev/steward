// The newest published release (P6-T18), read once when the site is built
// for GitHub Pages, so the download page links only to files that exist:
// a version merged into main but not yet released never shows, and a
// release without a given file (an older one without the Flatpak) shows
// no button for it. Local builds and CI (no GITHUB_TOKEN) use the app's
// metainfo instead and assume every file is there.

export interface Release {
  version: string;
  date: string;
  /** File names attached to the release; null when unknown (assume all). */
  assets: Set<string> | null;
}

let cached: Promise<Release | null> | undefined;

export function latestRelease(): Promise<Release | null> {
  cached ??= load();
  return cached;
}

async function load(): Promise<Release | null> {
  const token = process.env.GITHUB_TOKEN;
  if (!token) return null;
  try {
    const response = await fetch("https://api.github.com/repos/m-umair-khan-dev/steward/releases/latest", {
      headers: { authorization: `bearer ${token}`, accept: "application/vnd.github+json" },
    });
    if (!response.ok) return null;
    const json: any = await response.json();
    const version = String(json.tag_name ?? "").replace(/^v/, "");
    if (!/^\d+\.\d+\.\d+/.test(version)) return null;
    return {
      version,
      date: String(json.published_at ?? "").slice(0, 10),
      assets: new Set((json.assets ?? []).map((a: any) => String(a.name))),
    };
  } catch {
    return null;
  }
}
