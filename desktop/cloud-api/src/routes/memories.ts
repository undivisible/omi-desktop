// Memories routes: search (FTS5) + LLM extraction.
import { Hono } from "hono";
import type { Bindings, AuthContext, MemorySearchResponse, MemoryExtractRequest, MemoryExtractResponse } from "../lib/types";
import { upsertKgNode, upsertKgEdge, edgeId, slugify } from "../lib/d1";
import { buildExtractionPrompt, parseExtractionResponse, mapEntityType, chatCompletion } from "../lib/llm";

const app = new Hono<{ Bindings: Bindings; Variables: { auth: AuthContext } }>();

// GET /v1/memories/search — FTS5 search over the user's kg_nodes.
app.get("/search", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;

  const q = c.req.query("q")?.trim() ?? "";
  const limit = Math.min(50, Math.max(1, Number(c.req.query("limit") ?? 24) || 24));

  if (!q) {
    const response: MemorySearchResponse = { hits: [] };
    return c.json(response);
  }

  // FTS5 query — escape special characters by quoting.
  const ftsQuery = q.replace(/["']/g, "").trim();
  if (!ftsQuery) {
    const response: MemorySearchResponse = { hits: [] };
    return c.json(response);
  }

  const result = await db
    .prepare(
      `SELECT n.id, n.label, n.node_type, bm25(kg_nodes_fts) as score
       FROM kg_nodes_fts
       JOIN kg_nodes n ON n.rowid = kg_nodes_fts.rowid
       WHERE kg_nodes_fts MATCH ?1 AND n.uid = ?2
       ORDER BY score
       LIMIT ?3`,
    )
    .bind(ftsQuery, auth.uid, limit)
    .all();

  const hits = (result.results ?? []).map((row) => ({
    id: String(row.id),
    title: String(row.label),
    score: Number(row.score ?? 0),
    source_type: String(row.node_type ?? "concept"),
  }));

  const response: MemorySearchResponse = { hits };
  return c.json(response);
});

// POST /v1/memories/extract — extract entities from text via LLM, upsert into graph.
app.post("/extract", async (c) => {
  const auth = c.get("auth");
  const db = c.env.DB;
  const body = await c.req.json<MemoryExtractRequest>();

  const text = body.text?.trim() ?? "";
  if (text.length < 20) {
    const response: MemoryExtractResponse = { entities_added: 0, relationships_added: 0, skipped: 1 };
    return c.json(response);
  }

  // Determine API key: user-provided takes precedence, fall back to server key.
  const apiKey = body.api_key?.trim() || c.env.OPENAI_API_KEY || "";
  if (!apiKey) {
    return c.json({ error: "No API key available for extraction" }, 400);
  }
  const model = body.model?.trim() || "gpt-4o-mini";
  const baseUrl = body.endpoint?.trim() || undefined;

  // Fetch existing node labels for context.
  const existingResult = await db
    .prepare("SELECT label FROM kg_nodes WHERE uid = ?1 AND id NOT IN ('user', 'omi') LIMIT 40")
    .bind(auth.uid)
    .all();
  const existingLabels = (existingResult.results ?? []).map((r) => String(r.label));

  const prompt = buildExtractionPrompt(text, existingLabels);
  const completion = await chatCompletion({
    apiKey,
    baseUrl,
    model,
    messages: [{ role: "user", content: prompt }],
  });

  const extraction = parseExtractionResponse(completion.content);
  if (!extraction) {
    const response: MemoryExtractResponse = { entities_added: 0, relationships_added: 0, skipped: 1 };
    return c.json(response);
  }

  // Build label → slug map.
  const labelToSlug = new Map<string, string>();
  const slugToType = new Map<string, string>();
  for (const entity of extraction.entities) {
    const lower = entity.label.toLowerCase();
    const slug = slugify(entity.label);
    labelToSlug.set(lower, slug);
    slugToType.set(slug, mapEntityType(entity.entity_type));
  }

  let entitiesAdded = 0;
  let relationshipsAdded = 0;

  for (const entity of extraction.entities) {
    const slug = slugify(entity.label);
    if (!slug || slug === "user" || slug === "omi") continue;
    await upsertKgNode(db, auth.uid, {
      id: slug,
      label: entity.label,
      node_type: mapEntityType(entity.entity_type),
      aliases: entity.aliases,
    });
    entitiesAdded++;
  }

  for (const rel of extraction.relationships) {
    const sourceSlug = labelToSlug.get(rel.source.toLowerCase()) ?? slugify(rel.source);
    const targetSlug = labelToSlug.get(rel.target.toLowerCase()) ?? slugify(rel.target);
    if (!sourceSlug || !targetSlug) continue;

    // Ensure both nodes exist.
    const sourceType = slugToType.get(sourceSlug) ?? "concept";
    const targetType = slugToType.get(targetSlug) ?? "concept";
    await upsertKgNode(db, auth.uid, { id: sourceSlug, label: rel.source, node_type: sourceType });
    await upsertKgNode(db, auth.uid, { id: targetSlug, label: rel.target, node_type: targetType });

    await upsertKgEdge(db, auth.uid, {
      id: edgeId(sourceSlug, targetSlug, rel.label),
      source_id: sourceSlug,
      target_id: targetSlug,
      label: rel.label,
    });
    relationshipsAdded++;
  }

  const response: MemoryExtractResponse = {
    entities_added: entitiesAdded,
    relationships_added: relationshipsAdded,
    skipped: 0,
  };
  return c.json(response);
});

export default app;
