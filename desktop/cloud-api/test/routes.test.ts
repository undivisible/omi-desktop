// Unit tests for route handlers — using mock bindings and injected auth.
import { describe, expect, it, beforeEach } from "bun:test";
import { Hono } from "hono";
import type { Bindings, AuthContext } from "../src/lib/types";
import { createMockBindings, MockD1Database } from "./mocks";

import knowledgeGraph from "../src/routes/knowledge-graph";
import users from "../src/routes/users";
import apps from "../src/routes/apps";
import sync from "../src/routes/sync";
import speechProfile from "../src/routes/speech-profile";
import payments from "../src/routes/payments";
import desktopUpdates from "../src/routes/desktop-updates";
import crisp from "../src/routes/crisp";
import memories from "../src/routes/memories";
import mimo from "../src/routes/mimo";
import geocode from "../src/routes/geocode";
import locations from "../src/routes/locations";

type TestEnv = { Bindings: Bindings; Variables: { auth: AuthContext } };

// Create a test app with mock auth injected (bypasses Firebase verification).
function createTestApp(): Hono<TestEnv> {
  const app = new Hono<TestEnv>();
  const testAuth: AuthContext = { uid: "test-uid", email: "test@example.com" };

  // Auth middleware that injects the test auth context.
  app.use("*", async (c, next) => {
    c.set("auth", testAuth);
    await next();
  });

  app.route("/v1/knowledge-graph", knowledgeGraph);
  app.route("/v1/users/me", users);
  app.route("/v2/apps", apps);
  app.route("/v1/apps", apps);
  app.route("/v2/sync-local-files", sync);
  app.route("/v3/upload-audio", speechProfile);
  app.route("/v1/payments", payments);
  app.route("/v1/crisp", crisp);
  app.route("/v1/memories", memories);
  app.route("/v1/memories/location", locations);
  app.route("/v1/memories/locations", locations);
  app.route("/v1/mimo", mimo);
  app.route("/v1/geocode", geocode);
  app.route("/v2/desktop/download", desktopUpdates);

  return app;
}

function createBindings(): Bindings {
  return createMockBindings() as unknown as Bindings;
}

function getDb(bindings: Bindings): MockD1Database {
  return bindings.DB as unknown as MockD1Database;
}

async function jsonBody(res: Response): Promise<Record<string, unknown>> {
  return (await res.json()) as Record<string, unknown>;
}

describe("Knowledge graph routes", () => {
  let app: Hono<TestEnv>;
  let bindings: Bindings;

  beforeEach(() => {
    bindings = createBindings();
    app = createTestApp();
  });

  it("GET /v1/knowledge-graph returns empty graph for new user", async () => {
    const res = await app.request("/v1/knowledge-graph", {}, bindings);
    expect(res.status).toBe(200);
    const body = await jsonBody(res);
    expect(body.nodes).toEqual([]);
    expect(body.edges).toEqual([]);
  });

  it("POST /v1/knowledge-graph/sync upserts nodes and edges", async () => {
    const res = await app.request(
      "/v1/knowledge-graph/sync",
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({
          nodes: [
            { id: "acme", label: "Acme Corp", node_type: "concept" },
            { id: "jane", label: "Jane Doe", node_type: "agent" },
          ],
          edges: [
            { source_id: "jane", target_id: "acme", label: "works_at" },
          ],
        }),
      },
      bindings,
    );
    expect(res.status).toBe(200);
    const body = await jsonBody(res);
    expect(body.nodes_synced).toBe(2);
    expect(body.edges_synced).toBe(1);

    // Verify the graph now returns the synced data.
    const getRes = await app.request("/v1/knowledge-graph", {}, bindings);
    const getBody = await jsonBody(getRes);
    const nodes = getBody.nodes as Array<{ id: string }>;
    const edges = getBody.edges as Array<{ source_id: string; target_id: string; label: string }>;
    expect(nodes.length).toBe(2);
    expect(edges.length).toBe(1);
    expect(edges[0].source_id).toBe("jane");
    expect(edges[0].target_id).toBe("acme");
    expect(edges[0].label).toBe("works_at");
  });

  it("POST /v1/knowledge-graph/sync handles empty body", async () => {
    const res = await app.request(
      "/v1/knowledge-graph/sync",
      {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({}),
      },
      bindings,
    );
    expect(res.status).toBe(200);
    const body = await jsonBody(res);
    expect(body.nodes_synced).toBe(0);
    expect(body.edges_synced).toBe(0);
  });
});

