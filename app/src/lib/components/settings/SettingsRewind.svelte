<script lang="ts">
  import { Select, Switch } from "kumo-svelte";
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { saveSettings, startOAuth, setLaunchAtLogin, defaultSettings, getInstalledApps } from "$lib/tauri";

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
  import { onMount } from "svelte";
  let installedApps = $state<string[]>([]);
  onMount(async () => { try { installedApps = await getInstalledApps(); } catch {} });
  function toggleExcludedApp(appName: string) {
    const cur = app.settings.excludedApps || [];
    app.settings.excludedApps = cur.includes(appName) ? cur.filter((a: string) => a !== appName) : [...cur, appName];
    debouncedSave();
  }
</script>

<div class="settings-section">

                        <div class="setting-row"><span>Screen capture</span>
                          <Switch size="sm" checked={app.settings.captureEnabled} onCheckedChange={(captureEnabled) => { app.settings.captureEnabled = captureEnabled; debouncedSave(); }} aria-label="Screen capture" />
                        </div>
                        <div class="setting-row"><span>Capture every</span>
                          <Select size="sm" value={app.settings.rewindCaptureInterval ?? 3} options={[["0.5 seconds", 0.5], ["1 second", 1], ["3 seconds", 3], ["5 seconds", 5], ["10 seconds", 10]].map(([label, value]) => ({ label: String(label), value: Number(value) }))} onValueChange={(rewindCaptureInterval) => { app.settings.rewindCaptureInterval = Number(rewindCaptureInterval); debouncedSave(); }} aria-label="Capture interval" />
                        </div>
                        <div class="setting-row"><span>Recording quality</span>
                          <Select size="sm" value={app.settings.recordingQuality || "medium"} options={["high", "medium", "low"].map((value) => ({ value, label: value }))} onValueChange={(recordingQuality) => { app.settings.recordingQuality = String(recordingQuality); debouncedSave(); }} aria-label="Recording quality" />
                        </div>
                        <div class="setting-row"><span>Audio recording</span>
                          <Switch size="sm" checked={app.settings.listeningEnabled} onCheckedChange={(listeningEnabled) => { app.settings.listeningEnabled = listeningEnabled; debouncedSave(); }} aria-label="Audio recording" />
                        </div>
                        <div class="setting-row"><span>System audio</span>
                          <Select size="sm" value={app.settings.systemAudioCaptureMode || "onlyDuringMeetings"} options={[{ value: "onlyDuringMeetings", label: "Only during meetings" }, { value: "always", label: "Always" }, { value: "never", label: "Never" }]} onValueChange={(systemAudioCaptureMode) => { app.settings.systemAudioCaptureMode = String(systemAudioCaptureMode) as "always" | "onlyDuringMeetings" | "never"; debouncedSave(); }} aria-label="System audio" />
                        </div>
                        <div class="setting-row"><span>Storage</span>
                          <span class="value">{(app.settings.rewindStorageSize || 0) > 0 ? `${(app.settings.rewindStorageSize || 0)} MB` : "No data yet"}</span>
                        </div>
                        <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
                          <span>Excluded apps</span>
                          <input type="text" class="setting-input" style="width:100%" placeholder="comma-separated bundle IDs" value={app.settings.rewindExcludedApps || ""} oninput={(e) => { app.settings.rewindExcludedApps = (e.target as HTMLInputElement).value; debouncedSave(); }} />
                        </div>
                        <div class="setting-row"><span>Auto-delete after</span>
                          <Select size="sm" value={app.settings.rewindRetentionDays ?? 30} options={[["7 days", 7], ["30 days", 30], ["90 days", 90], ["Never", 0]].map(([label, value]) => ({ label: String(label), value: Number(value) }))} onValueChange={(rewindRetentionDays) => { app.settings.rewindRetentionDays = Number(rewindRetentionDays); debouncedSave(); }} aria-label="Auto-delete after" />
                        </div>
                        <div class="setting-row"><span>Battery optimization</span>
                          <Switch size="sm" checked={app.settings.batteryOptimization ?? true} onCheckedChange={(batteryOptimization) => { app.settings.batteryOptimization = batteryOptimization; debouncedSave(); }} aria-label="Battery optimization" />
                        </div>
                        <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
                          <span>Excluded apps</span>
                          <div class="lang-chips">
                            {#each installedApps.slice(0, 40) as a (a)}
                              <button type="button" class="lang-chip" class:on={(app.settings.excludedApps || []).includes(a)} onclick={() => toggleExcludedApp(a)}>{a}</button>
                            {/each}
                          </div>
                        </div>
</div>
