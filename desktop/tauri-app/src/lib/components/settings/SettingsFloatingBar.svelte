<script lang="ts">
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { saveSettings, startOAuth, setLaunchAtLogin, defaultSettings } from "$lib/tauri";

  function debouncedSave() {
    if (typeof window !== "undefined" && (window as any).__settingsTimer) clearTimeout((window as any).__settingsTimer);
    (window as any).__settingsTimer = setTimeout(() => saveSettings(app.settings), 300);
  }

  function resetSetup() {
    app.settings = defaultSettings();
    app.onboarded = false;
    app.step = 0;
    saveSettings(app.settings);
  }
</script>

<div class="settings-section">

                        <h2>Floating Bar</h2>
                        <div class="setting-row">
                          <span>Notch overlay</span>
                          <button type="button" class="toggle" class:on={app.settings.notchEnabled} onclick={() => { app.settings.notchEnabled = !app.settings.notchEnabled; debouncedSave(); }}>{app.settings.notchEnabled ? "On" : "Off"}</button>
                        </div>
                        <div class="setting-row">
                          <span>Capture</span>
                          <button type="button" class="toggle" class:on={app.settings.captureEnabled} onclick={() => { app.settings.captureEnabled = !app.settings.captureEnabled; debouncedSave(); }}>{app.settings.captureEnabled ? "On" : "Off"}</button>
                        </div>
                        <div class="setting-row">
                          <span>Listening</span>
                          <button type="button" class="toggle" class:on={app.settings.listeningEnabled} onclick={() => { app.settings.listeningEnabled = !app.settings.listeningEnabled; debouncedSave(); }}>{app.settings.listeningEnabled ? "On" : "Off"}</button>
                        </div>
                        <p class="sub">Use Cmd+Shift+N to toggle notch from anywhere.</p>
</div>
