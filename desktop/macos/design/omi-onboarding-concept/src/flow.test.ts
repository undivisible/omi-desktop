import { expect, test } from "bun:test";
import {
  advanceShakeProgress,
  allPermissionsGranted,
  isShakeReversal,
  moveStep,
  permissions,
  steps,
  toggleLanguage,
} from "./flow";

test("onboarding navigation stays within the walkthrough", () => {
  expect(steps).toHaveLength(5);
  expect(moveStep(0, -1)).toBe(0);
  expect(moveStep(0, 1)).toBe(1);
  expect(moveStep(steps.length - 1, 1)).toBe(steps.length - 1);
});

test("permission progression waits for every required grant", () => {
  expect(allPermissionsGranted(new Set(permissions.slice(0, 3)))).toBe(false);
  expect(allPermissionsGranted(new Set(permissions))).toBe(true);
});

test("language selection stays ordered and never becomes empty", () => {
  expect(toggleLanguage(["English", "Spanish"], "French")).toEqual([
    "English",
    "Spanish",
    "French",
  ]);
  expect(toggleLanguage(["English", "Spanish"], "English")).toEqual([
    "Spanish",
  ]);
  expect(toggleLanguage(["English"], "English")).toEqual(["English"]);
});

test("cursor shake progress requires quick direction reversals and caps at its threshold", () => {
  expect(isShakeReversal(1, -1, 120, -14)).toBe(true);
  expect(isShakeReversal(1, -1, 300, -14)).toBe(false);
  expect(isShakeReversal(1, 1, 120, 14)).toBe(false);
  expect(advanceShakeProgress(92, -18)).toBe(100);
});
