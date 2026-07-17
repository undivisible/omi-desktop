// Speech profile upload route: POST /v3/upload-audio
import { Hono } from "hono";
import type { Bindings, AuthContext, UploadAudioResponse } from "../lib/types";
import { nowSecs } from "../lib/d1";
import { speechProfileKey, putAudio } from "../lib/r2";

const app = new Hono<{ Bindings: Bindings; Variables: { auth: AuthContext } }>();

app.post("/", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;
  const bucket = c.env.BUCKET;

  const formData = await c.req.formData();
  const rawEntry = formData.get("file");
  if (rawEntry === null || typeof rawEntry === "string") {
    return c.json({ error: "A file upload named 'file' is required" }, 400);
  }
  const file = rawEntry as File;
  if (file.size === 0) {
    return c.json({ error: "Uploaded file is empty" }, 400);
  }

  const filename = file.name || "speech_profile.wav";
  const key = speechProfileKey(auth.uid, filename);
  const arrayBuffer = await file.arrayBuffer();
  await putAudio(bucket, key, arrayBuffer, file.type || "audio/wav");

  const ts = nowSecs();
  await db
    .prepare(
      `INSERT INTO speech_profiles (uid, file_key, created_at)
       VALUES (?1, ?2, ?3)
       ON CONFLICT(uid) DO UPDATE SET file_key = excluded.file_key, created_at = excluded.created_at`,
    )
    .bind(auth.uid, key, ts)
    .run();

  const response: UploadAudioResponse = {
    status: "ok",
    url: key,
  };
  return c.json(response);
});

export default app;
