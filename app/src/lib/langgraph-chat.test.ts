import { expect, test } from "bun:test";

const { mock } = await import("bun:test") as unknown as {
  mock: {
    (): {
      mockImplementation(implementation: (command: string, args: unknown) => Promise<unknown>): void;
    };
    module(path: string, factory: () => unknown): void;
  };
};
const invoke = mock();

mock.module("@tauri-apps/api/core", () => ({ invoke }));

const { langgraphChat } = await import("./tauri");

test("sends LangGraph chat as a native request", async () => {
  const calls: [string, unknown][] = [];
  invoke.mockImplementation((command: string, args: unknown) => {
    calls.push([command, args]);
    return Promise.resolve({ status: "ok", content: "Hi" });
  });

  await langgraphChat({ messages: [{ role: "user", content: "Hello" }], threadId: "t-1" });

  expect(JSON.stringify(calls)).toBe(JSON.stringify([[
    "langgraph_chat",
    { messages: [{ role: "user", content: "Hello" }], threadId: "t-1" },
  ]]));
});
