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

const { archiveChatThread, deleteChatThread, renameChatThread, setChatThreadPinned } = await import("./tauri");

test("routes chat thread actions to the native memory commands", async () => {
  const calls: [string, unknown][] = [];
  invoke.mockImplementation((command: string, args: unknown) => {
    calls.push([command, args]);
    return Promise.resolve();
  });

  await renameChatThread("thread-1", "Project notes");
  await archiveChatThread("thread-1");
  await deleteChatThread("thread-1");
  await setChatThreadPinned("thread-1", true);

  expect(JSON.stringify(calls)).toBe(JSON.stringify([
    ["rename_chat_thread", { id: "thread-1", title: "Project notes" }],
    ["archive_chat_thread", { id: "thread-1" }],
    ["delete_chat_thread", { id: "thread-1" }],
    ["set_chat_thread_pinned", { id: "thread-1", pinned: true }],
  ]));
});
