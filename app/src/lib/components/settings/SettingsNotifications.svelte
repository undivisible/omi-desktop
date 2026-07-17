<script lang="ts">
  import { Select, Switch } from "kumo-svelte";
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

                        <div class="setting-row"><span>Enabled</span>
                          <Switch size="sm" checked={app.settings.notificationsEnabled ?? true} onCheckedChange={(notificationsEnabled) => { app.settings.notificationsEnabled = notificationsEnabled; debouncedSave(); }} aria-label="Notifications enabled" />
                        </div>
                        <div class="setting-row"><span>Frequency</span>
                          <Select size="sm" value={app.settings.notificationFrequency || "daily"} options={["realtime", "hourly", "daily", "off"].map((value) => ({ value, label: value }))} onValueChange={(notificationFrequency) => { app.settings.notificationFrequency = String(notificationFrequency); debouncedSave(); }} aria-label="Notification frequency" />
                        </div>
                        <div class="setting-row"><span>Focus notifications</span>
                          <Switch size="sm" checked={app.settings.focusNotifications ?? true} onCheckedChange={(focusNotifications) => { app.settings.focusNotifications = focusNotifications; debouncedSave(); }} aria-label="Focus notifications" />
                        </div>
                        <div class="setting-row"><span>Task notifications</span>
                          <Switch size="sm" checked={app.settings.taskNotifications ?? true} onCheckedChange={(taskNotifications) => { app.settings.taskNotifications = taskNotifications; debouncedSave(); }} aria-label="Task notifications" />
                        </div>
                        <div class="setting-row"><span>Memory notifications</span>
                          <Switch size="sm" checked={app.settings.memoryNotifications ?? true} onCheckedChange={(memoryNotifications) => { app.settings.memoryNotifications = memoryNotifications; debouncedSave(); }} aria-label="Memory notifications" />
                        </div>
                        <div class="setting-row"><span>Daily summary</span>
                          <Switch size="sm" checked={app.settings.dailySummary ?? false} onCheckedChange={(dailySummary) => { app.settings.dailySummary = dailySummary; debouncedSave(); }} aria-label="Daily summary" />
                        </div>
                        <div class="setting-row"><span>Summary time</span>
                          <input type="time" class="setting-input" value={app.settings.summaryTime || "20:00"} oninput={(e) => { app.settings.summaryTime = (e.target as HTMLInputElement).value; debouncedSave(); }} />
                        </div>
</div>
