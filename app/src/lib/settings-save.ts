import { saveSettings, type Settings } from "$lib/tauri";

let settingsSaveTimer: ReturnType<typeof setTimeout> | null = null;

export function debouncedSaveSettings(settings: Settings) {
  if (settingsSaveTimer !== null) clearTimeout(settingsSaveTimer);
  settingsSaveTimer = setTimeout(() => {
    void saveSettings(settings);
  }, 300);
}
