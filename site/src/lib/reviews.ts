// Reviews and stars from GitHub, read once when the site is built
// (P6-T17). Reviews are discussions in the repository's "Reviews"
// category, written with the form in .github/DISCUSSION_TEMPLATE/reviews.yml.
// Visitors' browsers never contact GitHub: the site stays free of
// third-party requests. Without a token (a local build) or without the
// category, the site shows an invitation to write the first review.

export interface Review {
  title: string;
  rating: number;
  text: string;
  ubuntu: string;
  author: string;
  url: string;
  date: string;
  upvotes: number;
}

export interface Reviews {
  stars: number | null;
  reviews: Review[];
  average: number | null;
  /** Where to write one: the new-discussion form in the category. */
  writeUrl: string;
  listUrl: string;
}

const OWNER = "m-umair-khan-dev";
const NAME = "steward";
const CATEGORY = "reviews";

/** "### Rating\n\n★★★★☆ 4: very good" → the sections of a form's body. */
export function sections(body: string): Record<string, string> {
  const out: Record<string, string> = {};
  const parts = body.split(/^###\s+/m).slice(1);
  for (const part of parts) {
    const [head, ...rest] = part.split("\n");
    out[head.trim().toLowerCase()] = rest.join("\n").trim();
  }
  return out;
}

/** A review as plain words: pictures (HTML or Markdown) and other tags
 * left out, as a card shows text only. */
export function plain(text: string): string {
  return text
    .replace(/\r/g, "")
    .replace(/<img\b[^>]*>/gi, "")
    .replace(/!\[[^\]]*\]\([^)]*\)/g, "")
    .replace(/<\/?[a-z][^>]*>/gi, "")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
}

export function parseReview(
  body: string,
): { rating: number; text: string; ubuntu: string } | null {
  const s = sections(body);
  const rating = Number((s["rating"] ?? "").match(/[1-5]/)?.[0] ?? NaN);
  const text = plain(s["your review"] ?? "");
  if (!(rating >= 1 && rating <= 5) || !text) return null;
  // "None" is the form's own answer for no release given.
  const ubuntu = (s["ubuntu version"] ?? "")
    .replace(/^(_No response_|None)$/i, "")
    .trim();
  return { rating, text, ubuntu };
}

let cached: Promise<Reviews> | undefined;

export function getReviews(): Promise<Reviews> {
  cached ??= load();
  return cached;
}

async function load(): Promise<Reviews> {
  const repo = `https://github.com/${OWNER}/${NAME}`;
  const empty: Reviews = {
    stars: null,
    reviews: [],
    average: null,
    writeUrl: `${repo}/discussions/new?category=${CATEGORY}`,
    listUrl: `${repo}/discussions/categories/${CATEGORY}`,
  };
  // For checking the page by eye: sample discussions from a file.
  const fixture = process.env.REVIEWS_FIXTURE;
  if (fixture) {
    const { readFileSync } = await import("node:fs");
    const sample = JSON.parse(readFileSync(fixture, "utf8"));
    return summarise(empty, sample.stars ?? null, sample.nodes ?? []);
  }
  const token = process.env.GITHUB_TOKEN;
  if (!token) return empty;
  async function ask(
    query: string,
    variables: Record<string, string>,
  ): Promise<any> {
    const response = await fetch("https://api.github.com/graphql", {
      method: "POST",
      headers: {
        authorization: `bearer ${token}`,
        "content-type": "application/json",
      },
      body: JSON.stringify({ query, variables }),
    });
    // A missing category is an error with partial data: keep the data.
    return (await response.json())?.data;
  }
  try {
    const first = await ask(
      `query($owner: String!, $name: String!, $slug: String!) {
      repository(owner: $owner, name: $name) { stargazerCount discussionCategory(slug: $slug) { id } }
    }`,
      { owner: OWNER, name: NAME, slug: CATEGORY },
    );
    const repository = first?.repository;
    if (!repository) return empty;
    const stars: number | null = repository.stargazerCount ?? null;
    const category: string | undefined = repository.discussionCategory?.id;
    if (!category) return { ...empty, stars };
    const second = await ask(
      `query($owner: String!, $name: String!, $category: ID!) {
      repository(owner: $owner, name: $name) {
        discussions(first: 100, categoryId: $category, orderBy: {field: CREATED_AT, direction: DESC}) {
          nodes { title body url createdAt upvoteCount author { login } }
        }
      }
    }`,
      { owner: OWNER, name: NAME, category },
    );
    return summarise(
      empty,
      stars,
      second?.repository?.discussions?.nodes ?? [],
    );
  } catch {
    return empty;
  }
}

function summarise(
  empty: Reviews,
  stars: number | null,
  nodes: any[],
): Reviews {
  const reviews: Review[] = [];
  for (const node of nodes) {
    const parsed = parseReview(node.body ?? "");
    if (!parsed) continue;
    reviews.push({
      title: String(node.title ?? "")
        .replace(/^Review:\s*/i, "")
        .trim(),
      ...parsed,
      author: node.author?.login ?? "someone",
      url: node.url,
      date: node.createdAt,
      upvotes: node.upvoteCount ?? 0,
    });
  }
  const average = reviews.length
    ? reviews.reduce((a, r) => a + r.rating, 0) / reviews.length
    : null;
  return { ...empty, stars, reviews, average };
}
