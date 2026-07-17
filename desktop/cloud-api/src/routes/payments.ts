// Payments route: POST /v1/payments/customer-portal
import { Hono } from "hono";
import type { Bindings, AuthContext, CustomerPortalResponse } from "../lib/types";

const app = new Hono<{ Bindings: Bindings; Variables: { auth: AuthContext } }>();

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
  if (stripeKey && customerId) {
    try {
      const url = await createStripePortalSession(stripeKey, customerId);
      const response: CustomerPortalResponse = { url };
      return c.json(response);
    } catch (err) {
      // Fall through to placeholder.
      const message = err instanceof Error ? err.message : String(err);
      return c.json({ error: `Could not create billing portal session: ${message}` }, 502);
    }
  }

  // Placeholder URL when Stripe is not configured.
  const placeholderUrl = "https://billing.stripe.com/p/login/placeholder";
  const response: CustomerPortalResponse = { url: placeholderUrl };
  return c.json(response);
});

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
  if (!response.ok) {
    const body = await response.text().catch(() => "");
    throw new Error(`Stripe API error (${response.status}): ${body.slice(0, 200)}`);
  }
  const data = (await response.json()) as { url?: string };
  if (!data.url) throw new Error("Stripe response missing url");
  return data.url;
}

export default app;
