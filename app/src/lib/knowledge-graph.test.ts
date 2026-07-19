import { expect, test } from "bun:test";
import { fitKnowledgeGraph, hasMeaningfulMemoryGraph, MAX_RENDERED_GRAPH_NODES, normalizeKnowledgeGraph, renderedKnowledgeGraph, shouldFetchCloudGraph } from "./knowledge-graph";

test("normalizes the cloud knowledge graph response", () => {
  expect(JSON.stringify(normalizeKnowledgeGraph({
    nodes: [{ id: "person-1", label: "Ada", node_type: "person" }, { id: "bad" }],
    edges: [{ source_id: "person-1", target_id: "project-1", label: "works on" }, { source_id: "bad" }],
  }))).toBe(JSON.stringify([[{ id: "person-1", label: "Ada", node_type: "person" }], [{ source: "person-1", target: "project-1", label: "works on" }]]));
});

test("does not present the seeded local graph as user memory", () => {
  const seed = [{ id: "user", label: "User Profile", node_type: "user" }, { id: "omi", label: "Omi Assistant", node_type: "agent" }];
  expect(hasMeaningfulMemoryGraph(seed)).toBe(false);
  expect(shouldFetchCloudGraph(seed, "token")).toBe(true);
  expect(shouldFetchCloudGraph(seed)).toBe(false);
  expect(hasMeaningfulMemoryGraph([{ id: "project-omi", label: "Omi", node_type: "project" }])).toBe(true);
});

test("keeps the user anchor and bounds graph simulation input", () => {
  const nodes = [
    { id: "user", label: "User", node_type: "user" },
    { id: "omi", label: "Omi", node_type: "agent" },
    ...Array.from({ length: MAX_RENDERED_GRAPH_NODES }, (_, index) => ({ id: String(index), label: String(index), node_type: "memory" })),
  ];
  const [renderedNodes, renderedEdges] = renderedKnowledgeGraph(nodes, [
    { source: "0", target: "1", label: "kept" },
    { source: "user", target: "0", label: "anchor" },
    { source: "0", target: "omi", label: "removed" },
  ]);
  expect(renderedNodes.length).toBe(MAX_RENDERED_GRAPH_NODES);
  expect(renderedNodes.some((node) => node.id === "user")).toBe(true);
  expect(JSON.stringify(renderedEdges.slice(0, 2))).toBe(JSON.stringify([{ source: "0", target: "1", label: "kept" }, { source: "user", target: "0", label: "anchor" }]));
  expect(renderedEdges.length).toBe(MAX_RENDERED_GRAPH_NODES - 1);
});

test("anchors isolated graph nodes instead of leaving separate spheres", () => {
  const [nodes, edges] = renderedKnowledgeGraph([
    { id: "user", label: "You", node_type: "user" },
    { id: "ada", label: "Ada", node_type: "person" },
    { id: "paris", label: "Paris", node_type: "place" },
  ], []);
  expect(JSON.stringify(nodes.map((node) => node.id))).toBe(JSON.stringify(["user", "ada", "paris"]));
  expect(JSON.stringify(edges)).toBe(JSON.stringify([
    { source: "user", target: "ada", label: "related to" },
    { source: "user", target: "paris", label: "related to" },
  ]));
});

test("bounds cloud graph data before it reaches the context screen", () => {
  const [nodes, edges] = normalizeKnowledgeGraph({
    nodes: Array.from({ length: MAX_RENDERED_GRAPH_NODES + 1 }, (_, index) => ({ id: String(index), label: String(index) })),
    edges: [{ source_id: "0", target_id: String(MAX_RENDERED_GRAPH_NODES), label: "dropped" }],
  });
  expect(nodes.length).toBe(MAX_RENDERED_GRAPH_NODES);
  expect(edges.length).toBe(MAX_RENDERED_GRAPH_NODES - 1);
});

test("fits every graph label inside the available viewport", () => {
  const view = fitKnowledgeGraph([
    { x: -400, y: -120, label: "A long memory label" },
    { x: 560, y: 280, label: "Second node" },
  ], 400, 240, 16);
  expect(view.scale < 1).toBe(true);
  expect(view.offsetX > 0).toBe(true);
  expect(view.offsetY > 0).toBe(true);
});
