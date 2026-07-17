import { expect, test } from "bun:test";
import { embeddingProviderConfig } from "./embedding-provider";
import { defaultSettings } from "./tauri";

test("uses Gemini's embedding endpoint without a chat model", () => {
  const settings = { ...defaultSettings(), provider: "gemini", chatModel: "gemini-2.5-pro" };
  expect(JSON.stringify(embeddingProviderConfig(settings, { gemini: { key: "key", model: "gemini-2.5-pro" } }))).toBe(JSON.stringify({ provider: "gemini", apiKey: "key" }));
});

test("requires an explicit embedding model for custom providers", () => {
  const settings = { ...defaultSettings(), provider: "custom" };
  expect(JSON.stringify(embeddingProviderConfig(settings, { custom: { key: "key", endpoint: "https://example.com/v1", model: "chat-model" } }))).toBe(JSON.stringify({ provider: "" }));
  expect(JSON.stringify(embeddingProviderConfig(settings, { custom: { key: "key", endpoint: "https://example.com/v1", embeddingModel: "embed-model" } }))).toBe(JSON.stringify({ provider: "custom", apiKey: "key", endpoint: "https://example.com/v1", model: "embed-model" }));
});

test("uses the Grok OAuth session for xAI embeddings", () => {
  const settings = { ...defaultSettings(), provider: "grok", oauth: { grok: "connected" as const } };
  expect(JSON.stringify(embeddingProviderConfig(settings, {}))).toBe(JSON.stringify({ provider: "grok", endpoint: "https://api.x.ai/v1", model: "grok-embedding-small" }));
});
