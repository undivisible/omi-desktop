import { expect, test } from "bun:test";
import { defaultSettings } from "./tauri";
import { listeningResumeKey } from "./listening-resume";

test("resumes listening only when the saved opt-in has a Deepgram key", () => {
  const settings = defaultSettings();
  settings.listeningEnabled = true;
  settings.providerKeys = { deepgram: { key: " token " } };
  expect(listeningResumeKey(settings)).toBe("token");
});

test("does not resume listening without saved consent", () => {
  const settings = defaultSettings();
  settings.providerKeys = { deepgram: { key: "token" } };
  expect(listeningResumeKey(settings)).toBe("");
});
