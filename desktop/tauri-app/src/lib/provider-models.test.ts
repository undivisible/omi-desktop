import { expect, test } from "bun:test";
import { configuredModels, connectedProviders } from "./provider-models";
import { defaultSettings } from "./tauri";

test("only exposes connected providers with a chat adapter", () => {
  const settings = defaultSettings();
  settings.oauth.grok = "connected";
  expect(JSON.stringify(connectedProviders(settings, { anthropic: { key: "sk-ant-hidden" }, cohere: { key: "cohere" }, deepgram: { key: "deepgram" }, custom: { key: "key", endpoint: "http://localhost:1234", model: "local" } }))).toBe('["custom","grok"]');
  expect(JSON.stringify(configuredModels("custom", { key: "key", model: " local " }))).toBe('["local"]');
});
