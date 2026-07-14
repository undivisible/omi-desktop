<script lang="ts">
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { saveSettings, startOAuth, setLaunchAtLogin, defaultSettings, wipeTauriData } from "$lib/tauri";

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

  async function wipeData() {
    if (!window.confirm("Wipe this Tauri app's settings, credentials, memory, and Rewind data? This cannot be undone.")) return;
    try {
      await wipeTauriData();
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not wipe Tauri data");
    }
  }

  async function toggleLaunchAtLogin() {
    const enable = !app.settings.launchAtLogin;
    try {
      await setLaunchAtLogin(enable);
      app.settings.launchAtLogin = enable;
      debouncedSave();
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not update launch at login");
    }
  }
</script>

<div class="settings-section">
                        <h2>General</h2>
                        <div class="setting-row">
                          <span>Notch overlay</span>
                          <button type="button" class="toggle" class:on={app.settings.notchEnabled} onclick={() => { app.settings.notchEnabled = !app.settings.notchEnabled; debouncedSave(); }}>{app.settings.notchEnabled ? "On" : "Off"}</button>
                        </div>
                        <div class="setting-row">
                          <span>Launch at login</span>
                          <button type="button" class="toggle" class:on={app.settings.launchAtLogin} onclick={toggleLaunchAtLogin}>{app.settings.launchAtLogin ? "On" : "Off"}</button>
                        </div>
                        <button type="button" class="ghost" onclick={() => void resetSetup()}>Reset setup</button>
                        <button type="button" class="ghost" onclick={() => void wipeData()}>Wipe Tauri data</button>
</div>
