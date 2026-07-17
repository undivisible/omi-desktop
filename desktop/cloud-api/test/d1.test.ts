// Unit tests for D1 helpers — slugify, edgeId, upsert via mock D1.
import { describe, expect, it, beforeEach } from "bun:test";
import { slugify, edgeId, upsertKgNode, upsertKgEdge, ensureUser, nowSecs } from "../src/lib/d1";
import { MockD1Database } from "./mocks";

// Cast a MockD1Database to the D1Database interface expected by the helpers.
function asD1(db: MockD1Database): D1Database {
  return db as unknown as D1Database;
}

describe("slugify", () => {
  it("lowercases and replaces non-alphanumeric with hyphens", () => {
    expect(slugify("Acme Corp")).toBe("acme-corp");
    expect(slugify("Jane Doe")).toBe("jane-doe");
    expect(slugify("  Hello  World  ")).toBe("hello-world");
  });

  it("handles special characters", () => {
    expect(slugify("C++ Language")).toBe("c-language");
    expect(slugify("Node.js")).toBe("node-js");
  });

  it("returns empty for empty or symbol-only input", () => {
    expect(slugify("")).toBe("");
    expect(slugify("!!!")).toBe("");
  });
});

describe("edgeId", () => {
  it("creates a deterministic id from source, target, and label", () => {
    expect(edgeId("jane-doe", "acme-corp", "works_at")).toBe("jane-doe->acme-corp:works_at");
  });

  it("is stable for the same inputs", () => {
    const a = edgeId("a", "b", "knows");
    const b = edgeId("a", "b", "knows");
    expect(a).toBe(b);
  });
});

describe("D1 upsert helpers", () => {
  let db: MockD1Database;

  beforeEach(() => {
    db = new MockD1Database();
  });

  it("ensureUser inserts a new user row", async () => {
    await ensureUser(asD1(db), "uid-1", "test@example.com", "Test");
    const row = await db.prepare("SELECT uid, email FROM users WHERE uid = ?1").bind("uid-1").first();
    expect(row).not.toBeNull();
    expect(row?.uid).toBe("uid-1");
    expect(row?.email).toBe("test@example.com");
  });

  it("ensureUser updates email on conflict", async () => {
    await ensureUser(asD1(db), "uid-1", "old@example.com", null);
    await ensureUser(asD1(db), "uid-1", "new@example.com", null);
    const row = await db.prepare("SELECT email FROM users WHERE uid = ?1").bind("uid-1").first();
    expect(row?.email).toBe("new@example.com");
  });

  it("upsertKgNode inserts a new node", async () => {
    await upsertKgNode(asD1(db), "uid-1", { id: "acme", label: "Acme Corp", node_type: "concept" });
    const row = await db
      .prepare("SELECT id, label, node_type FROM kg_nodes WHERE uid = ?1 AND id = ?2")
      .bind("uid-1", "acme")
      .first();
    expect(row?.id).toBe("acme");
    expect(row?.label).toBe("Acme Corp");
    expect(row?.node_type).toBe("concept");
  });

  it("upsertKgNode updates an existing node", async () => {
    await upsertKgNode(asD1(db), "uid-1", { id: "acme", label: "Acme Corp", node_type: "concept" });
    await upsertKgNode(asD1(db), "uid-1", { id: "acme", label: "Acme Corporation", node_type: "concept" });
    const rows = await db
      .prepare("SELECT id, label FROM kg_nodes WHERE uid = ?1")
      .bind("uid-1")
      .all();
    expect(rows.results.length).toBe(1);
    expect(rows.results[0]?.label).toBe("Acme Corporation");
  });

  it("upsertKgEdge inserts a new edge", async () => {
    await upsertKgEdge(asD1(db), "uid-1", {
      id: "jane->acme:works_at",
      source_id: "jane",
      target_id: "acme",
      label: "works_at",
    });
    const row = await db
      .prepare("SELECT id, source_id, target_id, label FROM kg_edges WHERE uid = ?1")
      .bind("uid-1")
      .first();
    expect(row?.source_id).toBe("jane");
    expect(row?.target_id).toBe("acme");
    expect(row?.label).toBe("works_at");
  });

  it("upsertKgNode skips empty ids", async () => {
    await upsertKgNode(asD1(db), "uid-1", { id: "", label: "Empty", node_type: "concept" });
    const rows = await db.prepare("SELECT id FROM kg_nodes WHERE uid = ?1").bind("uid-1").all();
    expect(rows.results.length).toBe(0);
  });
});

describe("nowSecs", () => {
  it("returns a positive integer (unix seconds)", () => {
    const ts = nowSecs();
    expect(typeof ts).toBe("number");
    expect(ts).toBeGreaterThan(1700000000);
  });
});
