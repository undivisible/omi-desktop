import { expect, test } from "bun:test";

declare const Bun: { file(path: URL): { text(): Promise<string> } };

test("keeps companion administration out of the chat rail", async () => {
  const source = await Bun.file(new URL("./components/Chat.svelte", import.meta.url)).text();

  expect(source.includes("{#each railThreads as thread (thread.id)}")).toBe(true);
  expect(source.includes("companionFormOpen")).toBe(false);
  expect(source.includes("editCompanionPersonality")).toBe(false);
  expect(source.includes("deleteCompanion")).toBe(false);
});
