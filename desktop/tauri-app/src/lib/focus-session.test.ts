import { expect, test } from "bun:test";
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
