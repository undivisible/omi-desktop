import type { AppScreen } from "./app.svelte";

export type SidebarItem = {
  id: string;
  label: string;
  icon: string;
  screen: AppScreen;
};

export const sidebarItems: SidebarItem[] = [
  { id: "home", label: "Home", icon: "home", screen: "home" },
  { id: "chat", label: "Chat", icon: "chat", screen: "chat" },
  { id: "timeline", label: "Timeline", icon: "timeline", screen: "timeline" },
  { id: "workspace", label: "Workspace", icon: "work", screen: "workspace" },
];

export const sidebarItemIds = sidebarItems.map((item) => item.id);

export function visibleSidebarItems(order: string[] | undefined, hidden: string[] | undefined): SidebarItem[] {
  const known = new Map(sidebarItems.map((item) => [item.id, item]));
  const ordered = [...new Set([...(order ?? []), ...sidebarItemIds])]
    .map((id) => known.get(id))
    .filter((item): item is SidebarItem => Boolean(item));
  const hiddenItems = new Set(hidden ?? []);
  return ordered.filter((item) => !hiddenItems.has(item.id));
}

export function moveSidebarItem(order: string[] | undefined, itemId: string, beforeId: string): string[] {
  const ids = visibleSidebarItems(order, []).map((item) => item.id);
  const from = ids.indexOf(itemId);
  const to = ids.indexOf(beforeId);
  if (from < 0 || to < 0 || from === to) return ids;
  ids.splice(from, 1);
  ids.splice(to, 0, itemId);
  return ids;
}
