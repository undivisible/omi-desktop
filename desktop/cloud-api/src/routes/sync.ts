// Cloud sync routes: transcript sync + job status.
// The desktop app transcribes audio locally (Deepgram/MiMo ASR/Whisper) and
// sends the transcript text + segments to the cloud. No audio storage needed.
import { Hono } from "hono";
import type { Bindings, AuthContext, SyncUploadResponse, SyncJobStatus, ConversationDetail, ConversationListItem, ConversationListResponse } from "../lib/types";
import { nowSecs } from "../lib/d1";

const app = new Hono<{ Bindings: Bindings; Variables: { auth: AuthContext } }>();

function generateJobId(): string {
  const bytes = new Uint8Array(16);
  crypto.getRandomValues(bytes);
  const hex = Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
  return `${hex.slice(0, 8)}-${hex.slice(8, 12)}-${hex.slice(12, 16)}-${hex.slice(16, 20)}-${hex.slice(20)}`;
}

function validJobId(jobId: string): boolean {
  return (
    jobId.length > 0 &&
    jobId.length <= 128 &&
    /^[a-zA-Z0-9-]+$/.test(jobId)
  );
}

type TranscriptSyncBody = {
  conversation_id?: string;
  title?: string;
  transcript?: string;
  segments?: Array<{ text: string; speaker?: string; is_user?: boolean; start?: number; end?: number }>;
  source?: string;
};

// POST /v2/sync-local-files — accept transcript JSON from the desktop app.
// The desktop transcribes audio locally and sends the text here.
// No audio files are stored — audio stays on the device.
app.post("/", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;

  const body = await c.req.json<TranscriptSyncBody>().catch(() => null);
  if (!body) {
    return c.json({ error: "Invalid JSON body" }, 400);
  }

  const conversationId = body.conversation_id?.trim() || crypto.randomUUID();
  const title = body.title?.trim() || `Conversation ${new Date().toISOString().slice(0, 16)}`;
  const transcript = body.transcript?.trim() || "";
  const segments = Array.isArray(body.segments) ? body.segments : [];
  const source = body.source?.trim() || "local";
  const segmentCount = segments.length;

  if (!transcript && segmentCount === 0) {
    return c.json({ error: "Transcript or segments are required" }, 400);
  }

  const jobId = generateJobId();
  const ts = nowSecs();
  const segmentsJson = JSON.stringify(segments);

  await db
    .prepare(
      `INSERT INTO sync_jobs (id, uid, conversation_id, title, status, transcript, segments, segment_count, source, created_at, updated_at)
       VALUES (?1, ?2, ?3, ?4, 'completed', ?5, ?6, ?7, ?8, ?9, ?9)`,
    )
    .bind(jobId, auth.uid, conversationId, title, transcript, segmentsJson, segmentCount, source, ts)
    .run();

  const response: SyncUploadResponse = { job_id: jobId, status: "completed" };
  return c.json(response, 201);
});

// GET /v2/sync-local-files/conversations — list all conversations for the user,
// grouped by conversation_id. Gives the app a conversations list from cloud data.
// Registered before /:job_id so the static path is not shadowed by the param route.
app.get("/conversations", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;
  const limit = Math.min(Number(c.req.query("limit") ?? "50"), 200);
  const offset = Math.max(Number(c.req.query("offset") ?? "0"), 0);

  const rows = await db
    .prepare(
      `SELECT conversation_id, title, MAX(created_at) as created_at, SUM(segment_count) as segment_count, status
       FROM sync_jobs WHERE uid = ?1
       GROUP BY conversation_id
       ORDER BY created_at DESC LIMIT ?2 OFFSET ?3`,
    )
    .bind(auth.uid, limit, offset)
    .all();

  const conversations: ConversationListItem[] = (rows.results ?? []).map((r) => ({
    conversation_id: String(r.conversation_id ?? ""),
    title: String(r.title ?? ""),
    created_at: Number(r.created_at ?? 0),
    segment_count: Number(r.segment_count ?? 0),
    status: String(r.status ?? "completed"),
  }));

  const response: ConversationListResponse = { conversations };
  return c.json(response);
});

// GET /v2/sync-local-files/:job_id — return sync job status.
app.get("/:job_id", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;
  const jobId = c.req.param("job_id");

  if (!validJobId(jobId)) {
    return c.json({ error: "Invalid job id" }, 400);
  }

  const row = await db
    .prepare(
      `SELECT id, status, error, segment_count, conversation_id, title
       FROM sync_jobs WHERE id = ?1 AND uid = ?2`,
    )
    .bind(jobId, auth.uid)
    .first();

  if (!row) {
    return c.json({ error: "Sync job was not found or has expired" }, 404);
  }

  const status: SyncJobStatus = {
    job_id: String(row.id),
    status: String(row.status),
    total_segments: Number(row.segment_count ?? 0),
    processed_segments: Number(row.segment_count ?? 0),
    successful_segments: Number(row.segment_count ?? 0),
    failed_segments: 0,
    error: row.error ? String(row.error) : null,
  };

  return c.json(status);
});

// GET /v2/sync-local-files — list recent sync jobs for the user.
app.get("/", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;
  const limit = Math.min(Number(c.req.query("limit") ?? "50"), 100);
  const offset = Math.max(Number(c.req.query("offset") ?? "0"), 0);

  const rows = await db
    .prepare(
      `SELECT id, conversation_id, title, status, segment_count, source, created_at
       FROM sync_jobs WHERE uid = ?1
       ORDER BY created_at DESC LIMIT ?2 OFFSET ?3`,
    )
    .bind(auth.uid, limit, offset)
    .all();

  return c.json({ jobs: rows.results ?? [] });
});

// GET /v2/sync-local-files/:job_id/conversation — return full conversation data
// (transcript + parsed segments) for a synced job. The desktop app calls this
// to fetch a conversation's full transcript + segments for display.
app.get("/:job_id/conversation", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;
  const jobId = c.req.param("job_id");

  if (!validJobId(jobId)) {
    return c.json({ error: "Invalid job id" }, 400);
  }

  const row = await db
    .prepare(
      `SELECT id, conversation_id, title, transcript, segments, segment_count, source, created_at
       FROM sync_jobs WHERE id = ?1 AND uid = ?2`,
    )
    .bind(jobId, auth.uid)
    .first();

  if (!row) {
    return c.json({ error: "Conversation was not found" }, 404);
  }

  let segments: unknown[] = [];
  try {
    const parsed: unknown = JSON.parse(String(row.segments ?? "[]"));
    if (Array.isArray(parsed)) segments = parsed;
  } catch {
    segments = [];
  }

  const detail: ConversationDetail = {
    id: String(row.id),
    conversation_id: String(row.conversation_id ?? ""),
    title: String(row.title ?? ""),
    transcript: String(row.transcript ?? ""),
    segments,
    segment_count: Number(row.segment_count ?? 0),
    source: String(row.source ?? "local"),
    created_at: Number(row.created_at ?? 0),
  };

  return c.json(detail);
});

export default app;
