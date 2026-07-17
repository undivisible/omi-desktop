// User routes: subscription and trial metadata.
import { Hono } from "hono";
import type { Bindings, AuthContext, UserSubscriptionResponse, TrialMetadataResponse } from "../lib/types";
import { nowSecs } from "../lib/d1";

const app = new Hono<{ Bindings: Bindings; Variables: { auth: AuthContext } }>();

const TRANSCRIPTION_SECONDS_LIMIT = 300 * 60; // 300 minutes
const WORDS_TRANSCRIBED_LIMIT = 100_000;
const INSIGHTS_GAINED_LIMIT = 1000;

// GET /v1/users/me/subscription — return subscription metadata.
app.get("/subscription", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;

  const row = await db
    .prepare("SELECT plan, status, renews_at, canceled_at FROM user_subscriptions WHERE uid = ?1")
    .bind(auth.uid)
    .first();

  const plan = row?.plan ? String(row.plan) : "free";
  const status = row && row.status === "inactive" ? "inactive" : "active";
  const renewsAt = row?.renews_at ? Number(row.renews_at) : null;
  const canceledAt = row?.canceled_at ? Number(row.canceled_at) : null;
  const cancelAtPeriodEnd = canceledAt !== null;
  const managedMimo = plan === "pro" && status === "active" && (renewsAt === null || renewsAt >= nowSecs());

  const response: UserSubscriptionResponse = {
    subscription: {
      plan,
      status,
      current_period_end: renewsAt,
      cancel_at_period_end: cancelAtPeriodEnd,
    },
    transcription_seconds_used: 0,
    transcription_seconds_limit: TRANSCRIPTION_SECONDS_LIMIT,
    words_transcribed_used: 0,
    words_transcribed_limit: WORDS_TRANSCRIBED_LIMIT,
    insights_gained_used: 0,
    insights_gained_limit: INSIGHTS_GAINED_LIMIT,
    show_subscription_ui: plan === "free",
    managed_mimo: managedMimo,
  };

  return c.json(response);
});

// GET /v1/users/me/trial — return trial metadata.
app.get("/trial", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;

  const row = await db
    .prepare("SELECT started_at, end_at FROM user_trials WHERE uid = ?1")
    .bind(auth.uid)
    .first();

  const now = nowSecs();

  if (!row) {
    // No trial record: return an expired trial with zero remaining.
    const response: TrialMetadataResponse = {
      trial_remaining_seconds: 0,
      trial_expired: true,
      plan_after_trial: "free",
    };
    return c.json(response);
  }

  const endAt = Number(row.end_at);
  const remaining = Math.max(0, endAt - now);
  const expired = remaining <= 0;

  const response: TrialMetadataResponse = {
    trial_remaining_seconds: remaining,
    trial_expired: expired,
    plan_after_trial: "free",
  };

  return c.json(response);
});

export default app;
