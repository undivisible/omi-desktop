import { expect, test } from "bun:test";
import { focusAppsLabel, isFocusGuideVisible } from "./focus-guide";
import { openFocusSession, type FocusSession } from "./tauri";

const session = (id: number, ended_at: string | null): FocusSession => ({
  id,
  name: "Focus",
  started_at: "2026-01-01T00:00:00Z",
  ended_at,
  duration_secs: null,
  app_tracked: [],
  note: "",
});

test("restores the open focus session instead of starting another one", () => {
  expect(openFocusSession([session(4, null), session(3, "2026-01-01T01:00:00Z")])?.id).toBe(4);
  expect(openFocusSession([session(3, "2026-01-01T01:00:00Z")])).toBe(undefined);
});

test("shows the focus guide only before the first inactive session", () => {
  expect(isFocusGuideVisible([], false, false)).toBe(true);
  expect(isFocusGuideVisible([], true, false)).toBe(false);
  expect(isFocusGuideVisible([], false, true)).toBe(false);
  expect(isFocusGuideVisible([session(1, "2026-01-01T01:00:00Z")], false, false)).toBe(false);
});

test("summarizes the apps recorded for a focus session", () => {
  expect(focusAppsLabel([])).toBe(null);
  expect(focusAppsLabel(["Cursor", "Safari"])).toBe("Cursor, Safari");
  expect(focusAppsLabel(["Cursor", "Safari", "Slack", "Terminal"])).toBe("Cursor, Safari, Slack +1");
});
