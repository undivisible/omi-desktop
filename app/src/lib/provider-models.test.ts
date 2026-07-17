import { expect, test } from "bun:test";
import { availableProviderModels, configuredModels, connectedProviders, providerModelOptions } from "./provider-models";
import { defaultSettings } from "./tauri";

test("only exposes connected providers with a chat adapter", () => {
  const settings = defaultSettings();
  settings.oauth.grok = "connected";
  expect(JSON.stringify(connectedProviders(settings, { anthropic: { key: "sk-ant-hidden" }, cohere: { key: "cohere" }, deepgram: { key: "deepgram" }, custom: { key: "key", endpoint: "http://localhost:1234", model: "local" } }))).toBe('["custom","grok"]');
  expect(JSON.stringify(configuredModels("custom", { key: "key", model: " local " }))).toBe('["local"]');
});

test("uses the authenticated provider catalog without baking Grok models into the app", () => {
  expect(JSON.stringify(availableProviderModels("grok", undefined, []))).toBe("[]");
  expect(JSON.stringify(availableProviderModels("grok", { key: "xai", model: "team-model" }, ["grok-4.5", "remote-model"]))).toBe(JSON.stringify([
    "team-model", "grok-4.5", "remote-model",
  ]));
});

test("groups discovered models under their connected provider", () => {
  expect(JSON.stringify(providerModelOptions(
    ["gemini", "grok"],
    { gemini: { key: "key" }, grok: { key: "key" } },
    { gemini: ["gemini-2.5-pro"], grok: ["grok-4.5"] },
  ))).toBe(JSON.stringify([
    { provider: "gemini", model: "gemini-2.5-pro", label: "gemini · gemini-2.5-pro", value: "gemini\u0000gemini-2.5-pro" },
    { provider: "grok", model: "grok-4.5", label: "grok · grok-4.5", value: "grok\u0000grok-4.5" },
  ]));
});

test("includes LangGraph when enabled in settings", () => {
  const settings = defaultSettings();
  settings.langgraph = { endpoint: "http://localhost:8000", apiKey: "", enabled: true };
  expect(connectedProviders(settings, {}).includes("langgraph")).toBe(true);
});
