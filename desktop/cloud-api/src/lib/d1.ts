// D1 helper functions — thin wrappers around D1Database with typed results.

export function nowSecs(): number {
  return Math.floor(Date.now() / 1000);
}

export function parseJsonArray(raw: string | null | undefined): string[] {
  if (!raw) return [];
  try {
    const parsed: unknown = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.filter((v): v is string => typeof v === "string") : [];
  } catch {
    return [];
  }
}

export function parseJsonStringArray(raw: string | null | undefined): string[] {
  return parseJsonArray(raw);
}

export function jsonStringify(value: string[]): string {
  return JSON.stringify(value);
}

// Ensure a user row exists; upsert on first authenticated request.
export async function ensureUser(
  db: D1Database,
  uid: string,
  email: string | null,
  displayName: string | null,
): Promise<void> {
  const ts = nowSecs();
  await db
    .prepare(
      `INSERT INTO users (uid, email, display_name, created_at, updated_at)
       VALUES (?1, ?2, ?3, ?4, ?4)
       ON CONFLICT(uid) DO UPDATE SET
         email = COALESCE(excluded.email, users.email),
         display_name = COALESCE(excluded.display_name, users.display_name),
         updated_at = excluded.updated_at`,
    )
    .bind(uid, email, displayName, ts)
    .run();
}

// Upsert a knowledge-graph node for a user.
export async function upsertKgNode(
  db: D1Database,
  uid: string,
  node: {
    id: string;
    label: string;
    node_type?: string;
    aliases?: string[];
    memory_ids?: string[];
  },
): Promise<void> {
  const ts = nowSecs();
  const id = node.id.trim();
  if (!id) return;
  await db
    .prepare(
      `INSERT INTO kg_nodes (uid, id, label, node_type, aliases, memory_ids, created_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
       ON CONFLICT(uid, id) DO UPDATE SET
         label = excluded.label,
         node_type = excluded.node_type,
         aliases = excluded.aliases,
         memory_ids = excluded.memory_ids`,
    )
    .bind(
      uid,
      id,
      node.label,
      node.node_type ?? "concept",
      JSON.stringify(node.aliases ?? []),
      JSON.stringify(node.memory_ids ?? []),
      ts,
    )
    .run();
}

// Upsert a knowledge-graph edge for a user.
export async function upsertKgEdge(
  db: D1Database,
  uid: string,
  edge: {
    id: string;
    source_id: string;
    target_id: string;
    label: string;
    memory_ids?: string[];
  },
): Promise<void> {
  const ts = nowSecs();
  const id = edge.id.trim();
  if (!id) return;
  await db
    .prepare(
      `INSERT INTO kg_edges (uid, id, source_id, target_id, label, memory_ids, created_at)
       VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
       ON CONFLICT(uid, id) DO UPDATE SET
         source_id = excluded.source_id,
         target_id = excluded.target_id,
         label = excluded.label,
         memory_ids = excluded.memory_ids`,
    )
    .bind(
      uid,
      id,
      edge.source_id,
      edge.target_id,
      edge.label,
      JSON.stringify(edge.memory_ids ?? []),
      ts,
    )
    .run();
}

// Generate a deterministic edge id from source/target/label.
export function edgeId(sourceId: string, targetId: string, label: string): string {
  return `${sourceId}->${targetId}:${label}`;
}

// Slugify a label into a node id (matches the Rust slugify behavior).
export function slugify(input: string): string {
  return input
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}