describe("User routes", () => {
  let app: Hono<TestEnv>;
  let bindings: Bindings;

  beforeEach(() => {
    bindings = createBindings();
    app = createTestApp();
  });

  it("GET /v1/users/me/subscription returns free plan by default", async () => {
    const res = await app.request("/v1/users/me/subscription", {}, bindings);
    expect(res.status).toBe(200);
    const body = await jsonBody(res);
    const sub = body.subscription as { plan: string; status: string };
    expect(sub.plan).toBe("free");
    expect(sub.status).toBe("active");
    expect(body.show_subscription_ui).toBe(true);
    expect(body.transcription_seconds_limit).toBeGreaterThan(0);
  });

  it("GET /v1/users/me/trial returns expired trial for new user", async () => {
    const res = await app.request("/v1/users/me/trial", {}, bindings);
    expect(res.status).toBe(200);
    const body = await jsonBody(res);
    expect(body.trial_expired).toBe(true);
    expect(body.trial_remaining_seconds).toBe(0);
    expect(body.plan_after_trial).toBe("free");
  });
});

describe("Apps routes", () => {
  let app: Hono<TestEnv>;
  let bindings: Bindings;

  beforeEach(() => {
    bindings = createBindings();
    // Seed default apps.
    const db = getDb(bindings);
    const ts = 0;
    db.execute(
      "INSERT INTO apps (id, name, description, image_url, category, author, rating, reviews_count, is_paid, price, installed_count, capabilities, approval_status, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
      ["omni", "Omni", "Core memory", "", "Memory", "Omi", 5.0, 0, 0, 0, 0, "[]", "approved", ts, ts],
    );
    app = createTestApp();
  });

  it("GET /v2/apps returns marketplace listing in groups format", async () => {
    const res = await app.request("/v2/apps?offset=0&limit=100", {}, bindings);
    expect(res.status).toBe(200);
    const body = await jsonBody(res);
    const groups = body.groups as Array<{ capability: { title: string }; data: Array<{ id: string; name: string; enabled: boolean }> }>;
    expect(groups).toBeDefined();
    expect(groups.length).toBe(1);
    expect(groups[0].capability.title).toBe("Apps");
    expect(groups[0].data.length).toBe(1);
    expect(groups[0].data[0].id).toBe("omni");
    expect(groups[0].data[0].name).toBe("Omni");
    expect(groups[0].data[0].enabled).toBe(false);
    expect(body.total).toBe(1);
  });

  it("POST /v1/apps/enable enables an app", async () => {
    const res = await app.request("/v1/apps/enable?app_id=omni", { method: "POST" }, bindings);
    expect(res.status).toBe(200);

    // Verify it's now enabled.
    const getRes = await app.request("/v2/apps", {}, bindings);
    const getBody = await jsonBody(getRes);
    const data = getBody.groups as Array<{ data: Array<{ id: string; enabled: boolean }> }>;
    const omni = data[0].data.find((a) => a.id === "omni");
    expect(omni?.enabled).toBe(true);
  });

  it("POST /v1/apps/disable disables an app", async () => {
    // Enable first.
    await app.request("/v1/apps/enable?app_id=omni", { method: "POST" }, bindings);
    // Then disable.
    const res = await app.request("/v1/apps/disable?app_id=omni", { method: "POST" }, bindings);
    expect(res.status).toBe(200);

    const getRes = await app.request("/v2/apps", {}, bindings);
    const getBody = await jsonBody(getRes);
    const data = getBody.groups as Array<{ data: Array<{ id: string; enabled: boolean }> }>;
    const omni = data[0].data.find((a) => a.id === "omni");
    expect(omni?.enabled).toBe(false);
  });

  it("POST /v1/apps/enable returns 400 without app_id", async () => {
    const res = await app.request("/v1/apps/enable", { method: "POST" }, bindings);
    expect(res.status).toBe(400);
  });
});

