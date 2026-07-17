// Cloud sync routes: audio file upload + job status.
import { Hono } from "hono";
import type { Bindings, AuthContext, SyncUploadResponse, SyncJobStatus } from "../lib/types";
import { nowSecs } from "../lib/d1";
import { audioKey, putAudio } from "../lib/r2";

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

// POST /v2/sync-local-files — accept multipart audio upload, store in R2.
app.post("/", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;
  const bucket = c.env.BUCKET;

  const conversationId = c.req.query("conversation_id")?.trim() || crypto.randomUUID();

  const formData = await c.req.formData();
  const rawEntry = formData.get("files") ?? formData.get("file");
  if (rawEntry === null || typeof rawEntry === "string") {
    return c.json({ error: "A file upload named 'files' or 'file' is required" }, 400);
  }
  const file = rawEntry as File;
  if (file.size === 0) {
    return c.json({ error: "Uploaded file is empty" }, 400);
  }

  const filename = file.name || "audio.bin";
  const key = audioKey(auth.uid, conversationId, filename);
  const arrayBuffer = await file.arrayBuffer();
  await putAudio(bucket, key, arrayBuffer, file.type || "application/octet-stream");

  const jobId = generateJobId();
  const ts = nowSecs();
  await db
    .prepare(
      `INSERT INTO sync_jobs (id, uid, conversation_id, status, file_key, created_at, updated_at)
       VALUES (?1, ?2, ?3, 'queued', ?4, ?5, ?5)`,
    )
    .bind(jobId, auth.uid, conversationId, key, ts)
    .run();

  const response: SyncUploadResponse = { job_id: jobId, status: "queued" };
  return c.json(response, 202);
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
      `SELECT id, status, error, total_segments, processed_segments, successful_segments, failed_segments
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
    total_segments: Number(row.total_segments ?? 0),
    processed_segments: Number(row.processed_segments ?? 0),
    successful_segments: Number(row.successful_segments ?? 0),
    failed_segments: Number(row.failed_segments ?? 0),
    error: row.error ? String(row.error) : null,
  };

  return c.json(status);
});

export default app;
