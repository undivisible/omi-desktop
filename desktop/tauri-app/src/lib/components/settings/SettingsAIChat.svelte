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
  async function testFirestore(path: string) {
    try {
      const r = await invoke("firestore_get", {
        path,
        projectId: app.settings.firebaseProjectId || "based-hardware",
        authToken: app.settings.authToken || ""
      });
      showToast("Firestore OK: " + JSON.stringify(r).slice(0,200));
    } catch(e) {
      showToast("Firestore: " + (e instanceof Error ? e.message : "error"));
    }
  }
</script>

<div class="settings-section">

                        <h2>AI Chat</h2>
                        <div class="setting-row"><span>Provider mode</span>
                          <select class="setting-select" onchange={(e) => { app.settings.providerMode = (e.target as HTMLSelectElement).value; debouncedSave(); }}>
                            {#each ["manual","budget-auto"] as m (m)}
                              <option value={m} selected={(app.settings.providerMode || "manual") === m}>{m}</option>
                            {/each}
                          </select>
                        </div>
                        <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
                          <span>System prompt</span>
                          <textarea class="setting-input" style="width:100%;min-height:100px" value={app.settings.systemPrompt || ""} oninput={(e) => { app.settings.systemPrompt = (e.target as HTMLTextAreaElement).value; debouncedSave(); }} placeholder="Instructions for the AI assistant…"></textarea>
                          <p class="sub">Used for desktop AI chat.</p>
                        </div>
                        <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
                          <span>Mobile instructions</span>
                          <textarea class="setting-input" style="width:100%;min-height:100px" value={app.settings.mobileSystemPrompt || ""} oninput={(e) => { app.settings.mobileSystemPrompt = (e.target as HTMLTextAreaElement).value; debouncedSave(); }} placeholder="Instructions for mobile Omi…"></textarea>
                        </div>
                        <div class="setting-row"><span>Backend auth token</span>
                          <input type="password" class="setting-input" style="width:280px" placeholder="Firebase ID token for api.omi.me" value={app.settings.authToken || ""} oninput={(e) => { app.settings.authToken = (e.target as HTMLInputElement).value; debouncedSave(); }} />
                        </div>
                        <div class="setting-row"><span>Firebase / Firestore</span>
                          <button type="button" class="ghost sm" onclick={() => { app.settings.firebaseEnabled = !(app.settings.firebaseEnabled ?? false); app.settings.firestoreEnabled = app.settings.firebaseEnabled; debouncedSave(); }}>{app.settings.firebaseEnabled ? "On" : "Off"}</button>
                        </div>
                        <div class="setting-row"><span>Firebase project</span>
                          <input type="text" class="setting-input" style="width:220px" value={app.settings.firebaseProjectId || "based-hardware"} oninput={(e) => { app.settings.firebaseProjectId = (e.target as HTMLInputElement).value; debouncedSave(); }} />
                          <button type="button" class="ghost sm" onclick={() => void testFirestore("users")}>Test</button>
                        </div>

</div>