describe("Sync routes", () => {
  let app: Hono<TestEnv>;
  let bindings: Bindings;

  beforeEach(() => {
    bindings = createBindings();
    app = createTestApp();
  });

  it("POST /v2/sync-local-files accepts transcript JSON and returns job_id", async () => {
    const res = await app.request("/v2/sync-local-files?conversation_id=conv-1", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        conversation_id: "conv-1",
        title: "Test conversation",
        transcript: "Hello world",
        segments: [{ text: "Hello world", speaker: "A", start: 0, end: 1.5 }],
        source: "local",
      }),
    }, bindings);
    expect(res.status).toBe(201);
    const body = await jsonBody(res);
    expect(body.job_id).toBeDefined();
    expect(body.status).toBe("completed");
  });

  it("GET /v2/sync-local-files/:job_id returns job status", async () => {
    const uploadRes = await app.request("/v2/sync-local-files", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ transcript: "Hello world", segments: [{ text: "Hello world" }] }),
    }, bindings);
    const uploadBody = await jsonBody(uploadRes);
    const jobId = uploadBody.job_id as string;

    const res = await app.request(`/v2/sync-local-files/${jobId}`, {}, bindings);
    expect(res.status).toBe(200);
    const body = await jsonBody(res);
    expect(body.job_id).toBe(jobId);
    expect(body.status).toBe("completed");
    expect(body.total_segments).toBe(1);
  });

  it("GET /v2/sync-local-files/:job_id returns 404 for unknown job", async () => {
    const res = await app.request("/v2/sync-local-files/nonexistent-job", {}, bindings);
    expect(res.status).toBe(404);
  });

  it("POST /v2/sync-local-files returns 400 for empty body", async () => {
    const res = await app.request("/v2/sync-local-files", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({}),
    }, bindings);
    expect(res.status).toBe(400);
  });

  it("GET /v2/sync-local-files lists recent jobs", async () => {
    await app.request("/v2/sync-local-files", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ transcript: "First" }),
    }, bindings);
    await app.request("/v2/sync-local-files", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ transcript: "Second" }),
    }, bindings);

    const res = await app.request("/v2/sync-local-files", {}, bindings);
    expect(res.status).toBe(200);
    const body = await jsonBody(res) as { jobs: unknown[] };
    expect(body.jobs.length).toBe(2);
  });

  it("GET /v2/sync-local-files/:job_id/conversation returns full transcript and segments", async () => {
    const uploadRes = await app.request("/v2/sync-local-files", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        conversation_id: "conv-detail",
        title: "Detail conversation",
        transcript: "Hello world from detail",
        segments: [
          { text: "Hello world from detail", speaker: "A", start: 0, end: 2.5 },
          { text: "Second segment", speaker: "B", start: 2.5, end: 4.0 },
        ],
        source: "local",
      }),
    }, bindings);
    const uploadBody = await jsonBody(uploadRes);
    const jobId = uploadBody.job_id as string;

    const res = await app.request(`/v2/sync-local-files/${jobId}/conversation`, {}, bindings);
    expect(res.status).toBe(200);
    const body = await jsonBody(res) as {
      id: string;
      conversation_id: string;
      title: string;
      transcript: string;
      segments: Array<{ text: string; speaker: string; start: number; end: number }>;
      segment_count: number;
      source: string;
      created_at: number;
    };
    expect(body.id).toBe(jobId);
    expect(body.conversation_id).toBe("conv-detail");
    expect(body.title).toBe("Detail conversation");
    expect(body.transcript).toBe("Hello world from detail");
    expect(body.segments.length).toBe(2);
    expect(body.segments[0].text).toBe("Hello world from detail");
    expect(body.segments[0].speaker).toBe("A");
    expect(body.segments[1].text).toBe("Second segment");
    expect(body.segment_count).toBe(2);
    expect(body.source).toBe("local");
    expect(body.created_at).toBeGreaterThan(0);
  });

  it("GET /v2/sync-local-files/conversations lists conversations grouped by conversation_id", async () => {
    await app.request("/v2/sync-local-files", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        conversation_id: "conv-a",
        title: "Conversation A",
        transcript: "Alpha",
        segments: [{ text: "Alpha" }],
      }),
    }, bindings);
    await app.request("/v2/sync-local-files", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        conversation_id: "conv-b",
        title: "Conversation B",
        transcript: "Beta",
        segments: [{ text: "Beta" }, { text: "Gamma" }],
      }),
    }, bindings);

    const res = await app.request("/v2/sync-local-files/conversations", {}, bindings);
    expect(res.status).toBe(200);
    const body = await jsonBody(res) as {
      conversations: Array<{
        conversation_id: string;
        title: string;
        created_at: number;
        segment_count: number;
        status: string;
      }>;
    };
    expect(body.conversations.length).toBe(2);
    const ids = body.conversations.map((c) => c.conversation_id).sort();
    expect(ids).toEqual(["conv-a", "conv-b"]);
    const convB = body.conversations.find((c) => c.conversation_id === "conv-b");
    expect(convB?.segment_count).toBe(2);
    expect(convB?.status).toBe("completed");
  });

  it("GET /v2/sync-local-files/:job_id/conversation returns 404 for unknown job", async () => {
    const res = await app.request("/v2/sync-local-files/nonexistent-job/conversation", {}, bindings);
    expect(res.status).toBe(404);
  });
});

