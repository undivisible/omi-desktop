import type { MemoryNode, ProactiveEvent, ScanSnapshot } from "./tauri";

export type HomeCard = {
  id: string;
  kind: "task" | "memory" | "screenshot" | "appointment" | "current";
  title: string;
  body: string;
  when?: string;
  target?: "home" | "timeline" | "workspace";
};

export function homeCardsFromMemory(
  proactiveEvents: ProactiveEvent[],
  nodes: MemoryNode[],
  scan: ScanSnapshot | null,
): HomeCard[] {
  const cards: HomeCard[] = proactiveEvents.map((event) => ({
    id: `proactive-${event.id}`,
    kind: event.kind,
    title: event.title,
    body: event.detail,
    when: "Now",
    target: event.kind === "task" ? "workspace" : "timeline",
  }));
  for (const node of nodes.filter((node) => node.node_type === "project").slice(0, 8)) {
    cards.push({
      id: `m-${node.id}`,
      kind: "memory",
      title: node.label || "Project",
      body: "From workspace scan",
      target: "timeline",
    });
  }
  for (const node of nodes.filter((node) => node.node_type === "technology").slice(0, 4)) {
    cards.push({
      id: `t-${node.id}`,
      kind: "memory",
      title: node.label || "Tech",
      body: "Technology",
      target: "timeline",
    });
  }
  if (scan?.file_count) {
    cards.push({
      id: "shot-1",
      kind: "screenshot",
      title: "Workspace index",
      body: `${scan.file_count.toLocaleString()} files · ${scan.project_names?.length ?? 0} projects`,
      target: "timeline",
    });
    if (!proactiveEvents.length) {
      cards.push({
        id: "currents-hint",
        kind: "current",
        title: "These are Currents",
        body: "Essential notifications will appear here.",
        target: "home",
      });
    }
  }
  return cards;
}
