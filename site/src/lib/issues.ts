// Open issues to start with (P6-T30), read once when the site is built:
// those labelled "good first issue" or "help wanted". Visitors' browsers
// never contact GitHub. Without a token (a local build or CI) the list is
// unknown and the page links to GitHub's own list instead.

export interface Issue { number: number; title: string; url: string; labels: string[]; comments: number }

const REPO_API = "https://api.github.com/repos/m-umair-khan-dev/steward/issues";
const LABELS = ["good first issue", "help wanted"];

export async function starterIssues(): Promise<Issue[] | null> {
  const token = process.env.GITHUB_TOKEN;
  if (!token) return null;
  try {
    const seen = new Map<number, Issue>();
    for (const label of LABELS) {
      const response = await fetch(`${REPO_API}?state=open&per_page=20&labels=${encodeURIComponent(label)}`, {
        headers: { authorization: `bearer ${token}`, accept: "application/vnd.github+json" },
      });
      if (!response.ok) return null;
      for (const it of (await response.json()) as any[]) {
        if (it.pull_request) continue;
        seen.set(it.number, {
          number: it.number,
          title: String(it.title),
          url: String(it.html_url),
          labels: (it.labels ?? []).map((l: any) => String(l.name)),
          comments: Number(it.comments ?? 0),
        });
      }
    }
    return [...seen.values()].sort((a, b) => b.number - a.number).slice(0, 6);
  } catch {
    return null;
  }
}