describe("Speech profile route", () => {
  let app: Hono<TestEnv>;
  let bindings: Bindings;

  beforeEach(() => {
    bindings = createBindings();
    app = createTestApp();
  });

  it("POST /v3/upload-audio accepts audio upload", async () => {
    const formData = new FormData();
    formData.append("file", new File([new Uint8Array([1, 2, 3])], "speech.wav", { type: "audio/wav" }));

    const res = await app.request("/v3/upload-audio", {
      method: "POST",
      body: formData,
    }, bindings);
    expect(res.status).toBe(200);
    const body = await jsonBody(res);
    expect(body.status).toBe("ok");
    expect(body.url).toContain("speech-profiles/");
  });

  it("POST /v3/upload-audio returns 400 without file", async () => {
    const res = await app.request("/v3/upload-audio", {
      method: "POST",
      body: new FormData(),
    }, bindings);
    expect(res.status).toBe(400);
  });
});

describe("Payments route", () => {
  let app: Hono<TestEnv>;
  let bindings: Bindings;

  beforeEach(() => {
    bindings = createBindings();
    app = createTestApp();
  });

  it("POST /v1/payments/customer-portal requires Stripe configuration", async () => {
    const res = await app.request("/v1/payments/customer-portal", { method: "POST" }, bindings);
    expect(res.status).toBe(503);
  });
});

