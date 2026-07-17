// Desktop updates route: GET /v2/desktop/download/latest — no auth required.
import { Hono } from "hono";
import type { Bindings, DesktopReleaseResponse } from "../lib/types";

const app = new Hono<{ Bindings: Bindings }>();

app.get("/latest", async (c) => {
  const db = c.env.DB;
  const channel = c.req.query("channel")?.trim() || "stable";

  const row = await db
    .prepare(
      `SELECT version, channel, download_url, release_notes, created_at
       FROM desktop_releases WHERE channel = ?1
       ORDER BY created_at DESC LIMIT 1`,
    )
    .bind(channel)
    .first();

  if (!row) {
    return c.json({ error: "No release found for the requested channel" }, 404);
  }

  const downloadUrl = String(row.download_url);
  const response: DesktopReleaseResponse = {
    version: String(row.version),
    download_url: downloadUrl,
    manual_download_url: downloadUrl,
    release_notes: String(row.release_notes ?? ""),
    channel: String(row.channel),
    created_at: Number(row.created_at ?? 0),
  };

  // If a browser is requesting this (Accept: text/html), redirect to the download URL
  // so the "Download latest" button opens the actual release page.
  const accept = c.req.header("Accept") ?? "";
  if (accept.includes("text/html") && !accept.includes("application/json")) {
    return c.redirect(downloadUrl, 302);
  }

  return c.json(response);
});

export default app;
