import { expect, test } from "bun:test";
import {
  canAdvanceOnboarding,
  canGoBackOnboarding,
  canPersistAiConsent,
  onboardingAcquisitionSource,
  onboardingGoalName,
  onboardingDisplayName,
  onboardingSaveError,
  desktopOnboardingSteps,
  mobileOnboardingSteps,
} from "./onboarding-flow";

test("onboarding requires a name and language before advancing", () => {
  expect(canAdvanceOnboarding(1, "   ", ["English"])).toBe(false);
  expect(canAdvanceOnboarding(1, "Ari", [])).toBe(true);
  expect(canAdvanceOnboarding(2, "Ari", [])).toBe(false);
  expect(canAdvanceOnboarding(2, "Ari", ["English"])).toBe(true);
});

test("onboarding only offers back navigation after the first step", () => {
  expect(canGoBackOnboarding(0)).toBe(false);
  expect(canGoBackOnboarding(1)).toBe(true);
});

test("onboarding goal trims input and keeps it optional", () => {
  expect(onboardingGoalName("  Ship the mobile app  ")).toBe("Ship the mobile app");
  expect(onboardingGoalName("   ")).toBe(undefined);
});

test("onboarding preserves the entered display name", () => {
  expect(onboardingDisplayName("  Max Lee Carter 祁明思  ")).toBe("Max Lee Carter 祁明思");
});

test("onboarding records only a validated acquisition source", () => {
  expect(onboardingAcquisitionSource("YouTube", "")).toBe("YouTube");
  expect(onboardingAcquisitionSource("Other", "  a friend sent it  ")).toBe("a friend sent it");
  expect(onboardingAcquisitionSource("Other", " ")).toBe(undefined);
  expect(onboardingAcquisitionSource("Unknown", "")).toBe(undefined);
});

test("onboarding requires explicit AI consent", () => {
  expect(canPersistAiConsent(false)).toBe(false);
  expect(canPersistAiConsent(true)).toBe(true);
});

test("mobile onboarding previews the graph before the goal, notification, and review steps", () => {
  expect(mobileOnboardingSteps.map((step) => step.label).slice(-4).join(",")).toBe("Graph,Goal,Notifications,Review");
});

test("desktop onboarding demonstrates the floating bar before device pairing", () => {
  const labels = desktopOnboardingSteps.map((step) => step.label);
  expect(labels.slice(5).join(",")).toBe("Floating Bar,Voice,Voice response,Voice Profile,Device");
});

test("desktop onboarding reaches Device step before completion", () => {
  const labels = desktopOnboardingSteps.map((s) => s.label);
  expect(labels.length).toBe(10);
  expect(labels[7]).toBe("Voice response");
  expect(labels[8]).toBe("Voice Profile");
  expect(labels[9]).toBe("Device");
  expect(labels[labels.length - 1]).toBe("Device");
});

test("onboarding reports a usable persistence error", () => {
  expect(onboardingSaveError(new Error("Settings unavailable"), "Could not save your answer")).toBe("Settings unavailable");
  expect(onboardingSaveError("unknown", "Could not save your answer")).toBe("Could not save your answer");
});
