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
      { id: "acme", label: "Acme", node_type: "company" },
    ],
    [
      { source: "user", target: "omi", label: "uses" },
      { source: "user", target: "acme", label: "works_at" },
    ],
  ];
  invoke.mockImplementation((command: string) => {
    if (command === "get_memory_graph") return Promise.resolve(localGraph);
    if (command === "omi_api_get") return Promise.reject(new Error("offline"));
    return Promise.reject(new Error(`unexpected command: ${command}`));
  });

  const [nodes, edges] = await getMemoryGraph("token");
  expect(JSON.stringify(nodes.map((n) => n.id))).toBe(JSON.stringify(["user", "acme"]));
  expect(JSON.stringify(edges.map((e) => e.source))).toBe(JSON.stringify(["user"]));
});
