import type { AppScreen } from "./app.svelte";

export type SidebarItem = {
  id: string;
  label: string;
  icon: string;
  screen: AppScreen;
};

export const sidebarItems: SidebarItem[] = [
  { id: "home", label: "Home", icon: "home", screen: "dashboard" },
  { id: "companion", label: "Companion", icon: "favorite", screen: "dashboard" },
  { id: "conversations", label: "Conversations", icon: "forum", screen: "conversations" },
  { id: "devices", label: "Devices", icon: "bluetooth", screen: "devices" },
  { id: "notes", label: "Notes", icon: "edit_note", screen: "notes" },
  { id: "calendar", label: "Calendar", icon: "calendar_month", screen: "calendar" },
  { id: "tasks", label: "Tasks", icon: "task_alt", screen: "tasks" },
  { id: "focus", label: "Focus", icon: "center_focus_strong", screen: "focus" },
  { id: "projects", label: "Projects", icon: "folder", screen: "projects" },
  { id: "research", label: "Research", icon: "hub", screen: "research" },
  { id: "location", label: "Location", icon: "location_on", screen: "location" },
  { id: "insights", label: "Insights", icon: "lightbulb", screen: "insights" },
  { id: "memories", label: "Memories", icon: "psychology", screen: "memories" },
  { id: "rewind", label: "Rewind", icon: "history", screen: "rewind" },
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
