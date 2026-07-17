import { expect, test } from "bun:test";
import { chatSystemPrompt, omiSystemPrompt } from "./chat-system-prompt";

test("adds custom instructions after Omi's default prompt", () => {
  expect(chatSystemPrompt("  Reply in Spanish.  ")).toBe(`${omiSystemPrompt}\n\nReply in Spanish.`);
});

test("injects user name, languages, and soul context", () => {
  const prompt = chatSystemPrompt("", {
    name: "Alex",
    languages: ["English", "Spanish"],
    soul: { goals: "Build Omi." },
  });
  expect(prompt.startsWith(omiSystemPrompt)).toBe(true);
  expect(prompt.includes("The user's name is Alex.")).toBe(true);
  expect(prompt.includes("The user's preferred languages: English, Spanish.")).toBe(true);
  expect(prompt.includes("User context — goals:\nBuild Omi.")).toBe(true);
});
