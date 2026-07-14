import type { Settings } from "./tauri";

export function listeningResumeKey(settings: Settings): string {
  return settings.listeningEnabled ? settings.providerKeys?.deepgram?.key?.trim() || "" : "";
}
