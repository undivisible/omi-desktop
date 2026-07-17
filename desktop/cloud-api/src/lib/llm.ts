// LLM helper — OpenAI-compatible chat completion + knowledge graph extraction.
// The extraction prompt mirrors desktop/tauri-app/src-tauri/src/memory/extract.rs.

import type { ExtractionResult } from "./types";

export const EXTRACTION_PROMPT = `You are a knowledge graph extractor. Analyze the conversation and extract entities and relationships.

Return ONLY valid JSON in this exact format:
{"entities":[{"label":"Entity Name","entity_type":"agent|concept|technology|project|document|memory|feature|email|task|conversation","aliases":["alt name"]}],"relationships":[{"source":"Entity A","target":"Entity B","label":"works_at|knows|uses|built_with|part_of|member_of|speaks|prefers|related_to|created|manages"}]}

Rules:
- Extract only concrete, factual entities mentioned in the conversation.
- Use entity_type from: agent, concept, technology, project, document, memory, feature, email, task, conversation.
- Use "agent" for people and persons, "concept" for organizations and abstract ideas, "document" for physical or digital things, "technology" for tools and frameworks, "project" for named initiatives.
- Use relationship labels that are active verbs or prepositions: works_at, knows, uses, built_with, part_of, member_of, speaks, prefers, created, manages, related_to.
- Source and target in relationships must match entity labels exactly.
- Skip generic entities (the user, the assistant, today, now).
- If no entities are found, return {"entities":[],"relationships":[]}.
- Keep it concise: maximum 8 entities and 12 relationships per extraction.`;

const MAX_CONVERSATION_CHARS = 4000;

export type ChatCompletionOptions = {
  apiKey: string;
  baseUrl?: string;
  model: string;
  messages: Array<{ role: string; content: string }>;
};

export type ChatCompletionResult = {
  content: string;
  model: string;
};

export async function chatCompletion(opts: ChatCompletionOptions): Promise<ChatCompletionResult> {
  const baseUrl = (opts.baseUrl ?? "https://api.openai.com/v1").replace(/\/+$/, "");
  const url = `${baseUrl}/chat/completions`;
  const response = await fetch(url, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      Authorization: `Bearer ${opts.apiKey}`,
    },
    body: JSON.stringify({
      model: opts.model,
      messages: opts.messages,
      temperature: 0,
    }),
  });
  if (!response.ok) {
    const body = await response.text().catch(() => "");
    throw new Error(`LLM request failed (${response.status}): ${body.slice(0, 200)}`);
  }
  const data: unknown = await response.json();
  const content =
    typeof data === "object" &&
    data !== null &&
    "choices" in data &&
    Array.isArray((data as { choices: unknown }).choices) &&
    (data as { choices: Array<{ message?: { content?: string } }> }).choices.length > 0
      ? (data as { choices: Array<{ message?: { content?: string } }> }).choices[0]?.message?.content ?? ""
      : "";
  return { content, model: opts.model };
}

export function mapEntityType(raw: string): string {
  const normalized = raw.trim().toLowerCase();
  switch (normalized) {
    case "person":
    case "agent":
    case "user":
      return "agent";
    case "organization":
    case "org":
    case "company":
    case "place":
    case "location":
    case "concept":
      return "concept";
    case "thing":
    case "document":
    case "file":
      return "document";
    case "project":
      return "project";
    case "technology":
    case "tech":
    case "tool":
    case "framework":
      return "technology";
    case "memory":
      return "memory";
    case "feature":
      return "feature";
    case "email":
      return "email";
    case "task":
      return "task";
    case "conversation":
      return "conversation";
    default:
      return "concept";
  }
}

export function buildExtractionPrompt(text: string, existingLabels: string[]): string {
  const trimmed = text.trim();
  const conversation =
    trimmed.length > MAX_CONVERSATION_CHARS ? trimmed.slice(0, MAX_CONVERSATION_CHARS) : trimmed;
  const existingCtx =
    existingLabels.length === 0
      ? "No existing entities."
      : `Existing entities in the graph: ${existingLabels.join(", ")}`;
  return `${EXTRACTION_PROMPT}\n\nExisting context: ${existingCtx}\n\nConversation:\n${conversation}`;
}

export function parseExtractionResponse(content: string): ExtractionResult | null {
  const trimmed = content.trim();
  const jsonStr = extractJsonBlock(trimmed);
  if (!jsonStr) return null;
  try {
    const parsed = JSON.parse(jsonStr) as unknown;
    if (typeof parsed !== "object" || parsed === null) return null;
    const result = parsed as Partial<ExtractionResult>;
    const entities = Array.isArray(result.entities) ? result.entities : [];
    const relationships = Array.isArray(result.relationships) ? result.relationships : [];
    if (entities.length === 0 && relationships.length === 0) return null;
    return { entities, relationships };
  } catch {
    return null;
  }
}

function extractJsonBlock(text: string): string | null {
  // Direct JSON parse.
  try {
    JSON.parse(text) as unknown;
    return text;
  } catch {
    // continue
  }

  // Find first { and last }.
  const start = text.indexOf("{");
  const end = text.lastIndexOf("}");
  if (start !== -1 && end > start) {
    const candidate = text.slice(start, end + 1);
    try {
      JSON.parse(candidate) as unknown;
      return candidate;
    } catch {
      // continue
    }
  }

  // Try ```json block.
  const jsonStart = text.indexOf("```json");
  if (jsonStart !== -1) {
    const after = text.slice(jsonStart + 7);
    const codeEnd = after.indexOf("```");
    if (codeEnd !== -1) {
      const candidate = after.slice(0, codeEnd).trim();
      try {
        JSON.parse(candidate) as unknown;
        return candidate;
      } catch {
        // continue
      }
    }
  }

  // Try ``` block.
  const codeStart = text.indexOf("```");
  if (codeStart !== -1) {
    const after = text.slice(codeStart + 3);
    const codeEnd = after.indexOf("```");
    if (codeEnd !== -1) {
      const candidate = after.slice(0, codeEnd).trim();
      try {
        JSON.parse(candidate) as unknown;
        return candidate;
      } catch {
        // continue
      }
    }
  }

  return null;
}
