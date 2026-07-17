import { expect, test } from "bun:test";
import { homeCardsFromMemory } from "./home-cards";
import { isPlaceholderThread } from "./thread-placeholders";
import { isMobileUserAgent, microphonePermissionGranted, requestMicrophonePermission } from "./runtime";

test("recognizes iOS and Android without treating desktop macOS as mobile", () => {
  expect(isMobileUserAgent("Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X)")).toBe(true);
  expect(isMobileUserAgent("Mozilla/5.0 (Linux; Android 15; Pixel 9)")).toBe(true);
  expect(isMobileUserAgent("Mozilla/5.0 (Macintosh; Intel Mac OS X 15_0)")).toBe(false);
});

test("reads microphone permission from the native webview status", async () => {
  expect(await microphonePermissionGranted(async () => ({ state: "granted" } as PermissionStatus))).toBe(true);
  expect(await microphonePermissionGranted(async () => ({ state: "denied" } as PermissionStatus))).toBe(false);
  expect(await microphonePermissionGranted()).toBe(undefined);
});

test("keeps mobile onboarding in the app when microphone access is denied", async () => {
  expect(
    await requestMicrophonePermission(
      async () => Promise.reject(new Error("denied")),
      async () => ({ state: "denied" } as PermissionStatus),
    ),
  ).toBe(false);
});

test("does not manufacture onboarding or disconnected-calendar cards", () => {
  expect(JSON.stringify(homeCardsFromMemory([], [], null))).toBe("[]");
});

test("routes workspace index cards to the context graph", () => {
  const cards = homeCardsFromMemory([], [], { file_count: 2, project_names: ["Omi"] } as any);
  expect(cards[0].title).toBe("Workspace index");
  expect(cards[0].target).toBe("context");
  expect(cards.length).toBe(2);
  expect(cards[1].title).toBe("These are Currents");
  expect(cards[1].target).toBe("insights");
});

test("replaces the Currents hint with real proactive work", () => {
  const cards = homeCardsFromMemory([{ id: "1", kind: "task", title: "Review", detail: "Omi needs this" }] as any, [], { file_count: 2, project_names: ["Omi"] } as any);
  expect(cards.some((card) => card.id === "currents-hint")).toBe(false);
});

test("hides only empty seeded chat placeholders", () => {
  expect(isPlaceholderThread({ title: "Welcome", messages: [] })).toBe(true);
  expect(isPlaceholderThread({ title: "Floating Bar", messages: [] })).toBe(true);
  expect(isPlaceholderThread({ title: "Welcome", messages: [{ sender: "user", text: "hi", timestamp: "" }] })).toBe(false);
});
