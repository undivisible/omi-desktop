import type { ChatMessage, MemoryEdge, MemoryNode, NoteNotebook, ProactiveEvent, Project, ScanSnapshot, Settings } from "./tauri";
import { defaultSettings, getMemoryGraph } from "./tauri";
import { homeCardsFromMemory, type HomeCard } from "./home-cards";
import { isMobileUserAgent } from "./runtime";

export type OmnibarAttachment = {
  id: string;
  name: string;
  path: string;
  sizeLabel: string;
  content?: string;
};

export type ChatThread = {
  id: string;
  title: string;
  preview: string;
  updatedAt: number;
  messages: ChatMessage[];
  embeds?: string[];
  pinned?: boolean;
  projectId?: string | null;
  isCompanion?: boolean;
  personality?: string;
};

/** Main content areas — three product spaces plus settings. */
export type AppScreen =
  | "chat" // ask/plan/act
  | "timeline" // what happened (conversations, rewind, memories, location)
  | "workspace" // deliberate work (projects, notes, tasks, calendar)
  | "settings";

/** Sub-views within the Timeline space. */
export type TimelineView = "conversations" | "rewind" | "memories" | "location";

/** Sub-views within the Workspace space. */
export type WorkspaceView = "projects" | "notes" | "calendar" | "companions";

/** Chat modes within the Chat space. */
export type ChatMode = "chat" | "research" | "companion" | "project";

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
  | "agents"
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
  companionThreads: [] as { id: string; title: string; personality: string }[],
  projects: [] as Project[],
  openNotePath: "" as string,
  noteNotebooks: [] as NoteNotebook[],
  activeNotebook: "" as string,
  notesSidebarCollapsed: false,
  notesCreateRequest: "" as "" | "folder" | "note",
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
  screen: "chat" as AppScreen,
  timelineView: "conversations" as TimelineView,
  workspaceView: "projects" as WorkspaceView,
  calendarMode: "events" as "events" | "tasks",
  calendarView: "list" as "list" | "calendar",
  calendarRefreshRequested: 0,
  rewindRefreshRequested: 0,
  settingsSection: "profile" as SettingsSection,
  globalSearchOpen: false,
  globalSearchQuery: "" as string,
  conversationSearchHints: [] as string[],
  globalSearchHints: {} as Record<string, string[]>,
  omnibarSearchResults: [] as unknown[],
  omnibarDraft: "" as string,
  noteAssistantPrompt: "" as string,
  omnibarPendingMessage: "" as string,
  omnibarAttachments: [] as OmnibarAttachment[],
  omnibarModelPickerOpen: false,
  omnibarFocused: false,
  omnibarSubmittedAt: 0 as number,
  predictedNextQuestion: "" as string,
  homeCards: [] as HomeCard[],
  proactiveEvents: [] as ProactiveEvent[],
  listening: false,
  onboardingVoiceDemo: false,
  helpUnread: 0,
  helpLatestTimestamp: 0,
  capturing: false,
  startMeetingRequested: false,
  floatingCommandBarOpen: false,
  floatingCommandBarDraft: "",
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
