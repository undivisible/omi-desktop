import type { FocusSession } from "./tauri";

export function isFocusGuideVisible(sessions: FocusSession[], loading: boolean, active: boolean): boolean {
  return !loading && !active && sessions.length === 0;
}
