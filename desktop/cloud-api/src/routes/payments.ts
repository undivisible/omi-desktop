// Payments route: POST /v1/payments/customer-portal
import { Hono, type Context } from "hono";
import type { Bindings, AuthContext, CustomerPortalResponse } from "../lib/types";
import { nowSecs } from "../lib/d1";

type AppEnv = { Bindings: Bindings; Variables: { auth: AuthContext } };

const app = new Hono<AppEnv>();

app.post("/checkout", async (c) => {
  const stripeKey = c.env.STRIPE_SECRET_KEY;
  const priceId = c.env.STRIPE_PRO_PRICE_ID;
  if (!stripeKey || !priceId) return c.json({ error: "Subscriptions are not configured" }, 503);

  const auth = c.get("auth");
  const origin = new URL(c.req.url).origin;
  const params = new URLSearchParams({
    mode: "subscription",
    "line_items[0][price]": priceId,
    "line_items[0][quantity]": "1",
    client_reference_id: auth.uid,
    "metadata[firebase_uid]": auth.uid,
    "subscription_data[metadata][firebase_uid]": auth.uid,
    success_url: `${origin}/?checkout=success&session_id={CHECKOUT_SESSION_ID}`,
    cancel_url: `${origin}/?checkout=cancelled`,
  });

  try {
    const response = await fetch("https://api.stripe.com/v1/checkout/sessions", {
      method: "POST",
      headers: {
        Authorization: `Bearer ${stripeKey}`,
        "Content-Type": "application/x-www-form-urlencoded",
      },
      body: params.toString(),
    });
    const data = (await response.json().catch(() => null)) as { url?: unknown } | null;
    if (!response.ok || !data || typeof data.url !== "string") {
      return c.json({ error: "Could not create checkout session" }, 502);
    }
    return c.json({ url: data.url });
  } catch {
    return c.json({ error: "Could not create checkout session" }, 502);
  }
});

app.post("/customer-portal", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;
  const stripeKey = c.env.STRIPE_SECRET_KEY;

  const row = await db
    .prepare("SELECT customer_id FROM user_payments WHERE uid = ?1")
    .bind(auth.uid)
    .first();

  const customerId = row?.customer_id ? String(row.customer_id) : null;

  // If Stripe is configured and the user has a customer id, create a real portal session.
  if (!stripeKey) return c.json({ error: "Billing portal is not configured" }, 503);
  if (!customerId) return c.json({ error: "No billing customer found" }, 404);

  try {
    const url = await createStripePortalSession(stripeKey, customerId);
    const response: CustomerPortalResponse = { url };
    return c.json(response);
  } catch {
    return c.json({ error: "Could not create billing portal session" }, 502);
  }
});

export async function stripeWebhook(c: Context<AppEnv>): Promise<Response> {
  const secret = c.env.STRIPE_WEBHOOK_SECRET;
  const signature = c.req.header("Stripe-Signature");
  if (!secret || !signature) return c.json({ error: "Webhook verification failed" }, 400);

  const payload = await c.req.text();
  if (!(await verifyStripeSignature(payload, signature, secret))) {
    return c.json({ error: "Webhook verification failed" }, 400);
  }

  let event: StripeEvent;
  try {
    event = JSON.parse(payload) as StripeEvent;
  } catch {
    return c.json({ error: "Invalid webhook payload" }, 400);
  }

  const object = event.data?.object;
  const uid = stringValue(object?.metadata?.firebase_uid) ?? stringValue(object?.client_reference_id);
  if (!uid) return c.json({ received: true });

  if (event.type === "checkout.session.completed") {
    if (object?.mode !== "subscription") return c.json({ received: true });
    const active = object.payment_status === "paid" || object.payment_status === "no_payment_required";
    await upsertSubscription(c.env.DB, uid, active ? "active" : "inactive", null, null);
    const customerId = stringValue(object.customer);
    if (customerId) await upsertPaymentCustomer(c.env.DB, uid, customerId);
  } else if (
    event.type === "customer.subscription.created" ||
    event.type === "customer.subscription.updated" ||
    event.type === "customer.subscription.deleted"
  ) {
    const active = object?.status === "active";
    const renewsAt = numberValue(object?.current_period_end);
    const canceledAt = object?.cancel_at_period_end ? renewsAt : null;
    await upsertSubscription(c.env.DB, uid, active ? "active" : "inactive", renewsAt, canceledAt);
  }

  return c.json({ received: true });
}

