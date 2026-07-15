import type { FocusSession } from "./tauri";

export function isFocusGuideVisible(sessions: FocusSession[], loading: boolean, active: boolean): boolean {
  return !loading && !active && sessions.length === 0;
}

export function focusAppsLabel(apps: string[]): string | null {
  if (!apps.length) return null;
  const visible = apps.slice(0, 3);
  const remainder = apps.length - visible.length;
  return `${visible.join(", ")}${remainder ? ` +${remainder}` : ""}`;
}
