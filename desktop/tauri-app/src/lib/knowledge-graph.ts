export type GraphNode = { id: string; label: string; node_type: string };
export type GraphEdge = { source: string; target: string; label: string };

export const MAX_RENDERED_GRAPH_NODES = 120;

export function renderedKnowledgeGraph(nodes: GraphNode[], edges: GraphEdge[]): [GraphNode[], GraphEdge[]] {
  const renderedNodes = [
    ...nodes.filter((node) => !["user", "omi"].includes(node.id)),
    ...nodes.filter((node) => ["user", "omi"].includes(node.id)),
  ].slice(0, MAX_RENDERED_GRAPH_NODES);
  const renderedIds = new Set(renderedNodes.map((node) => node.id));
  return [renderedNodes, edges.filter((edge) => renderedIds.has(edge.source) && renderedIds.has(edge.target))];
}

export function hasMeaningfulMemoryGraph(nodes: GraphNode[]): boolean {
  return nodes.some((node) => !["user", "omi"].includes(node.id));
}

export function shouldFetchCloudGraph(nodes: GraphNode[], authToken?: string): boolean {
  return Boolean(authToken?.trim()) && !hasMeaningfulMemoryGraph(nodes);
}

function string(value: unknown): string | undefined {
  return typeof value === "string" && value.trim() ? value : undefined;
}

export function normalizeKnowledgeGraph(value: unknown): [GraphNode[], GraphEdge[]] {
  if (!value || typeof value !== "object") return [[], []];
  const graph = value as { nodes?: unknown; edges?: unknown };
  const nodes = Array.isArray(graph.nodes)
    ? graph.nodes.flatMap((value): GraphNode[] => {
        if (!value || typeof value !== "object") return [];
        const node = value as Record<string, unknown>;
        const id = string(node.id);
        const label = string(node.label);
        return id && label ? [{ id, label, node_type: string(node.node_type) || "concept" }] : [];
      })
    : [];
  const edges = Array.isArray(graph.edges)
    ? graph.edges.flatMap((value): GraphEdge[] => {
        if (!value || typeof value !== "object") return [];
        const edge = value as Record<string, unknown>;
        const source = string(edge.source_id);
        const target = string(edge.target_id);
        return source && target ? [{ source, target, label: string(edge.label) || "related to" }] : [];
      })
    : [];
  return nodes.length > MAX_RENDERED_GRAPH_NODES ? renderedKnowledgeGraph(nodes, edges) : [nodes, edges];
}
