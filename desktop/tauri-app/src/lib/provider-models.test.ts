import { expect, test } from "bun:test";
import { availableProviderModels, configuredModels, connectedProviders } from "./provider-models";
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
