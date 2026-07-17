import type { AppScreen } from "./app.svelte";

export type NavItem = { id: AppScreen | "more"; label: string; icon: string };

export const desktopNav: NavItem[] = [
  { id: "dashboard", label: "Home", icon: "home" },
  { id: "conversations", label: "Conversations", icon: "forum" },
  { id: "memories", label: "Memories", icon: "psychology" },
  { id: "research", label: "Research", icon: "hub" },
  { id: "location", label: "Location", icon: "location_on" },
  { id: "tasks", label: "Tasks", icon: "task_alt" },
  { id: "rewind", label: "Rewind", icon: "history" },
  { id: "focus", label: "Focus", icon: "center_focus_strong" },
  { id: "insights", label: "Insights", icon: "lightbulb" },
  { id: "notes", label: "Notes", icon: "edit_note" },
];

export const mobileNav: NavItem[] = [
  { id: "chat", label: "Chats", icon: "chat" },
  { id: "memories", label: "Memories", icon: "psychology" },
  { id: "research", label: "Research", icon: "hub" },
  { id: "notes", label: "Notes", icon: "edit_note" },
  { id: "more", label: "More", icon: "menu" },
];

export const mobileMoreItems: { label: string; icon: string; screen: AppScreen; section?: import("./app.svelte").SettingsSection }[] = [
  { label: "Conversations", icon: "forum", screen: "conversations" },
  { label: "Insights", icon: "lightbulb", screen: "insights" },
  { label: "Tasks", icon: "task_alt", screen: "tasks" },
  { label: "Focus", icon: "center_focus_strong", screen: "focus" },
  { label: "Location", icon: "location_on", screen: "location" },
  { label: "Devices", icon: "bluetooth", screen: "devices" },
  { label: "Settings", icon: "settings", screen: "settings", section: "general" },
];

export function navItemsForMobile(mobile: boolean): NavItem[] {
  return mobile ? mobileNav : desktopNav;
}