describe("Managed MiMo route", () => {
  let app: Hono<TestEnv>;
  let bindings: Bindings;

  beforeEach(() => {
    bindings = createBindings();
    app = createTestApp();
  });

  it("POST /v1/mimo/transcribe requires an active Pro subscription", async () => {
    const res = await app.request("/v1/mimo/transcribe", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ audio_base64: "AQI=", mime_type: "audio/wav" }),
    }, bindings);
    expect(res.status).toBe(403);
  });

  it("POST /v1/mimo/transcribe rejects an expired Pro subscription", async () => {
    const db = getDb(bindings);
    db.execute(
      "INSERT INTO user_subscriptions (uid, plan, status, renews_at, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
      ["test-uid", "pro", "active", 1, 0, 0],
    );
    const res = await app.request("/v1/mimo/transcribe", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ audio_base64: "AQI=", mime_type: "audio/wav" }),
    }, bindings);
    expect(res.status).toBe(403);
  });

  it("POST /v1/mimo/transcribe proxies active Pro audio without exposing the provider key", async () => {
    const db = getDb(bindings);
    db.execute(
      "INSERT INTO user_subscriptions (uid, plan, status, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
      ["test-uid", "pro", "active", 0, 0],
    );
    bindings.MIMO_API_KEY = "test-mimo-key";
    const originalFetch = globalThis.fetch;
    let providerApiKey: string | null = null;
    globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
      const req = input instanceof Request ? input : new Request(input, init);
      providerApiKey = req.headers.get("api-key");
      return new Response(JSON.stringify({
        choices: [{ message: { content: "hello" } }],
        usage: { seconds: 1 },
      }), { headers: { "Content-Type": "application/json" } });
    }) as typeof fetch;
    try {
      const res = await app.request("/v1/mimo/transcribe", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ audio_base64: "AQI=", mime_type: "audio/wav", language: "en" }),
      }, bindings);
      expect(res.status).toBe(200);
      expect(await jsonBody(res)).toEqual({ transcript: "hello", model: "mimo-v2.5-asr", seconds: 1 });
      expect(providerApiKey as string | null).toBe("test-mimo-key");
    } finally {
      globalThis.fetch = originalFetch;
    }
  });

  it("POST /v1/mimo/translate requires an active Pro subscription", async () => {
    const res = await app.request("/v1/mimo/translate", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ text: "Hello", target_lang: "zh" }),
    }, bindings);
    expect(res.status).toBe(403);
  });

  it("POST /v1/mimo/translate requires text and target_lang", async () => {
    const db = getDb(bindings);
    db.execute(
      "INSERT INTO user_subscriptions (uid, plan, status, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
      ["test-uid", "pro", "active", 0, 0],
    );
    bindings.MIMO_API_KEY = "test-mimo-key";
    const res = await app.request("/v1/mimo/translate", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({}),
    }, bindings);
    expect(res.status).toBe(400);
  });

  it("POST /v1/mimo/translate proxies text through MiMo-V2.5 for Pro users", async () => {
    const db = getDb(bindings);
    db.execute(
      "INSERT INTO user_subscriptions (uid, plan, status, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
      ["test-uid", "pro", "active", 0, 0],
    );
    bindings.MIMO_API_KEY = "test-mimo-key";
    const originalFetch = globalThis.fetch;
    let capturedModel: string | null = null;
    let capturedApiKey: string | null = null;
    globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
      const req = input instanceof Request ? input : new Request(input, init);
      capturedApiKey = req.headers.get("api-key");
      const text = await req.text();
      const body = JSON.parse(text) as { model: string };
      capturedModel = body.model;
      return new Response(JSON.stringify({
        choices: [{ message: { content: "你好" } }],
      }), { headers: { "Content-Type": "application/json" } });
    }) as typeof fetch;
    try {
      const res = await app.request("/v1/mimo/translate", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ text: "Hello", target_lang: "zh", source_lang: "en" }),
      }, bindings);
      expect(res.status).toBe(200);
      expect(await jsonBody(res)).toEqual({ translation: "你好", model: "mimo-v2.5" });
      expect(capturedModel!).toBe("mimo-v2.5");
      expect(capturedApiKey!).toBe("test-mimo-key");
    } finally {
      globalThis.fetch = originalFetch;
    }
  });
});

