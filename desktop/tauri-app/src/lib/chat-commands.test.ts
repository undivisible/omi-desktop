import { expect, test } from "bun:test";
import { chatCommandHelp, parseChatCommand, resolveModelSelection } from "./chat-commands";

test("only accepts /model and /help slash commands", () => {
  expect(JSON.stringify(parseChatCommand("/model"))).toBe(JSON.stringify({ kind: "model", query: "" }));
  expect(JSON.stringify(parseChatCommand("/model grok-4.5"))).toBe(JSON.stringify({ kind: "model", query: "grok-4.5" }));
  expect(JSON.stringify(parseChatCommand("/help"))).toBe(JSON.stringify({ kind: "help" }));
  expect(parseChatCommand("/m grok")).toBe(null);
  expect(parseChatCommand("/provider gemini")).toBe(null);
  expect(parseChatCommand("/p")).toBe(null);
  expect(parseChatCommand("hello")).toBe(null);
  expect(chatCommandHelp().includes("/model")).toBe(true);
  expect(chatCommandHelp().includes("/provider")).toBe(false);
});

test("selects an exact or unique fuzzy model match", () => {
  const credentials = { grok: { key: "key" }, openai: { key: "key" } };
  const discovered = { grok: ["grok-4.5", "grok-4.3"], openai: ["gpt-4.1"] };
  expect(JSON.stringify(resolveModelSelection("grok-4.5", ["grok", "openai"], credentials, discovered))).toBe(
    JSON.stringify({ provider: "grok", model: "grok-4.5" }),
  );
  expect(JSON.stringify(resolveModelSelection("claude sonnet 5", ["grok"], credentials, { grok: ["claude-sonnet-5"] }))).toBe(
    JSON.stringify({ provider: "grok", model: "claude-sonnet-5" }),
  );
  expect(JSON.stringify(resolveModelSelection("4.5", ["grok"], credentials, discovered))).toBe(
    JSON.stringify({ provider: "grok", model: "grok-4.5" }),
  );
  expect(resolveModelSelection("grok-4", ["grok"], credentials, discovered)).toBe(null);
  expect(resolveModelSelection("", ["grok"], credentials, discovered)).toBe(null);
});
