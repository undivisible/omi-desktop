import { expect, test } from "bun:test";
import { hasMeaningfulMemoryGraph, normalizeKnowledgeGraph } from "./knowledge-graph";

test("normalizes the cloud knowledge graph response", () => {
  expect(JSON.stringify(normalizeKnowledgeGraph({
    nodes: [{ id: "person-1", label: "Ada", node_type: "person" }, { id: "bad" }],
    edges: [{ source_id: "person-1", target_id: "project-1", label: "works on" }, { source_id: "bad" }],
  }))).toBe(JSON.stringify([[{ id: "person-1", label: "Ada", node_type: "person" }], [{ source: "person-1", target: "project-1", label: "works on" }]]));
});

test("does not present the seeded local graph as user memory", () => {
  expect(hasMeaningfulMemoryGraph([{ id: "user", label: "User Profile", node_type: "user" }, { id: "omi", label: "Omi Assistant", node_type: "agent" }])).toBe(false);
  expect(hasMeaningfulMemoryGraph([{ id: "project-omi", label: "Omi", node_type: "project" }])).toBe(true);
});
