import { expect, test } from "bun:test";
import { chatSystemPrompt, omiSystemPrompt } from "./chat-system-prompt";

test("adds custom instructions after Omi's default prompt", () => {
  expect(chatSystemPrompt("  Reply in Spanish.  ")).toBe(`${omiSystemPrompt}\n\nReply in Spanish.`);
});
