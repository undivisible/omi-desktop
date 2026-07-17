// Knowledge graph routes: GET, sync, and search support.
import { Hono } from "hono";
import type { Bindings, AuthContext } from "../lib/types";
import { upsertKgNode, upsertKgEdge, edgeId, slugify } from "../lib/d1";

const app = new Hono<{ Bindings: Bindings; Variables: { auth: AuthContext } }>();

// GET /v1/knowledge-graph — return the user's graph.
app.get("/", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;

  const nodesResult = await db
    .prepare("SELECT id, label, node_type, aliases, memory_ids FROM kg_nodes WHERE uid = ?1 ORDER BY created_at ASC")
    .bind(auth.uid)
    .all();
  const edgesResult = await db
    .prepare("SELECT id, source_id, target_id, label, memory_ids FROM kg_edges WHERE uid = ?1 ORDER BY created_at ASC")
    .bind(auth.uid)
    .all();

  const nodes = (nodesResult.results ?? []).map((row) => ({
    id: String(row.id),
    label: String(row.label),
    node_type: String(row.node_type),
    aliases: safeParseArray(row.aliases),
    memory_ids: safeParseArray(row.memory_ids),
  }));
  const edges = (edgesResult.results ?? []).map((row) => ({
    id: String(row.id),
    source_id: String(row.source_id),
    target_id: String(row.target_id),
    label: String(row.label),
    memory_ids: safeParseArray(row.memory_ids),
  }));

  return c.json({ nodes, edges });
});

// POST /v1/knowledge-graph/sync — upsert local graph to cloud.
app.post("/sync", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;
  const body = await c.req.json< {
    nodes?: Array<{ id: string; label: string; node_type?: string; aliases?: string[]; memory_ids?: string[] }>;
    edges?: Array<{ id?: string; source_id: string; target_id: string; label: string; memory_ids?: string[] }>;
  }>();

  const nodes = Array.isArray(body.nodes) ? body.nodes : [];
  const edges = Array.isArray(body.edges) ? body.edges : [];

  let nodesSynced = 0;
  let edgesSynced = 0;

  for (const node of nodes) {
    const id = node.id?.trim();
    if (!id) continue;
    await upsertKgNode(db, auth.uid, {
      id,
      label: node.label,
      node_type: node.node_type,
      aliases: node.aliases,
      memory_ids: node.memory_ids,
    });
    nodesSynced++;
  }

  for (const edge of edges) {
    const sourceId = edge.source_id?.trim();
    const targetId = edge.target_id?.trim();
    if (!sourceId || !targetId) continue;
    const id = edge.id?.trim() || edgeId(sourceId, targetId, edge.label);
    await upsertKgEdge(db, auth.uid, {
      id,
      source_id: sourceId,
      target_id: targetId,
      label: edge.label,
      memory_ids: edge.memory_ids,
    });
    edgesSynced++;
  }

  return c.json({ nodes_synced: nodesSynced, edges_synced: edgesSynced });
});

function safeParseArray(raw: unknown): string[] {
  if (typeof raw !== "string") return [];
  try {
    const parsed: unknown = JSON.parse(raw);
    return Array.isArray(parsed) ? parsed.filter((v): v is string => typeof v === "string") : [];
  } catch {
    return [];
  }
}

// Export slugify and edgeId for the memories route.
export { slugify, edgeId };
export default app;
