# ADR 0018: The website on GitHub Pages

- Status: accepted (product owner, 2026-12-13)
- Phase: 6 (P6-T10, resumed)

## Context

DESIGN.md §9.5 planned the site and the apt repository together, served by
Caddy from `compose.yaml` on a host of our own. No such host exists yet, the
apt repository is still planned, and the product owner wants the site live
and shareable now. The repository is public, so GitHub Pages hosts a static
site from it for free.

## Decision

1. **GitHub Pages, from this repository.** `.github/workflows/pages.yml`
   builds `site/` and publishes it on every push to main that changes the
   site or `docs/screenshots/`, and by hand from the Actions tab. The address
   is `https://m-umair-khan-dev.github.io/steward/`; a domain of our own can
   come later (Settings › Pages, plus a DNS record) with `BASE_PATH=/`.
2. **The site works in a folder.** Astro's `base` comes from `BASE_PATH`;
   every link goes through `u()` (`site/src/lib/url.ts`) and the guide's
   Markdown uses relative links, so the same build works at `/` and at
   `/steward/`.
3. **Downloads come from GitHub Releases.** The download page links to the
   newest release, where the Release workflow already puts a .deb for each
   Ubuntu release and `SHA256SUMS`. The apt repository instructions return
   with the repository.
4. **The checks run in CI on every pull request** (job `site`, part of the
   gate): the build, a link check over `dist/`, and E6-08 in Playwright's
   Chromium on a phone, a laptop and a monitor. CI installs Node and the
   browser directly, as the deploy does; locally `make site`, `make
   site-test` and `make site-preview` run the same steps in the pinned Node
   and Playwright images (`docker/versions.env`).
5. **Privacy holds.** No cookies, analytics, third-party fonts or scripts.
   GitHub keeps visitors' IP addresses in its logs; the privacy page says so.

## Consequences

- The site updates itself when a release's changelog entry reaches main.
- `compose.yaml`'s `web` service and `docker/web.Dockerfile` stay for a
  later self-hosted site with the apt repository; they are not needed now.
- Settings › Pages must keep "GitHub Actions" as its source.
