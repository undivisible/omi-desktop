<script lang="ts">
  import { Input, Select, Switch, Textarea } from "kumo-svelte";
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { saveSettings, startOAuth, setLaunchAtLogin, defaultSettings, setFirebaseProjectId } from "$lib/tauri";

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
        projectId: app.settings.firebaseProjectId || "",
        authToken: app.settings.authToken || ""
      });
      showToast("Firestore OK: " + JSON.stringify(r).slice(0,200));
    } catch(e) {
      showToast("Firestore: " + (e instanceof Error ? e.message : "error"));
    }
  }
  async function saveFirebaseProjectId() {
    try {
      await setFirebaseProjectId(app.settings.firebaseProjectId || "");
      debouncedSave();
    } catch(e) {
      showToast("Firebase project: " + (e instanceof Error ? e.message : "error"));
    }
  }
</script>

<div class="settings-section">

                        <div class="setting-row"><span>Agent engine</span>
                          <Select size="sm" value={app.settings.engine || "direct"} options={[{ value: "direct", label: "Direct (BYOK)" }, { value: "rotary", label: "Rotary (rx4 agent loop)" }]} onValueChange={(engine) => { app.settings.engine = String(engine) as "direct" | "rotary"; debouncedSave(); }} aria-label="Agent engine" />
                        </div>
                        {#if app.settings.engine === "rotary"}
                          <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:4px">
                            <div class="setting-row" style="width:100%">
                              <span>
                                Computer use scope
                                <span class="text-[11px] text-[var(--text-muted)]">
                                  · rs_peekaboo cu_* tools
                                </span>
                              </span>
                              <Switch size="sm" checked={app.settings.computerUseEnabled ?? false} onCheckedChange={(computerUseEnabled) => { app.settings.computerUseEnabled = computerUseEnabled; debouncedSave(); }} aria-label="Computer use scope" />
                            </div>
                            <p class="sub">When enabled, the rotary agent gets screen capture, click, type, scroll, and clipboard tools. Requires screen recording permission.</p>
                          </div>
                        {/if}
                        <div class="setting-row"><span>Provider mode</span>
                          <Select size="sm" value={app.settings.providerMode || "manual"} options={["manual", "budget-auto"].map((value) => ({ value, label: value }))} onValueChange={(providerMode) => { app.settings.providerMode = String(providerMode); debouncedSave(); }} aria-label="Provider mode" />
                        </div>
                        <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
                          <span>System prompt</span>
                          <Textarea class="setting-input" style="width:100%;min-height:100px" value={app.settings.systemPrompt || ""} onValueChange={(systemPrompt) => { app.settings.systemPrompt = systemPrompt; debouncedSave(); }} placeholder="Instructions for the AI assistant…" />
                          <p class="sub">Used for desktop AI chat.</p>
                        </div>
                        <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
                          <span>Mobile instructions</span>
                          <Textarea class="setting-input" style="width:100%;min-height:100px" value={app.settings.mobileSystemPrompt || ""} onValueChange={(mobileSystemPrompt) => { app.settings.mobileSystemPrompt = mobileSystemPrompt; debouncedSave(); }} placeholder="Instructions for mobile Omi…" />
                        </div>
                        <div class="setting-row"><span>Backend auth token</span>
                          <Input type="password" class="setting-input" style="width:280px" placeholder="Firebase ID token for api.omi.me" value={app.settings.authToken || ""} onValueChange={(authToken) => { app.settings.authToken = authToken; debouncedSave(); }} />
                        </div>
                        <div class="setting-row"><span>Firebase / Firestore</span>
                          <Switch size="sm" checked={app.settings.firebaseEnabled ?? false} onCheckedChange={(firebaseEnabled) => { app.settings.firebaseEnabled = firebaseEnabled; app.settings.firestoreEnabled = firebaseEnabled; debouncedSave(); }} aria-label="Firebase and Firestore" />
                        </div>
                        <div class="setting-row"><span>Firebase project</span>
                          <input type="text" class="setting-input" style="width:220px" placeholder="your-firebase-project-id" value={app.settings.firebaseProjectId || ""} oninput={(e) => { app.settings.firebaseProjectId = (e.target as HTMLInputElement).value; void saveFirebaseProjectId(); }} />
                          <button type="button" class="ghost sm" onclick={() => void testFirestore("users")}>Test</button>
                        </div>

</div>
