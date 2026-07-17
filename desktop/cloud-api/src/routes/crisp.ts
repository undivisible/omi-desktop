// Crisp support chat route: GET /v1/crisp/unread — stub implementation.
import { Hono } from "hono";
import type { Bindings, AuthContext, CrispUnreadResponse } from "../lib/types";

const app = new Hono<{ Bindings: Bindings; Variables: { auth: AuthContext } }>();

app.get("/unread", async (c) => {
  // Stub: return zero unread messages.
  // The `since` query param is accepted but ignored in this stub.
  void c.req.query("since");
  const response: CrispUnreadResponse = {
    unread_count: 0,
    messages: [],
  };
  return c.json(response);
});

export default app;
