import { Hono } from "hono";
import type { Bindings, AuthContext, ReverseGeocodeResponse } from "../lib/types";
import { nowSecs } from "../lib/d1";
import { checkGeocodeRateLimit } from "../lib/kv";
import { encodeGeohash } from "../lib/geohash";

const app = new Hono<{ Bindings: Bindings; Variables: { auth: AuthContext } }>();

const GEOHASH_PRECISION = 7;
const CACHE_TTL_SECS = 30 * 24 * 60 * 60; // 30 days
const OSM_ATTRIBUTION = "© OpenStreetMap contributors";

// POST /reverse — authenticated reverse geocoding via MapTiler with a shared D1 cache.
app.post("/reverse", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;

  if (!await proActive(db, auth.uid)) {
    return c.json({ error: "Pro subscription required" }, 403);
  }

  if (!c.env.MAPTILER_API_KEY) {
    return c.json({ error: "Reverse geocoding is unavailable" }, 503);
  }

  const body = await readJson(c.req.raw, 4096);
  if (!body || typeof body.lat !== "number" || typeof body.lng !== "number") {
    return c.json({ error: "lat and lng are required" }, 400);
  }
  const lat = body.lat;
  const lng = body.lng;
  if (!Number.isFinite(lat) || lat < -90 || lat > 90 || !Number.isFinite(lng) || lng < -180 || lng > 180) {
    return c.json({ error: "lat and lng must be valid coordinates" }, 400);
  }

  const rateLimit = await checkGeocodeRateLimit(c.env.KV, auth.uid);
  if (!rateLimit.allowed) {
    return c.json({ error: "Geocode rate limit exceeded" }, 429);
  }

  const geohash = encodeGeohash(lat, lng, GEOHASH_PRECISION);

  // Check the shared geocode cache (within 30 days).
  const cached = await db
    .prepare("SELECT place_label, place_category, cached_at FROM geocode_cache WHERE geohash = ?1")
    .bind(geohash)
    .first();
  const now = nowSecs();
  if (cached && Number(cached.cached_at) >= now - CACHE_TTL_SECS) {
    const response: ReverseGeocodeResponse = {
      place_label: String(cached.place_label),
      place_category: cached.place_category ? String(cached.place_category) : null,
      geohash,
      source: "cache",
      attribution: OSM_ATTRIBUTION,
    };
    return c.json(response);
  }

  // Cache miss — call MapTiler reverse geocoding.
  const url = `https://api.maptiler.com/geocoding/reverse?lat=${lat}&lon=${lng}&key=${c.env.MAPTILER_API_KEY}`;
  let placeLabel = "";
  let placeCategory: string | null = null;
  try {
    const resp = await fetch(url, { headers: { Accept: "application/json" } });
    if (!resp.ok) {
      return c.json({ error: "Reverse geocoding failed" }, 502);
    }
    const data = await resp.json().catch(() => null) as
      | { features?: Array<{ place_name?: string; place_type?: string[] }> }
      | null;
    const first = data?.features?.[0];
    if (!first || typeof first.place_name !== "string") {
      return c.json({ error: "Reverse geocoding returned no results" }, 502);
    }
    placeLabel = first.place_name;
    placeCategory = Array.isArray(first.place_type) && first.place_type.length > 0
      ? first.place_type[0]
      : null;
  } catch {
    return c.json({ error: "Reverse geocoding failed" }, 502);
  }

  // Store in the shared cache (upsert on geohash).
  await db
    .prepare(
      `INSERT INTO geocode_cache (geohash, place_label, place_category, lat, lng, cached_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6)
       ON CONFLICT(geohash) DO UPDATE SET
         place_label = excluded.place_label,
         place_category = excluded.place_category,
         lat = excluded.lat,
         lng = excluded.lng,
         cached_at = excluded.cached_at`,
    )
    .bind(geohash, placeLabel, placeCategory, lat, lng, now)
    .run();

  const response: ReverseGeocodeResponse = {
    place_label: placeLabel,
    place_category: placeCategory,
    geohash,
    source: "maptiler",
    attribution: OSM_ATTRIBUTION,
  };
  return c.json(response);
});

async function proActive(db: D1Database, uid: string): Promise<boolean> {
  const row = await db
    .prepare("SELECT plan, status, renews_at FROM user_subscriptions WHERE uid = ?1")
    .bind(uid)
    .first();
  const renewal = Number(row?.renews_at);
  const renewsAt = Number.isSafeInteger(renewal) && renewal > 0 ? renewal : null;
  return row?.plan === "pro" && row?.status === "active" && (renewsAt === null || renewsAt >= nowSecs());
}

async function readJson(request: Request, maxBytes: number): Promise<Record<string, unknown> | null> {
  const contentLength = Number(request.headers.get("Content-Length"));
  if (Number.isFinite(contentLength) && contentLength > maxBytes) return null;
  const text = await request.text();
  if (new TextEncoder().encode(text).byteLength > maxBytes) return null;
  try {
    const value = JSON.parse(text) as unknown;
    return typeof value === "object" && value !== null && !Array.isArray(value)
      ? (value as Record<string, unknown>)
      : null;
  } catch {
    return null;
  }
}

export default app;
