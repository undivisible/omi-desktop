import type { ChatMessage, MemoryEdge, MemoryNode, ProactiveEvent, ScanSnapshot, Settings } from "./tauri";
import { defaultSettings } from "./tauri";
import { homeCardsFromMemory, type HomeCard } from "./home-cards";
import { isMobileUserAgent } from "./runtime";

export type ChatThread = {
  id: string;
  title: string;
  preview: string;
  updatedAt: number;
  messages: ChatMessage[];
  embeds?: string[];
};

/** Main content areas matching native Omi sidebar. */
export type AppScreen =
  | "dashboard"
  | "conversations"
  | "chat"
  | "memories"
  | "tasks"
  | "rewind"
  | "focus"
  | "insights"
  | "context"
  | "settings";

export type SettingsSection =
  | "general"
  | "rewind"
  | "transcription"
  | "notifications"
  | "privacy"
  | "memory"
  | "connect"
  | "providers"
  | "profile"
  | "shortcuts"
  | "floatingBar"
  | "aiChat"
  | "accounts"
  | "assistants"
  | "advanced"
  | "about"
  | "account"
  | "diagnostics"
  | "help";

export const app = $state({
  settings: defaultSettings() as Settings,
  chat: [] as ChatMessage[],
  threads: [] as ChatThread[],
  activeThreadId: "" as string,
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
  screen: "dashboard" as AppScreen,
  settingsSection: "profile" as SettingsSection,
  homeCards: [] as HomeCard[],
  proactiveEvents: [] as ProactiveEvent[],
  listening: false,
  onboardingVoiceDemo: false,
  helpUnread: 0,
  helpLatestTimestamp: 0,
  capturing: false,
  /** Saved API keys map (persisted inside settings JSON under providerKeys if present) */
  providerKeys: {} as Record<string, { key: string; endpoint?: string; model?: string }>,
  providerModels: {} as Record<string, string[]>,
});

export function showToast(message: string, ms = 2800) {
  app.toast = message;
  if (app.toastTimer) window.clearTimeout(app.toastTimer);
  app.toastTimer = window.setTimeout(() => {
    app.toast = "";
  }, ms);
}

export function ensureDefaultThreads() {
  if (app.threads.length) return;
  const seed: ChatThread = {
    id: "t-welcome",
    title: "Welcome",
    preview: "Say hello to Omi",
    updatedAt: Date.now(),
    messages: app.chat,
    embeds: [],
  };
  app.threads = [seed];
  app.activeThreadId = seed.id;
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
