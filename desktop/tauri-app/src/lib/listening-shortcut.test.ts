import { expect, test } from "bun:test";
import { ownsRecordingShortcut, toggleListeningShortcut } from "./listening-shortcut";

test("only the main webview owns the global recording shortcut", () => {
  expect(ownsRecordingShortcut("main")).toBe(true);
  expect(ownsRecordingShortcut("notch")).toBe(false);
});

test("starts listening through the shared lifecycle", async () => {
  const calls: string[] = [];

  const listening = await toggleListeningShortcut({
    listening: false,
    apiKey: "key",
    startListening: async () => { calls.push("start"); },
    stopListening: async () => { calls.push("stop"); },
  });

  expect(listening).toBe(true);
  expect(JSON.stringify(calls)).toBe(JSON.stringify(["start"]));
});

test("stops an active listening lifecycle", async () => {
  const calls: string[] = [];

  const listening = await toggleListeningShortcut({
    listening: true,
    apiKey: "key",
    startListening: async () => { calls.push("start"); },
    stopListening: async () => { calls.push("stop"); },
  });

  expect(listening).toBe(false);
  expect(JSON.stringify(calls)).toBe(JSON.stringify(["stop"]));
});

test("keeps listening off when the shared lifecycle cannot start", async () => {
  const calls: string[] = [];

  let message = "";
  try {
    await toggleListeningShortcut({
      listening: false,
      apiKey: "key",
      startListening: async () => { throw new Error("offline"); },
      stopListening: async () => { calls.push("stop"); },
    });
  } catch (error) {
    message = error instanceof Error ? error.message : "";
  }
  expect(message).toBe("offline");
  expect(JSON.stringify(calls)).toBe(JSON.stringify([]));
});

test("requires a configured Deepgram key before capture starts", async () => {
  const calls: string[] = [];
  let message = "";
  try {
    await toggleListeningShortcut({
      listening: false,
      apiKey: "",
      startListening: async () => { calls.push("start"); },
      stopListening: async () => { calls.push("stop"); },
    });
  } catch (error) {
    message = error instanceof Error ? error.message : "";
  }
  expect(message).toBe("Add a Deepgram key in Settings → Providers.");
  expect(JSON.stringify(calls)).toBe("[]");
});
