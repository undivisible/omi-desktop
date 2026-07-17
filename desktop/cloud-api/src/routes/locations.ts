import { Hono } from "hono";
import type { Bindings, AuthContext, LocationMemory, LocationMemoryListResponse, StoreLocationMemoryResponse } from "../lib/types";
import { nowSecs } from "../lib/d1";

const app = new Hono<{ Bindings: Bindings; Variables: { auth: AuthContext } }>();

// POST / — store a location-aware memory.
app.post("/", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;

  const body = await readJson(c.req.raw, 8192);
  if (!body || typeof body.lat !== "number" || typeof body.lng !== "number" || typeof body.timestamp !== "number") {
    return c.json({ error: "lat, lng, and timestamp are required" }, 400);
  }
  const lat = body.lat;
  const lng = body.lng;
  if (!Number.isFinite(lat) || lat < -90 || lat > 90 || !Number.isFinite(lng) || lng < -180 || lng > 180) {
    return c.json({ error: "lat and lng must be valid coordinates" }, 400);
  }
  const timestamp = Math.floor(Number(body.timestamp));
  if (!Number.isFinite(timestamp)) {
    return c.json({ error: "timestamp must be a finite number" }, 400);
  }

  const memoryId = typeof body.memory_id === "string" ? body.memory_id : null;
  const accuracy = typeof body.accuracy === "number" ? body.accuracy : null;
  const placeLabel = typeof body.place_label === "string" ? body.place_label : "";
  const placeCategory = typeof body.place_category === "string" ? body.place_category : null;

  const id = crypto.randomUUID();
  const createdAt = nowSecs();

  await db
    .prepare(
      `INSERT INTO location_memories (id, uid, memory_id, lat, lng, accuracy, place_label, place_category, timestamp, created_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)`,
    )
    .bind(id, auth.uid, memoryId, lat, lng, accuracy, placeLabel, placeCategory, timestamp, createdAt)
    .run();

  const response: StoreLocationMemoryResponse = { id, status: "ok" };
  return c.json(response);
});

// GET / — list location memories for map/timeline.
app.get("/", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;

  const limit = Math.min(500, Math.max(1, Number(c.req.query("limit") ?? 100) || 100));
  const offset = Math.max(0, Number(c.req.query("offset") ?? 0) || 0);
  const since = Math.max(0, Number(c.req.query("since") ?? 0) || 0);
  const untilRaw = c.req.query("until");
  const until = untilRaw !== undefined ? Number(untilRaw) : null;

  let rows: LocationMemory[];
  if (until !== null && Number.isFinite(until)) {
    const result = await db
      .prepare(
        `SELECT id, memory_id, lat, lng, accuracy, place_label, place_category, timestamp
         FROM location_memories
         WHERE uid = ?1 AND timestamp >= ?2 AND timestamp <= ?3
         ORDER BY timestamp DESC
         LIMIT ?4 OFFSET ?5`,
      )
      .bind(auth.uid, since, until, limit, offset)
      .all();
    rows = (result.results ?? []).map(rowToLocationMemory);
  } else {
    const result = await db
      .prepare(
        `SELECT id, memory_id, lat, lng, accuracy, place_label, place_category, timestamp
         FROM location_memories
         WHERE uid = ?1 AND timestamp >= ?2
         ORDER BY timestamp DESC
         LIMIT ?3 OFFSET ?4`,
      )
      .bind(auth.uid, since, limit, offset)
      .all();
    rows = (result.results ?? []).map(rowToLocationMemory);
  }

  const countResult = await db
    .prepare("SELECT COUNT(*) as count FROM location_memories WHERE uid = ?1 AND timestamp >= ?2")
    .bind(auth.uid, since)
    .first();
  const total = Number(countResult?.count ?? rows.length);

  const response: LocationMemoryListResponse = { memories: rows, total };
  return c.json(response);
});

// DELETE /:id — delete a location memory.
app.delete("/:id", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;
  const id = c.req.param("id");

  const result = await db
    .prepare("DELETE FROM location_memories WHERE id = ?1 AND uid = ?2")
    .bind(id, auth.uid)
    .run();
  if (!result.success) {
    return c.json({ error: "Failed to delete location memory" }, 500);
  }
  return c.json({ status: "ok" });
});

function rowToLocationMemory(row: Record<string, unknown>): LocationMemory {
  return {
    id: String(row.id),
    memory_id: row.memory_id === null || row.memory_id === undefined ? null : String(row.memory_id),
    lat: Number(row.lat),
    lng: Number(row.lng),
    accuracy: row.accuracy === null || row.accuracy === undefined ? null : Number(row.accuracy),
    place_label: row.place_label === null || row.place_label === undefined ? null : String(row.place_label),
    place_category: row.place_category === null || row.place_category === undefined ? null : String(row.place_category),
    timestamp: Number(row.timestamp),
  };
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
