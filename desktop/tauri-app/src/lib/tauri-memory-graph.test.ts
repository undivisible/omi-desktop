import { expect, test } from "bun:test";

const { mock } = await import("bun:test") as unknown as {
  mock: {
    (): {
      mockImplementation(implementation: (command: string) => Promise<unknown>): void;
    };
    module(path: string, factory: () => unknown): void;
  };
};
const invoke = mock();

mock.module("@tauri-apps/api/core", () => ({ invoke }));

const { getMemoryGraph } = await import("./tauri");

test("falls back to the local graph when the cloud graph request fails", async () => {
  const localGraph = [
    [
      { id: "user", label: "User", node_type: "user" },
      { id: "omi", label: "Omi", node_type: "agent" },
    ],
    [{ source: "user", target: "omi", label: "uses" }],
  ];
  invoke.mockImplementation((command: string) => {
    if (command === "get_memory_graph") return Promise.resolve(localGraph);
    if (command === "omi_api_get") return Promise.reject(new Error("offline"));
    return Promise.reject(new Error(`unexpected command: ${command}`));
  });

  expect(JSON.stringify(await getMemoryGraph("token"))).toBe(JSON.stringify(localGraph));
});
