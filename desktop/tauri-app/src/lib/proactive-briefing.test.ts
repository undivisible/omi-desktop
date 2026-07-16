import { expect, test } from "bun:test";
import { defaultSettings } from "./tauri";
import { hasVisibleBriefing, shouldShowIdleBriefing, shouldSurfaceBriefing } from "./proactive-briefing";

const briefing = {
  open_tasks: 1,
  due_today: 0,
  calendar_events_today: 0,
  highlights: [{ kind: "task" as const, title: "Prepare brief", detail: "High priority" }],
  summary: "One task",
};

test("morning briefing only surfaces in an opted-in active notch", () => {
  const settings = {
    ...defaultSettings(),
    notchMode: true,
    notchEnabled: true,
    dailySummary: true,
  };

  expect(shouldSurfaceBriefing(settings, briefing)).toBe(true);
  expect(shouldSurfaceBriefing({ ...settings, notificationsEnabled: false }, briefing)).toBe(false);
  expect(shouldSurfaceBriefing({ ...settings, notificationFrequency: "off" }, briefing)).toBe(false);
});

test("empty morning briefings stay out of the notch", () => {
  expect(
    shouldSurfaceBriefing(
      { ...defaultSettings(), notchMode: true, notchEnabled: true, dailySummary: true },
      { open_tasks: 0, due_today: 0, calendar_events_today: 0, highlights: [], summary: "Nothing due" },
    ),
  ).toBe(false);
});

test("shows a home briefing when local work needs attention", () => {
  expect(hasVisibleBriefing({ ...briefing, open_tasks: 1 })).toBe(true);
  expect(hasVisibleBriefing({ ...briefing, calendar_events_today: 1 })).toBe(true);
  expect(hasVisibleBriefing({ ...briefing, open_tasks: 0, calendar_events_today: 0 })).toBe(false);
  expect(hasVisibleBriefing(null)).toBe(false);
});

test("shows the ready state only before the first chat", () => {
  expect(shouldShowIdleBriefing(false)).toBe(true);
  expect(shouldShowIdleBriefing(true)).toBe(false);
});
