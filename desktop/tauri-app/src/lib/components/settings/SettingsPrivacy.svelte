<script lang="ts">
  import { Switch } from "kumo-svelte";
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { saveSettings, startOAuth, setLaunchAtLogin, defaultSettings, getPermissionStatus, requestPermissionPrompt, firestoreGet } from "$lib/tauri";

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
  import { checkScreenPermission, requestScreenPermission } from "$lib/tauri";
  async function refreshPermissions() {
    try { app.settings.permissions = await getPermissionStatus(); } catch {}
  }
  onMount(() => {
    void refreshPermissions();
    const refreshOnReturn = () => {
      if (!document.hidden) void refreshPermissions();
    };
    document.addEventListener("visibilitychange", refreshOnReturn);
    return () => document.removeEventListener("visibilitychange", refreshOnReturn);
  });
  async function grantPerm(kind: string) { try { app.settings.permissions = await requestPermissionPrompt(kind); showToast(kind + " permission requested"); } catch(e) { showToast(e instanceof Error ? e.message : "Failed"); } }
  async function requestScreenAccess() { try { await requestScreenPermission(); showToast("Screen permission requested"); } catch(e) { showToast(e instanceof Error ? e.message : "Failed"); } }
  async function testFirestore(path: string) { try { const r = await firestoreGet(path, app.settings.firebaseProjectId || ""); showToast("Firestore OK: " + JSON.stringify(r).slice(0,200)); } catch(e) { showToast("Firestore: " + (e instanceof Error ? e.message : "error")); } }
</script>

<div class="settings-section">

                        <div class="setting-row"><span>Store audio recordings</span>
                          <Switch size="sm" checked={app.settings.storeAudio ?? false} onCheckedChange={(storeAudio) => { app.settings.storeAudio = storeAudio; debouncedSave(); }} aria-label="Store audio recordings" />
                        </div>
                        <div class="setting-row"><span>Private cloud sync</span>
                          <Switch size="sm" checked={app.settings.privateCloudSync ?? false} onCheckedChange={(privateCloudSync) => { app.settings.privateCloudSync = privateCloudSync; debouncedSave(); }} aria-label="Private cloud sync" />
                        </div>
                        <div class="setting-row"><span>Cloud memory sync</span>
                          <Switch size="sm" checked={app.settings.cloudMemorySyncEnabled ?? true} onCheckedChange={(cloudMemorySyncEnabled) => { app.settings.cloudMemorySyncEnabled = cloudMemorySyncEnabled; debouncedSave(); }} aria-label="Cloud memory sync" />
                        </div>
                        <div class="setting-row"><span>Encryption</span>
                          <span class="sub">Server-side when cloud enabled</span>
                        </div>
                        <div class="setting-row"><span>Microphone</span>
                          <span class="sub">{app.settings.permissions?.microphone ? "Granted" : "Not granted"}</span>
                          {#if !app.settings.permissions?.microphone}
                            <button type="button" class="ghost sm" onclick={() => void grantPerm("microphone")}>Grant</button>
                          {/if}
                        </div>
                        {#if !app.mobile}<div class="setting-row"><span>Screen recording</span>
                          <span class="sub">{app.settings.permissions?.screen ? "Granted" : "Not granted"}</span>
                          {#if !app.settings.permissions?.screen}
                            <button type="button" class="ghost sm" onclick={() => void grantPerm("screen")}>Grant</button>
                          {/if}
                        </div>
                        <div class="setting-row"><span>Accessibility</span>
                          <span class="sub">{app.settings.permissions?.accessibility ? "Granted" : "Not granted"}</span>
                          {#if !app.settings.permissions?.accessibility}
                            <button type="button" class="ghost sm" onclick={() => void grantPerm("accessibility")}>Grant</button>
                          {/if}
                        </div>
                        <div class="setting-row"><span>Files</span>
                          <span class="sub">{app.settings.permissions?.files ? "Granted" : "Not granted"}</span>
                          {#if !app.settings.permissions?.files}
                            <button type="button" class="ghost sm" onclick={() => void grantPerm("files")}>Grant</button>
                          {/if}
                        </div>
                        {/if}
</div>
