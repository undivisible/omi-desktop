// Omi Cloud API — Cloudflare Workers entry point.
// Replaces the upstream Omi Python backend for the desktop app.
import { Hono, type Context } from "hono";
import type { Bindings, AuthContext } from "./lib/types";
import { verifyFirebaseToken } from "./auth";
import { ensureUser } from "./lib/d1";
import { checkRateLimit } from "./lib/kv";

import knowledgeGraph from "./routes/knowledge-graph";
import users from "./routes/users";
import apps from "./routes/apps";
import sync from "./routes/sync";
import speechProfile from "./routes/speech-profile";
import payments from "./routes/payments";
import { stripeWebhook } from "./routes/payments";
import desktopUpdates from "./routes/desktop-updates";
import crisp from "./routes/crisp";
import memories from "./routes/memories";
import mimo from "./routes/mimo";
import geocode from "./routes/geocode";
import locations from "./routes/locations";

type AppEnv = { Bindings: Bindings; Variables: { auth: AuthContext } };

const app = new Hono<AppEnv>();

// --- Auth middleware ---
// Applies to all routes except the desktop download endpoint.
// Extracts the Bearer token, verifies it via Firebase, and sets `auth` in context.
const authMiddleware = async (c: Context<AppEnv>, next: () => Promise<void>): Promise<Response | void> => {
  const authHeader = c.req.header("Authorization") ?? "";
  const token = authHeader.startsWith("Bearer ")
    ? authHeader.slice(7).trim()
    : "";

  if (!token) {
    return c.json({ error: "Authentication required" }, 401);
  }

  const result = await verifyFirebaseToken(token, c.env);
  if (!result.ok) {
    return c.json({ error: result.error }, 401);
  }

  // Rate limit per user.
  const rateLimit = await checkRateLimit(c.env.KV, result.context.uid);
  if (!rateLimit.allowed) {
    return c.json({ error: "Rate limit exceeded" }, 429);
  }
  c.header("X-RateLimit-Remaining", String(rateLimit.remaining));

  // Ensure user row exists.
  await ensureUser(c.env.DB, result.context.uid, result.context.email, null);

  c.set("auth", result.context);
  await next();
};

// --- Route registration ---
// Desktop download endpoint does NOT require auth.
app.route("/v2/desktop/download", desktopUpdates);
app.post("/v1/payments/stripe/webhook", stripeWebhook);

// All other routes require auth.
const authed = new Hono<AppEnv>();
authed.use("*", authMiddleware);

authed.route("/v1/knowledge-graph", knowledgeGraph);
authed.route("/v1/users/me", users);
authed.route("/v2/apps", apps);
authed.route("/v1/apps", apps);
authed.route("/v2/sync-local-files", sync);
authed.route("/v3/upload-audio", speechProfile);
authed.route("/v1/payments", payments);
authed.route("/v1/crisp", crisp);
authed.route("/v1/memories", memories);
authed.route("/v1/memories/location", locations);
authed.route("/v1/memories/locations", locations);
authed.route("/v1/mimo", mimo);
authed.route("/v1/geocode", geocode);

app.route("/", authed);

// Health check.
app.get("/", (c) => c.json({ status: "ok", service: "omi-cloud-api" }));

export default app;
