import { expect, test } from "bun:test";
import { recordingShortcut } from "./recording-shortcut";

test("recording shortcuts require a modifier and preserve modifier order", () => {
  expect(recordingShortcut({ key: "r", metaKey: true, ctrlKey: false, altKey: false, shiftKey: true } as KeyboardEvent)).toBe("⌘⇧R");
  expect(recordingShortcut({ key: "r", metaKey: false, ctrlKey: false, altKey: false, shiftKey: false } as KeyboardEvent)).toBe("");
  expect(recordingShortcut({ key: "Shift", metaKey: false, ctrlKey: false, altKey: false, shiftKey: true } as KeyboardEvent)).toBe(undefined);
});