async function createStripePortalSession(stripeKey: string, customerId: string): Promise<string> {
  const params = new URLSearchParams();
  params.set("customer", customerId);
  const response = await fetch("https://api.stripe.com/v1/billing_portal/sessions", {
    method: "POST",
    headers: {
      Authorization: `Bearer ${stripeKey}`,
      "Content-Type": "application/x-www-form-urlencoded",
    },
    body: params.toString(),
  });
  if (!response.ok) throw new Error("Stripe API error");
  const data = (await response.json()) as { url?: string };
  if (!data.url) throw new Error("Stripe response missing url");
  return data.url;
}

type StripeObject = {
  customer?: unknown;
  client_reference_id?: unknown;
  mode?: unknown;
  payment_status?: unknown;
  status?: unknown;
  current_period_end?: unknown;
  cancel_at_period_end?: unknown;
  metadata?: { firebase_uid?: unknown };
};

type StripeEvent = { type?: string; data?: { object?: StripeObject } };

function stringValue(value: unknown): string | null {
  return typeof value === "string" && value.length > 0 ? value : null;
}

function numberValue(value: unknown): number | null {
  return typeof value === "number" && Number.isSafeInteger(value) && value > 0 ? value : null;
}

async function upsertSubscription(
  db: D1Database,
  uid: string,
  status: "active" | "inactive",
  renewsAt: number | null,
  canceledAt: number | null,
): Promise<void> {
  const ts = nowSecs();
  await db
    .prepare(
      `INSERT INTO user_subscriptions (uid, plan, status, renews_at, canceled_at, created_at, updated_at)
       VALUES (?1, 'pro', ?2, ?3, ?4, ?5, ?5)
       ON CONFLICT(uid) DO UPDATE SET
         plan = excluded.plan,
         status = excluded.status,
         renews_at = excluded.renews_at,
         canceled_at = excluded.canceled_at,
         updated_at = excluded.updated_at`,
    )
    .bind(uid, status, renewsAt, canceledAt, ts)
    .run();
}

async function upsertPaymentCustomer(db: D1Database, uid: string, customerId: string): Promise<void> {
  const ts = nowSecs();
  await db
    .prepare(
      `INSERT INTO user_payments (uid, customer_id, created_at)
       VALUES (?1, ?2, ?3)
       ON CONFLICT(uid) DO UPDATE SET customer_id = excluded.customer_id`,
    )
    .bind(uid, customerId, ts)
    .run();
}

async function verifyStripeSignature(payload: string, header: string, secret: string): Promise<boolean> {
  const values = header.split(",").map((part) => part.trim().split("=", 2));
  const timestamp = values.find(([key]) => key === "t")?.[1];
  const signatures = values.filter(([key]) => key === "v1").map(([, value]) => value).filter(Boolean) as string[];
  const seconds = Number(timestamp);
  if (!timestamp || !Number.isSafeInteger(seconds) || Math.abs(nowSecs() - seconds) > 300 || signatures.length === 0) return false;

  const key = await crypto.subtle.importKey(
    "raw",
    new TextEncoder().encode(secret),
    { name: "HMAC", hash: "SHA-256" },
    false,
    ["sign"],
  );
  const digest = await crypto.subtle.sign("HMAC", key, new TextEncoder().encode(`${timestamp}.${payload}`));
  const expected = Array.from(new Uint8Array(digest), (byte) => byte.toString(16).padStart(2, "0")).join("");
  return signatures.some((signature) => timingSafeEqual(expected, signature));
}

function timingSafeEqual(left: string, right: string): boolean {
  if (left.length !== right.length) return false;
  let mismatch = 0;
  for (let i = 0; i < left.length; i++) mismatch |= left.charCodeAt(i) ^ right.charCodeAt(i);
  return mismatch === 0;
}

export default app;
