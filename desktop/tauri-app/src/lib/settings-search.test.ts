import { expect, test } from "bun:test";
import { fuzzyIncludes } from "./settings-search";
import { searchSettings } from "./settings-index";

test("matches settings labels by ordered characters", () => {
  expect(fuzzyIncludes("AI Chat", "aic")).toBe(true);
  expect(fuzzyIncludes("Connect data", "ctd")).toBe(true);
  expect(fuzzyIncludes("Notifications", "nope")).toBe(false);
  expect(fuzzyIncludes("General", "")).toBe(true);
});

test("fuzzyIncludes matches whole words and substrings before subsequence", () => {
  expect(fuzzyIncludes("Providers", "provider")).toBe(true);
  expect(fuzzyIncludes("API keys", "api key")).toBe(true);
  expect(fuzzyIncludes("Transcription", "trans")).toBe(true);
});

test("searching 'openai' returns the providers section", () => {
  const results = searchSettings("openai");
  expect(results.length > 0).toBe(true);
  expect(results.every((item) => item.sectionId === "providers")).toBe(true);
});

test("searching 'api key' returns the providers section", () => {
  const results = searchSettings("api key");
  expect(results.length > 0).toBe(true);
  expect(results.every((item) => item.sectionId === "providers")).toBe(true);
});

test("searching 'whisper' returns the transcription section", () => {
  const results = searchSettings("whisper");
  expect(results.length > 0).toBe(true);
  expect(results.every((item) => item.sectionId === "transcription")).toBe(true);
});

test("searching 'model' returns the providers and aiChat sections", () => {
  const results = searchSettings("model");
  const sectionIds = new Set(results.map((item) => item.sectionId));
  expect(sectionIds.has("providers")).toBe(true);
  expect(sectionIds.has("aiChat")).toBe(true);
});

test("searching 'notch' returns the general and floatingBar sections", () => {
  const results = searchSettings("notch");
  const sectionIds = new Set(results.map((item) => item.sectionId));
  expect(sectionIds.has("general")).toBe(true);
  expect(sectionIds.has("floatingBar")).toBe(true);
});
