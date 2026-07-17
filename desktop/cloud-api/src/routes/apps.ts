// Apps routes: marketplace listing + enable/disable.
import { Hono } from "hono";
import type { Bindings, AuthContext, AppRecord, AppsListResponse } from "../lib/types";
import { nowSecs } from "../lib/d1";

const app = new Hono<{ Bindings: Bindings; Variables: { auth: AuthContext } }>();

// GET /v2/apps — return app marketplace listing.
app.get("/", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;

  const offset = Math.max(0, Number(c.req.query("offset") ?? 0) || 0);
  const limit = Math.min(200, Math.max(1, Number(c.req.query("limit") ?? 100) || 100));

  const appsResult = await db
    .prepare(
      `SELECT id, name, description, image_url, category, author, rating, reviews_count,
              is_paid, price, installed_count, capabilities
       FROM apps WHERE approval_status = 'approved'
       ORDER BY installed_count DESC, name ASC
       LIMIT ?1 OFFSET ?2`,
    )
    .bind(limit, offset)
    .all();

  // Fetch the user's enabled app ids.
  const enabledResult = await db
    .prepare("SELECT app_id FROM user_apps WHERE uid = ?1 AND enabled = 1")
    .bind(auth.uid)
    .all();
  const enabledIds = new Set((enabledResult.results ?? []).map((r) => String(r.app_id)));

  const apps: AppRecord[] = (appsResult.results ?? []).map((row) => {
    const imageUrl = String(row.image_url ?? "");
    const isEnabled = enabledIds.has(String(row.id));
    return {
      id: String(row.id),
      name: String(row.name),
      description: String(row.description ?? ""),
      image_url: imageUrl,
      image: imageUrl,
      category: String(row.category ?? "Apps"),
      author: String(row.author ?? ""),
      rating: Number(row.rating ?? 0),
      reviews_count: Number(row.reviews_count ?? 0),
      is_paid: Boolean(row.is_paid),
      price: Number(row.price ?? 0),
      is_enabled: isEnabled,
      enabled: isEnabled,
      installed_count: Number(row.installed_count ?? 0),
      capabilities: safeParseArray(row.capabilities),
      deleted: false,
    };
  });

  const totalResult = await db
    .prepare("SELECT COUNT(*) as count FROM apps WHERE approval_status = 'approved'")
    .first();
  const total = Number(totalResult?.count ?? apps.length);

  const response: AppsListResponse = {
    groups: [
      {
        capability: { title: "Apps" },
        data: apps,
      },
    ],
    total,
    apps,
  };

  return c.json(response);
});

// POST /v1/apps/enable — enable an app for the user.
app.post("/enable", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;
  const appId = c.req.query("app_id")?.trim();
  if (!appId) return c.json({ error: "app_id is required" }, 400);

  const ts = nowSecs();
  await db
    .prepare(
      `INSERT INTO user_apps (uid, app_id, enabled, created_at)
       VALUES (?1, ?2, 1, ?3)
       ON CONFLICT(uid, app_id) DO UPDATE SET enabled = 1`,
    )
    .bind(auth.uid, appId, ts)
    .run();

  return c.json({ ok: true });
});

// POST /v1/apps/disable — disable an app for the user.
app.post("/disable", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;
  const appId = c.req.query("app_id")?.trim();
  if (!appId) return c.json({ error: "app_id is required" }, 400);

  const ts = nowSecs();
  await db
    .prepare(
      `INSERT INTO user_apps (uid, app_id, enabled, created_at)
       VALUES (?1, ?2, 0, ?3)
       ON CONFLICT(uid, app_id) DO UPDATE SET enabled = 0`,
    )
    .bind(auth.uid, appId, ts)
    .run();

  return c.json({ ok: true });
});

function safeParseArray(raw: unknown): string[] {
  if (typeof raw !== "string") return [];
  try {
    const parsed: unknown = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.filter((v): v is string => typeof v === "string") : [];
  } catch {
    return [];
  }
}

export default app;
