import { withMetrics } from "../../../../lib/metrics";

/**
 * Removed: this route ran the analyzer on whatever server path the caller sent,
 * with no authentication. /terminal now runs the engine in the browser.
 */
function handleGET() {
  return Response.json(
    { error: "This endpoint has been removed. Analysis runs in the browser on /terminal and /scan." },
    { status: 410 },
  );
}

export const GET = withMetrics("/api/analyze/stream", "GET", handleGET);
