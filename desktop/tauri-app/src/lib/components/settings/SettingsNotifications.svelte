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

                        <h2>Notifications</h2>
                        <div class="setting-row"><span>Enabled</span>
                          <button type="button" class="ghost sm" onclick={() => { app.settings.notificationsEnabled = !(app.settings.notificationsEnabled ?? true); debouncedSave(); }}>{(app.settings.notificationsEnabled ?? true) ? "On" : "Off"}</button>
                        </div>
                        <div class="setting-row"><span>Frequency</span>
                          <select class="setting-select" onchange={(e) => { app.settings.notificationFrequency = (e.target as HTMLSelectElement).value; debouncedSave(); }}>
                            {#each ["realtime","hourly","daily","off"] as f}
                              <option value={f} selected={(app.settings.notificationFrequency || "daily") === f}>{f}</option>
                            {/each}
                          </select>
                        </div>
                        <div class="setting-row"><span>Focus notifications</span>
                          <button type="button" class="ghost sm" onclick={() => { app.settings.focusNotifications = !(app.settings.focusNotifications ?? true); debouncedSave(); }}>{(app.settings.focusNotifications ?? true) ? "On" : "Off"}</button>
                        </div>
                        <div class="setting-row"><span>Task notifications</span>
                          <button type="button" class="ghost sm" onclick={() => { app.settings.taskNotifications = !(app.settings.taskNotifications ?? true); debouncedSave(); }}>{(app.settings.taskNotifications ?? true) ? "On" : "Off"}</button>
                        </div>
                        <div class="setting-row"><span>Memory notifications</span>
                          <button type="button" class="ghost sm" onclick={() => { app.settings.memoryNotifications = !(app.settings.memoryNotifications ?? true); debouncedSave(); }}>{(app.settings.memoryNotifications ?? true) ? "On" : "Off"}</button>
                        </div>
                        <div class="setting-row"><span>Daily summary</span>
                          <button type="button" class="ghost sm" onclick={() => { app.settings.dailySummary = !(app.settings.dailySummary ?? false); debouncedSave(); }}>{(app.settings.dailySummary ?? false) ? "On" : "Off"}</button>
                        </div>
                        <div class="setting-row"><span>Summary time</span>
                          <input type="time" class="setting-input" value={app.settings.summaryTime || "20:00"} oninput={(e) => { app.settings.summaryTime = (e.target as HTMLInputElement).value; debouncedSave(); }} />
                        </div>
</div>