describe("Desktop updates route", () => {
  let app: Hono<TestEnv>;
  let bindings: Bindings;

  beforeEach(() => {
    bindings = createBindings();
    // Seed a release.
    const db = getDb(bindings);
    db.execute(
      "INSERT INTO desktop_releases (id, version, channel, download_url, release_notes, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
      ["r1", "1.2.3", "stable", "https://example.com/download", "Release notes", 1000],
    );
    app = createTestApp();
  });

  it("GET /v2/desktop/download/latest returns release info as JSON", async () => {
    const res = await app.request("/v2/desktop/download/latest?channel=stable", {
      headers: { Accept: "application/json" },
    }, bindings);
    expect(res.status).toBe(200);
    const body = await jsonBody(res);
    expect(body.version).toBe("1.2.3");
    expect(body.download_url).toBe("https://example.com/download");
    expect(body.manual_download_url).toBe("https://example.com/download");
    expect(body.channel).toBe("stable");
    expect(body.created_at).toBe(1000);
  });

  it("GET /v2/desktop/download/latest redirects for browser requests", async () => {
    const res = await app.request("/v2/desktop/download/latest?channel=stable", {
      headers: { Accept: "text/html" },
    }, bindings);
    expect(res.status).toBe(302);
    expect(res.headers.get("Location")).toBe("https://example.com/download");
  });

  it("GET /v2/desktop/download/latest returns 404 for unknown channel", async () => {
    const res = await app.request("/v2/desktop/download/latest?channel=beta", {
      headers: { Accept: "application/json" },
    }, bindings);
    expect(res.status).toBe(404);
  });
});

describe("Crisp route", () => {
  let app: Hono<TestEnv>;
  let bindings: Bindings;

  beforeEach(() => {
    bindings = createBindings();
    app = createTestApp();
  });

  it("GET /v1/crisp/unread returns stub with zero unread", async () => {
    const res = await app.request("/v1/crisp/unread?since=123", {}, bindings);
    expect(res.status).toBe(200);
    const body = await jsonBody(res);
    expect(body.unread_count).toBe(0);
    expect(body.messages).toEqual([]);
  });
});

describe("Memories search route", () => {
  let app: Hono<TestEnv>;
  let bindings: Bindings;

  beforeEach(() => {
    bindings = createBindings();
    app = createTestApp();
    // Seed some nodes.
    const db = getDb(bindings);
    db.execute(
      "INSERT INTO kg_nodes (uid, id, label, node_type, aliases, memory_ids, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
      ["test-uid", "acme", "Acme Corp", "concept", "[]", "[]", 0],
    );
    db.execute(
      "INSERT INTO kg_nodes (uid, id, label, node_type, aliases, memory_ids, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
      ["test-uid", "jane", "Jane Doe", "agent", "[]", "[]", 0],
    );
  });

  it("GET /v1/memories/search returns empty for empty query", async () => {
    const res = await app.request("/v1/memories/search?q=", {}, bindings);
    expect(res.status).toBe(200);
    const body = await jsonBody(res);
    expect(body.hits).toEqual([]);
  });

  it("GET /v1/memories/search returns matching nodes", async () => {
    const res = await app.request("/v1/memories/search?q=Acme&limit=10", {}, bindings);
    expect(res.status).toBe(200);
    const body = await jsonBody(res);
    const hits = body.hits as Array<{ id: string; title: string; score: number; source_type: string }>;
    expect(hits.length).toBeGreaterThanOrEqual(1);
    const acme = hits.find((h) => h.title === "Acme Corp");
    expect(acme).toBeDefined();
    expect(acme?.source_type).toBe("concept");
  });
});

