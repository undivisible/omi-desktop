export async function toggleListeningShortcut({
  listening,
  apiKey,
  startListening,
  stopListening,
}: {
  listening: boolean;
  apiKey: string;
  startListening: () => Promise<void>;
  stopListening: () => Promise<void>;
}): Promise<boolean> {
  if (listening) {
    await stopListening();
    return false;
  }
  if (!apiKey) throw new Error("Add a Deepgram key in Settings → Providers.");
  await startListening();
  return true;
}

export function ownsRecordingShortcut(windowLabel: string): boolean {
  return windowLabel !== "notch";
}
