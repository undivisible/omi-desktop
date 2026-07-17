import type { ChatMessage, MemoryEdge, MemoryNode, ProactiveEvent, Project, ScanSnapshot, Settings } from "./tauri";
import { defaultSettings, getMemoryGraph } from "./tauri";
import { homeCardsFromMemory, type HomeCard } from "./home-cards";
import { isMobileUserAgent } from "./runtime";

export type ChatThread = {
  id: string;
  title: string;
  preview: string;
  updatedAt: number;
  messages: ChatMessage[];
  embeds?: string[];
  pinned?: boolean;
  projectId?: string | null;
};

/** Main content areas — four product spaces plus settings. */
export type AppScreen =
  | "home" // what matters now (absorbs dashboard, insights, focus)
  | "chat" // ask/plan/act (absorbs chat, research, companion)
  | "timeline" // what happened (absorbs conversations, rewind, memories, location)
  | "workspace" // deliberate work (absorbs projects, notes, tasks, calendar)
  | "settings";

/** Sub-views within the Timeline space. */
export type TimelineView = "conversations" | "rewind" | "memories" | "location";

/** Sub-views within the Workspace space. */
export type WorkspaceView = "projects" | "notes" | "tasks" | "calendar";

/** Chat modes within the Chat space. */
export type ChatMode = "chat" | "research" | "companion";

export type SettingsSection =
  | "general"
  | "rewind"
  | "transcription"
  | "notifications"
  | "privacy"
  | "location"
  | "memory"
  | "connect"
  | "providers"
  | "profile"
  | "overlay"
  | "shortcuts"
  | "floatingBar"
  | "aiChat"
  | "accounts"
  | "assistants"
  | "advanced"
  | "about"
  | "account"
  | "diagnostics"
  | "help"
  | "apps"
  | "devices";

export const app = $state({
  settings: defaultSettings() as Settings,
  chat: [] as ChatMessage[],
  threads: [] as ChatThread[],
  activeThreadId: "" as string,
  chatMode: "chat" as ChatMode,
  companionThreadId: "" as string,
  activeProjectId: "" as string,
  projects: [] as Project[],
  openNotePath: "" as string,
  openConversationId: "" as string,
  threadQuery: "" as string,
  nodes: [] as MemoryNode[],
  edges: [] as MemoryEdge[],
  scan: null as ScanSnapshot | null,
  toast: "" as string,
  toastTimer: 0 as number,
  onboarded: false,
  mobile: isMobileUserAgent(),
  /** 0 perms, 1 name, 2 languages, 3 oauth, 4 file scan */
  step: 0,
  busy: false,
  scanning: false,
  screen: "home" as AppScreen,
  timelineView: "conversations" as TimelineView,
  workspaceView: "projects" as WorkspaceView,
  settingsSection: "profile" as SettingsSection,
  globalSearchOpen: false,
  omnibarDraft: "" as string,
  omnibarPendingMessage: "" as string,
  omnibarFocused: false,
  sidebarVisible: true,
  homeCards: [] as HomeCard[],
  proactiveEvents: [] as ProactiveEvent[],
  listening: false,
  onboardingVoiceDemo: false,
  helpUnread: 0,
  helpLatestTimestamp: 0,
  capturing: false,
  sidebarCollapsed: false,
  /** Saved API keys map (persisted inside settings JSON under providerKeys if present) */
  providerKeys: {} as Record<string, { key: string; endpoint?: string; model?: string; embeddingModel?: string }>,
  providerModels: {} as Record<string, string[]>,
  refreshGraph: async () => {
    try {
      const [nodes, edges] = await getMemoryGraph(app.settings.authToken);
      app.nodes = nodes;
      app.edges = edges;
    } catch {
      // Graph refresh is best-effort
    }
  },
});

export function toggleSidebar() {
  app.sidebarCollapsed = !app.sidebarCollapsed;
  if (typeof localStorage !== "undefined") {
    localStorage.setItem("omi-sidebar-collapsed", String(app.sidebarCollapsed));
  }
}

export function toggleSidebarVisible() {
  app.sidebarVisible = !app.sidebarVisible;
  if (typeof localStorage !== "undefined") {
    localStorage.setItem("omi-sidebar-visible", String(app.sidebarVisible));
  }
}

export function restoreSidebarCollapsed() {
  if (typeof localStorage !== "undefined") {
    app.sidebarCollapsed = localStorage.getItem("omi-sidebar-collapsed") === "true";
    app.sidebarVisible = localStorage.getItem("omi-sidebar-visible") !== "false";
  }
}

export function showToast(message: string, ms = 2800) {
  app.toast = message;
  if (app.toastTimer) window.clearTimeout(app.toastTimer);
  app.toastTimer = window.setTimeout(() => {
    app.toast = "";
  }, ms);
}

export function activeThread(): ChatThread | undefined {
  return app.threads.find((t) => t.id === app.activeThreadId);
}

export function setThreadMessages(threadId: string, messages: ChatMessage[]) {
  app.threads = app.threads.map((thread) =>
    thread.id === threadId
      ? {
          ...thread,
          messages,
          preview: messages.at(-1)?.text.slice(0, 80) || thread.preview,
          updatedAt: Date.now(),
        }
      : thread,
  );
  if (app.activeThreadId === threadId) app.chat = messages;
}

export function filterThreads(q: string): ChatThread[] {
  const s = q.trim().toLowerCase();
  if (!s) return app.threads;
  return app.threads.filter(
    (t) =>
      t.title.toLowerCase().includes(s) ||
      t.preview.toLowerCase().includes(s) ||
      t.embeds?.some((e) => e.toLowerCase().includes(s)) ||
      t.messages.some((m) => m.text.toLowerCase().includes(s)),
  );
}

export function seedHomeCardsFromMemory() {
  app.homeCards = homeCardsFromMemory(app.proactiveEvents, app.nodes, app.scan);
}
