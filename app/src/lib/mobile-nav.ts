import type { AppScreen } from "./app.svelte";

export type NavItem = { id: AppScreen | "more"; label: string; icon: string };

export const desktopNav: NavItem[] = [
  { id: "home", label: "Home", icon: "home" },
  { id: "chat", label: "Chat", icon: "chat" },
  { id: "timeline", label: "Timeline", icon: "timeline" },
  { id: "workspace", label: "Workspace", icon: "work" },
];

export const mobileNav: NavItem[] = [
  { id: "home", label: "Home", icon: "home" },
  { id: "chat", label: "Chat", icon: "chat" },
  { id: "timeline", label: "Timeline", icon: "timeline" },
  { id: "workspace", label: "Workspace", icon: "work" },
  { id: "more", label: "More", icon: "menu" },
];

export const mobileMoreItems: { label: string; icon: string; screen: AppScreen; section?: import("./app.svelte").SettingsSection }[] = [
  { label: "Settings", icon: "settings", screen: "settings", section: "general" },
  { label: "Devices", icon: "bluetooth", screen: "settings", section: "devices" },
  { label: "Account", icon: "person", screen: "settings", section: "account" },
  { label: "Diagnostics", icon: "bug_report", screen: "settings", section: "diagnostics" },
];

export function navItemsForMobile(mobile: boolean): NavItem[] {
  return mobile ? mobileNav : desktopNav;
}
