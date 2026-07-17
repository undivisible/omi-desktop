import { expect, test } from "bun:test";
import { chatEndpoint, chatProviderConfig, selectedChatModel } from "./chat-provider";
import { defaultSettings } from "./tauri";

test("resolves saved and default chat provider settings", () => {
  const settings = defaultSettings();
  settings.provider = "custom";
  settings.chatModel = "";
  expect(JSON.stringify(chatProviderConfig(settings, { custom: { key: "secret", endpoint: "http://localhost:11434/v1", model: "local" } }))).toBe(
    JSON.stringify({ provider: "custom", key: "secret", endpoint: "http://localhost:11434/v1", model: "local" }),
  );
  expect(chatEndpoint("grok")).toBe("https://api.x.ai/v1");
  expect(chatEndpoint("custom")).toBe("");
  expect(chatEndpoint("custom-openai")).toBe("");
});

test("does not send a previous provider's model after switching", () => {
  expect(selectedChatModel("gemini", "gpt-4o-mini", { key: "key", model: "gemini-2.0-flash" }, { gemini: ["gemini-2.0-flash"] })).toBe("gemini-2.0-flash");
  expect(selectedChatModel("openai", "gpt-4o-mini", { key: "key" }, { openai: ["gpt-4o-mini"] })).toBe("gpt-4o-mini");
});

test("requires the authenticated catalog for OAuth-only providers", () => {
  expect(selectedChatModel("grok", undefined, undefined, {})).toBe("");
});

test("routes tasks through their configured provider tier", () => {
  const settings = defaultSettings();
  settings.provider = "grok";
  settings.taskModelTiers = { notes: "smartest", conversations: "fastest" };
  settings.providerTierModels = { grok: { fastest: "grok-composer-2.5-fast", smartest: "grok-4.5" } };
  expect(chatProviderConfig(settings, { grok: { key: "key" } }, {}, "notes").model).toBe("grok-4.5");
  expect(chatProviderConfig(settings, { grok: { key: "key" } }, {}, "conversations").model).toBe("grok-composer-2.5-fast");
});

test("keeps an explicitly selected chat model over the automatic chat tier", () => {
  const settings = defaultSettings();
  settings.provider = "grok";
  settings.chatModel = "grok-composer-2.5-fast";
  settings.providerTierModels = { grok: { balanced: "grok-4.5" } };
  const keys = { grok: { key: "key", model: "grok-composer-2.5-fast" } };
  expect(chatProviderConfig(settings, keys, {}, "chat").model).toBe("grok-composer-2.5-fast");
  expect(chatProviderConfig(settings, keys, {}, "notes").model).toBe("grok-4.5");
});

test("keeps LangGraph out of general chat provider resolution", () => {
  const settings = defaultSettings();
  settings.provider = "langgraph";
  settings.langgraph = { endpoint: "http://127.0.0.1:9000", apiKey: "secret", enabled: true };
  expect(chatProviderConfig(settings, {}, {}, "chat").provider).toBe("");
  expect(chatProviderConfig(settings, {}, {}, "notes").provider).toBe("");
});

test("selects the LangGraph placeholder model", () => {
  expect(selectedChatModel("langgraph", undefined, undefined, {})).toBe("LangGraph");
});
