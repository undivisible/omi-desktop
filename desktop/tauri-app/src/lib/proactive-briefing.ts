import { invoke } from "@tauri-apps/api/core";
import type { Settings } from "$lib/tauri";

export type ProactiveBriefing = {
  open_tasks: number;
  due_today: number;
  calendar_events_today: number;
  highlights: { kind: "task" | "calendar"; title: string; detail: string }[];
  summary: string;
};

export function getProactiveBriefing(): Promise<ProactiveBriefing> {
  return invoke("get_proactive_briefing");
}

export function hasVisibleBriefing(briefing: ProactiveBriefing | null): boolean {
  return Boolean(briefing && (briefing.open_tasks || briefing.calendar_events_today));
}

export function shouldShowIdleBriefing(hasChatHistory: boolean): boolean {
  return !hasChatHistory;
}

export function shouldSurfaceBriefing(settings: Settings, briefing: ProactiveBriefing): boolean {
  return Boolean(
    settings.notchMode &&
      settings.notchEnabled &&
      settings.notificationsEnabled &&
      settings.dailySummary &&
      settings.notificationFrequency !== "off" &&
      (briefing.open_tasks || briefing.due_today || briefing.calendar_events_today),
  );
}
