// The rating as a shields.io endpoint (P6-T17), for the README:
// https://img.shields.io/endpoint?url=<site>/badge/rating.json
import { getReviews } from "../../lib/reviews";

export async function GET() {
  const { average, reviews } = await getReviews();
  const message = average === null ? "be the first" : `${average.toFixed(1)}/5 (${reviews.length})`;
  const color = average === null ? "77216f" : average >= 4.5 ? "46a758" : average >= 3.5 ? "e9c13a" : "e95420";
  return new Response(JSON.stringify({ schemaVersion: 1, label: "reviews", message, color, namedLogo: "github" }), {
    headers: { "content-type": "application/json" },
  });
}
