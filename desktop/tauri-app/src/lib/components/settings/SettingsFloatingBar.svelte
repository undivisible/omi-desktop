<script lang="ts">
  import { Switch } from "kumo-svelte";
  import { app } from "$lib/app.svelte";
  import { saveSettings } from "$lib/tauri";

  function debouncedSave() {
    if (typeof window !== "undefined" && (window as any).__settingsTimer) clearTimeout((window as any).__settingsTimer);
    (window as any).__settingsTimer = setTimeout(() => saveSettings(app.settings), 300);
  }

</script>

<div class="settings-section">

                        <div class="setting-row">
                          <span>Notch overlay</span>
                          <Switch size="sm" checked={app.settings.notchEnabled} onCheckedChange={(notchEnabled) => { app.settings.notchEnabled = notchEnabled; debouncedSave(); }} aria-label="Notch overlay" />
                        </div>
                        <div class="setting-row">
                          <span>Capture</span>
                          <Switch size="sm" checked={app.settings.captureEnabled} onCheckedChange={(captureEnabled) => { app.settings.captureEnabled = captureEnabled; debouncedSave(); }} aria-label="Capture" />
                        </div>
                        <div class="setting-row">
                          <span>Listening</span>
                          <Switch size="sm" checked={app.settings.listeningEnabled} onCheckedChange={(listeningEnabled) => { app.settings.listeningEnabled = listeningEnabled; debouncedSave(); }} aria-label="Listening" />
                        </div>
                        <p class="sub">Use Cmd+Shift+N to toggle notch from anywhere.</p>
</div>