describe("Reverse geocode route", () => {
  let app: Hono<TestEnv>;
  let bindings: Bindings;

  beforeEach(() => {
    bindings = createBindings();
    app = createTestApp();
  });

  it("POST /v1/geocode/reverse returns 403 without Pro", async () => {
    const res = await app.request("/v1/geocode/reverse", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ lat: 37.7749, lng: -122.4194 }),
    }, bindings);
    expect(res.status).toBe(403);
  });

  it("POST /v1/geocode/reverse returns cached result on second call", async () => {
    const db = getDb(bindings);
    db.execute(
      "INSERT INTO user_subscriptions (uid, plan, status, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5)",
      ["test-uid", "pro", "active", 0, 0],
    );
    bindings.MAPTILER_API_KEY = "test-maptiler-key";

    let fetchCalls = 0;
    const originalFetch = globalThis.fetch;
    globalThis.fetch = (async (input: RequestInfo | URL, init?: RequestInit) => {
      fetchCalls += 1;
      const req = input instanceof Request ? input : new Request(input, init);
      const url = req.url;
      if (url.includes("api.maptiler.com")) {
        return new Response(JSON.stringify({
          features: [{ place_name: "San Francisco, CA, USA", place_type: ["city"] }],
        }), { headers: { "Content-Type": "application/json" } });
      }
      return new Response("not found", { status: 404 });
    }) as typeof fetch;
    try {
      const first = await app.request("/v1/geocode/reverse", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ lat: 37.7749, lng: -122.4194 }),
      }, bindings);
      expect(first.status).toBe(200);
      const firstBody = await jsonBody(first);
      expect(firstBody.place_label).toBe("San Francisco, CA, USA");
      expect(firstBody.place_category).toBe("city");
      expect(firstBody.source).toBe("maptiler");
      expect(firstBody.attribution).toBe("© OpenStreetMap contributors");
      expect(firstBody.geohash).toBeDefined();
      expect(fetchCalls).toBe(1);

      const second = await app.request("/v1/geocode/reverse", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ lat: 37.7749, lng: -122.4194 }),
      }, bindings);
      expect(second.status).toBe(200);
      const secondBody = await jsonBody(second);
      expect(secondBody.place_label).toBe("San Francisco, CA, USA");
      expect(secondBody.source).toBe("cache");
      // Second call must not hit fetch again.
      expect(fetchCalls).toBe(1);
    } finally {
      globalThis.fetch = originalFetch;
    }
  });
});

describe("Location memory routes", () => {
  let app: Hono<TestEnv>;
  let bindings: Bindings;

  beforeEach(() => {
    bindings = createBindings();
    app = createTestApp();
  });

  it("POST /v1/memories/location stores and returns id", async () => {
    const res = await app.request("/v1/memories/location", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        lat: 37.7749,
        lng: -122.4194,
        accuracy: 10,
        place_label: "San Francisco",
        place_category: "city",
        timestamp: 1700000000,
      }),
    }, bindings);
    expect(res.status).toBe(200);
    const body = await jsonBody(res);
    expect(body.status).toBe("ok");
    expect(typeof body.id).toBe("string");
    expect((body.id as string).length).toBeGreaterThan(0);
  });

  it("GET /v1/memories/locations lists stored memories", async () => {
    await app.request("/v1/memories/location", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        memory_id: "mem-1",
        lat: 37.7749,
        lng: -122.4194,
        place_label: "San Francisco",
        timestamp: 1700000000,
      }),
    }, bindings);
    await app.request("/v1/memories/location", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        lat: 40.7128,
        lng: -74.006,
        place_label: "New York",
        timestamp: 1700000100,
      }),
    }, bindings);

    const res = await app.request("/v1/memories/locations", {}, bindings);
    expect(res.status).toBe(200);
    const body = await jsonBody(res) as { memories: Array<{ id: string; place_label: string; lat: number }>; total: number };
    expect(body.memories.length).toBe(2);
    expect(body.total).toBe(2);
    // Ordered by timestamp DESC — New York (later) first.
    expect(body.memories[0].place_label).toBe("New York");
    expect(body.memories[1].place_label).toBe("San Francisco");
  });

  it("DELETE /v1/memories/locations/:id removes the memory", async () => {
    const storeRes = await app.request("/v1/memories/location", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        lat: 37.7749,
        lng: -122.4194,
        timestamp: 1700000000,
      }),
    }, bindings);
    const storeBody = await jsonBody(storeRes);
    const id = storeBody.id as string;

    const delRes = await app.request(`/v1/memories/locations/${id}`, { method: "DELETE" }, bindings);
    expect(delRes.status).toBe(200);

    const listRes = await app.request("/v1/memories/locations", {}, bindings);
    const listBody = await jsonBody(listRes) as { memories: unknown[]; total: number };
    expect(listBody.memories.length).toBe(0);
    expect(listBody.total).toBe(0);
  });
});
