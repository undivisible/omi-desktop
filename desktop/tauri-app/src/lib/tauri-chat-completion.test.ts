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

const { chatCompletion } = await import("./tauri");

test("sends chat completion as one native request payload", async () => {
  const calls: [string, unknown][] = [];
  invoke.mockImplementation((command: string, args: unknown) => {
    calls.push([command, args]);
    return Promise.resolve({ content: "Hello", model: "grok-4.5" });
  });

  await chatCompletion({
    threadId: "thread-1",
    messages: [{ role: "user", content: "Hello" }],
    model: "grok-4.5",
    apiKey: "",
    endpoint: "https://api.x.ai/v1",
    stream: true,
  });

  expect(JSON.stringify(calls)).toBe(JSON.stringify([[
    "chat_completion",
    { input: { threadId: "thread-1", messages: [{ role: "user", content: "Hello" }], model: "grok-4.5", apiKey: "", endpoint: "https://api.x.ai/v1", stream: true } },
  ]]));
});
