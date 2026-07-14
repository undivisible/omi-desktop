<script lang="ts">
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

                        <h2>Rewind</h2>
                        <div class="setting-row"><span>Screen capture</span>
                          <button type="button" class="ghost sm" onclick={() => { app.settings.captureEnabled = !app.settings.captureEnabled; debouncedSave(); }}>{app.settings.captureEnabled ? "On" : "Off"}</button>
                        </div>
                        <div class="setting-row"><span>Capture every</span>
                          <select class="setting-select" onchange={(e) => { app.settings.rewindCaptureInterval = parseFloat((e.target as HTMLSelectElement).value); debouncedSave(); }}>
                            {#each [["0.5 seconds",0.5],["1 second",1],["3 seconds",3],["5 seconds",5],["10 seconds",10]] as [label,val] (val)}
                              <option value={val} selected={(app.settings.rewindCaptureInterval ?? 3) === val}>{label}</option>
                            {/each}
                          </select>
                        </div>
                        <div class="setting-row"><span>Recording quality</span>
                          <select class="setting-select" onchange={(e) => { app.settings.recordingQuality = (e.target as HTMLSelectElement).value; debouncedSave(); }}>
                            {#each ["high","medium","low"] as q}
                              <option value={q} selected={(app.settings.recordingQuality || "medium") === q}>{q}</option>
                            {/each}
                          </select>
                        </div>
                        <div class="setting-row"><span>Audio recording</span>
                          <button type="button" class="ghost sm" onclick={() => { app.settings.listeningEnabled = !app.settings.listeningEnabled; debouncedSave(); }}>{app.settings.listeningEnabled ? "On" : "Off"}</button>
                        </div>
                        <div class="setting-row"><span>System audio</span>
                          <select class="setting-select" onchange={(e) => { app.settings.systemAudioCaptureMode = (e.target as HTMLSelectElement).value as "always" | "onlyDuringMeetings" | "never"; debouncedSave(); }}>
                            <option value="onlyDuringMeetings" selected={(app.settings.systemAudioCaptureMode || "onlyDuringMeetings") === "onlyDuringMeetings"}>Only during meetings</option>
                            <option value="always" selected={app.settings.systemAudioCaptureMode === "always"}>Always</option>
                            <option value="never" selected={app.settings.systemAudioCaptureMode === "never"}>Never</option>
                          </select>
                        </div>
                        <div class="setting-row"><span>Storage</span>
                          <span class="value">{(app.settings.rewindStorageSize || 0) > 0 ? `${(app.settings.rewindStorageSize || 0)} MB` : "No data yet"}</span>
                        </div>
                        <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
                          <span>Excluded apps</span>
                          <input type="text" class="setting-input" style="width:100%" placeholder="comma-separated bundle IDs" value={app.settings.rewindExcludedApps || ""} oninput={(e) => { app.settings.rewindExcludedApps = (e.target as HTMLInputElement).value; debouncedSave(); }} />
                        </div>
                        <div class="setting-row"><span>Auto-delete after</span>
                          <select class="setting-select" onchange={(e) => { app.settings.rewindRetentionDays = parseInt((e.target as HTMLSelectElement).value); debouncedSave(); }}>
                            {#each [["7 days",7],["30 days",30],["90 days",90],["Never",0]] as [label,val]}
                              <option value={val} selected={(app.settings.rewindRetentionDays ?? 30) === val}>{label}</option>
                            {/each}
                          </select>
                        </div>
                        <div class="setting-row"><span>Battery optimization</span>
                          <button type="button" class="ghost sm" onclick={() => { app.settings.batteryOptimization = !(app.settings.batteryOptimization ?? true); debouncedSave(); }}>{(app.settings.batteryOptimization ?? true) ? "On" : "Off"}</button>
                        </div>
                        <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
                          <span>Excluded apps</span>
                          <div class="lang-chips">
                            {#each installedApps.slice(0, 40) as a}
                              <button type="button" class="lang-chip" class:on={(app.settings.excludedApps || []).includes(a)} onclick={() => toggleExcludedApp(a)}>{a}</button>
                            {/each}
                          </div>
                        </div>
</div>
