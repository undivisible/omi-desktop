import type { AppScreen } from "./app.svelte";

export type NavItem = { id: AppScreen; label: string; icon: string };

export const mainNav: NavItem[] = [
  { id: "chat", label: "Chat", icon: "chat" },
  { id: "timeline", label: "Timeline", icon: "timeline" },
  { id: "workspace", label: "Workspace", icon: "work" },
];

export const timelineSubNav: { id: import("./app.svelte").TimelineView; label: string; icon: string }[] = [
  { id: "conversations", label: "Conversations", icon: "forum" },
  { id: "rewind", label: "Timeline", icon: "history" },
  { id: "memories", label: "Memories", icon: "psychology" },
  { id: "location", label: "Location", icon: "location_on" },
];

export const workspaceSubNav: { id: import("./app.svelte").WorkspaceView; label: string; icon: string }[] = [
  { id: "projects", label: "Projects", icon: "folder" },
  { id: "companions", label: "Companions", icon: "smart_toy" },
  { id: "notes", label: "Notes", icon: "edit_note" },
  { id: "tasks", label: "Tasks", icon: "task_alt" },
  { id: "calendar", label: "Calendar", icon: "calendar_month" },
];
