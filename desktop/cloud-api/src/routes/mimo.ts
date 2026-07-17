import { Hono } from "hono";
import type { Bindings, AuthContext } from "../lib/types";
import { nowSecs } from "../lib/d1";
import { checkMimoRateLimit } from "../lib/kv";

const app = new Hono<{ Bindings: Bindings; Variables: { auth: AuthContext } }>();

const MAX_AUDIO_BYTES = 10 * 1024 * 1024;
const MAX_AUDIO_JSON_BYTES = Math.ceil((MAX_AUDIO_BYTES * 4) / 3) + 4096;
const MIMO_URL = "https://api.xiaomimimo.com/v1/chat/completions";

app.post("/transcribe", async (c) => {
  const entitlement = await managedMimoAvailable(c.env.DB, c.get("auth").uid);
  if (!entitlement) return c.json({ error: "Pro subscription required" }, 403);
  if (!c.env.MIMO_API_KEY) return c.json({ error: "Managed transcription is unavailable" }, 503);

  const body = await readJson(c.req.raw, MAX_AUDIO_JSON_BYTES);
  if (!body || typeof body.audio_base64 !== "string") return c.json({ error: "Invalid transcription request" }, 400);
  const mimeType = body.mime_type === "audio/wav" || body.mime_type === "audio/mpeg" ? body.mime_type : null;
  const language = body.language === undefined ? "auto" : body.language;
  if (!mimeType || (language !== "auto" && language !== "en" && language !== "zh")) {
    return c.json({ error: "Invalid transcription request" }, 400);
  }
  const audio = decodeBase64(body.audio_base64);
  if (!audio || audio.byteLength === 0 || audio.byteLength > MAX_AUDIO_BYTES) {
    return c.json({ error: "Audio must be a WAV or MP3 file no larger than 10 MiB" }, 400);
  }

  const rateLimit = await checkMimoRateLimit(c.env.KV);
  if (!rateLimit.allowed) return c.json({ error: "Managed MiMo rate limit exceeded" }, 429);

  try {
    const response = await fetch(MIMO_URL, {
      method: "POST",
      headers: { "Content-Type": "application/json", "api-key": c.env.MIMO_API_KEY },
      body: JSON.stringify({
        model: "mimo-v2.5-asr",
        messages: [{ role: "user", content: [{ type: "input_audio", input_audio: { data: `data:${mimeType};base64,${body.audio_base64}` } }] }],
        asr_options: { language },
      }),
    });
    const data = await response.json().catch(() => null);
    const transcript = response.ok ? completionContent(data) : null;
    if (!transcript) return c.json({ error: "Managed transcription failed" }, response.status === 429 ? 429 : 502);
    return c.json({ transcript, model: "mimo-v2.5-asr", seconds: completionSeconds(data) });
  } catch {
    return c.json({ error: "Managed transcription failed" }, 502);
  }
});

async function managedMimoAvailable(db: D1Database, uid: string): Promise<boolean> {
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
    return typeof value === "object" && value !== null && !Array.isArray(value) ? value as Record<string, unknown> : null;
  } catch {
    return null;
  }
}

function decodeBase64(value: string): Uint8Array | null {
  if (!/^[A-Za-z0-9+/]*={0,2}$/.test(value) || value.length % 4 !== 0) return null;
  try {
    return Uint8Array.from(atob(value), (character) => character.charCodeAt(0));
  } catch {
    return null;
  }
}

function completionContent(value: unknown): string | null {
  if (typeof value !== "object" || value === null || !("choices" in value) || !Array.isArray(value.choices)) return null;
  const content = value.choices[0]?.message?.content;
  return typeof content === "string" && content.length > 0 ? content : null;
}

function completionSeconds(value: unknown): number | null {
  if (typeof value !== "object" || value === null || !("usage" in value) || typeof value.usage !== "object" || value.usage === null) return null;
  const seconds = (value.usage as { seconds?: unknown }).seconds;
  return typeof seconds === "number" && Number.isFinite(seconds) ? seconds : null;
}

export default app;
