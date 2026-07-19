export type GraphNode = { id: string; label: string; node_type: string };
export type GraphEdge = { source: string; target: string; label: string };

export const MAX_RENDERED_GRAPH_NODES = 64;

export type GraphPoint = { x: number; y: number; label: string };

export function fitKnowledgeGraph(points: GraphPoint[], width: number, height: number, radius: number): { scale: number; offsetX: number; offsetY: number } {
  if (!points.length || width <= 0 || height <= 0) return { scale: 1, offsetX: 0, offsetY: 0 };

  const bounds = points.reduce((result, point) => {
    const halfLabelWidth = Math.min(point.label.length, 20) * 3 + 4;
    result.left = Math.min(result.left, point.x - Math.max(radius, halfLabelWidth));
    result.right = Math.max(result.right, point.x + Math.max(radius, halfLabelWidth));
    result.top = Math.min(result.top, point.y - radius);
    result.bottom = Math.max(result.bottom, point.y + radius + 16);
    return result;
  }, { left: Infinity, right: -Infinity, top: Infinity, bottom: -Infinity });
  const padding = Math.max(radius * 2, 24);
  const contentWidth = Math.max(1, bounds.right - bounds.left + padding * 2);
  const contentHeight = Math.max(1, bounds.bottom - bounds.top + padding * 2);
  const scale = Math.max(0.05, Math.min(1, width / contentWidth, height / contentHeight));
  return {
    scale,
    offsetX: width / 2 - ((bounds.left + bounds.right) / 2) * scale,
    offsetY: height / 2 - ((bounds.top + bounds.bottom) / 2) * scale,
  };
}

export function renderedKnowledgeGraph(nodes: GraphNode[], edges: GraphEdge[]): [GraphNode[], GraphEdge[]] {
  const realNodes = nodes.filter((node) => !["user", "omi"].includes(node.id));
  if (!realNodes.length) return [[], []];
  const user = nodes.find((node) => node.id === "user") || { id: "user", label: "You", node_type: "user" };
  const renderedNodes = [user, ...realNodes.slice(0, MAX_RENDERED_GRAPH_NODES - 1)];
  const renderedIds = new Set(renderedNodes.map((node) => node.id));
  const renderedEdges = edges.filter((edge) => renderedIds.has(edge.source) && renderedIds.has(edge.target));
  const connected = new Set(renderedEdges.flatMap((edge) => [edge.source, edge.target]));
  for (const node of renderedNodes) {
    if (node.id !== "user" && !connected.has(node.id)) renderedEdges.push({ source: "user", target: node.id, label: "related to" });
  }
  return [renderedNodes, renderedEdges];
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
