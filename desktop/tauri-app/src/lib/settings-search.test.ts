import { expect, test } from "bun:test";
import { fuzzyIncludes } from "./settings-search";

test("matches settings labels by ordered characters", () => {
  expect(fuzzyIncludes("AI Chat", "aic")).toBe(true);
  expect(fuzzyIncludes("Connect data", "ctd")).toBe(true);
  expect(fuzzyIncludes("Notifications", "nope")).toBe(false);
  expect(fuzzyIncludes("General", "")).toBe(true);
});
