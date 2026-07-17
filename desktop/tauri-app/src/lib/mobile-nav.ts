import type { AppScreen } from "./app.svelte";

export type NavItem = { id: AppScreen; label: string; icon: string };

export const desktopNav: NavItem[] = [
  { id: "dashboard", label: "Home", icon: "home" },
  { id: "conversations", label: "Conversations", icon: "forum" },
  { id: "memories", label: "Memories", icon: "psychology" },
  { id: "research", label: "Research", icon: "hub" },
  { id: "tasks", label: "Tasks", icon: "task_alt" },
  { id: "rewind", label: "Rewind", icon: "history" },
  { id: "focus", label: "Focus", icon: "center_focus_strong" },
  { id: "insights", label: "Insights", icon: "lightbulb" },
  { id: "notes", label: "Notes", icon: "edit_note" },
];

export const mobileNav: NavItem[] = [
  { id: "dashboard", label: "Home", icon: "home" },
  { id: "memories", label: "Memories", icon: "psychology" },
  { id: "tasks", label: "Tasks", icon: "task_alt" },
  { id: "notes", label: "Notes", icon: "edit_note" },
  { id: "settings", label: "Settings", icon: "settings" },
];

export function navItemsForMobile(mobile: boolean): NavItem[] {
  return mobile ? mobileNav : desktopNav;
}
