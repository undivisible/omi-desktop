import { expect, test } from "bun:test";
import { chatEndpoint, chatProviderConfig } from "./chat-provider";
import { defaultSettings } from "./tauri";

test("resolves saved and default chat provider settings", () => {
  const settings = defaultSettings();
  settings.provider = "custom";
  settings.chatModel = "";
  expect(JSON.stringify(chatProviderConfig(settings, { custom: { key: "secret", endpoint: "http://localhost:11434/v1", model: "local" } }))).toBe(
    JSON.stringify({ provider: "custom", key: "secret", endpoint: "http://localhost:11434/v1", model: "local" }),
  );
  expect(chatEndpoint("grok")).toBe("https://api.x.ai/v1");
});
