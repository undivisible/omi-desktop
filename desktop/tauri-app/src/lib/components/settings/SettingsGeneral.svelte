<script lang="ts">
  import { Button, Switch } from "kumo-svelte";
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
                        <div class="setting-row">
                          <span>Notch overlay</span>
                          <Switch size="sm" checked={app.settings.notchEnabled} onCheckedChange={(notchEnabled) => { app.settings.notchEnabled = notchEnabled; debouncedSave(); }} aria-label="Notch overlay" />
                        </div>
                        <div class="setting-row">
                          <span>Launch at login</span>
                          <Switch size="sm" checked={app.settings.launchAtLogin} onCheckedChange={() => void toggleLaunchAtLogin()} aria-label="Launch at login" />
                        </div>
                        <Button type="button" size="sm" variant="outline" onclick={() => void resetSetup()}>Reset onboarding</Button>
                        <Button type="button" size="sm" variant="outline" onclick={() => void wipeData()}>Wipe Tauri data</Button>
</div>
