// Every link and asset goes through here, so the site works at "/" and in a
// folder such as "/steward/" (GitHub Pages).
const base = import.meta.env.BASE_URL.endsWith("/") ? import.meta.env.BASE_URL : `${import.meta.env.BASE_URL}/`;

export function u(path = ""): string {
  return base + path.replace(/^\//, "");
}

export const REPO = "https://github.com/m-umair-khan-dev/steward";
