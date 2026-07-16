<script lang="ts">
  import { Input, Select, Switch, Textarea } from "kumo-svelte";
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { saveSettings, startOAuth, setLaunchAtLogin, defaultSettings, setFirebaseProjectId } from "$lib/tauri";
  import { connectedProviders } from "$lib/provider-models";
  import { modelTierNames } from "$lib/provider-model-tiers";

  const providers = $derived(connectedProviders(app.settings, app.providerKeys));
  const tierOptions = modelTierNames.map((value) => ({ value, label: value }));
  const modelTasks = [
    ["chat", "Chat"],
    ["notes", "Notes"],
    ["conversations", "Conversation hints"],
    ["memory", "Memory"],
    ["insights", "Insights"],
  ] as const;

  function debouncedSave() {
    if (typeof window !== "undefined" && (window as any).__settingsTimer) clearTimeout((window as any).__settingsTimer);
    (window as any).__settingsTimer = setTimeout(() => saveSettings(app.settings), 300);
  }

  function setModelTier(provider: string, value: string) {
    const tier = modelTierNames[Number(value)] || "balanced";
    app.settings.modelTiers = { ...app.settings.modelTiers, [provider]: tier };
    debouncedSave();
  }

  function setTaskModelTier(task: string, tier: string) {
    app.settings.taskModelTiers = { ...app.settings.taskModelTiers, [task]: tier as (typeof modelTierNames)[number] };
    debouncedSave();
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
                        <div class="setting-row model-tiers">
                          <div>
                            <span>Model preference</span>
                            <p class="sub">Choose the default trade-off for each provider.</p>
                          </div>
                          {#if providers.length}
                            <div class="tier-list">
                              {#each providers as provider (provider)}
                                {@const tier = app.settings.modelTiers?.[provider] || "balanced"}
                                <label class="tier-row">
                                  <span class="capitalize">{provider}</span>
                                  <input type="range" min="0" max="3" step="1" value={modelTierNames.indexOf(tier)} oninput={(event) => setModelTier(provider, event.currentTarget.value)} aria-label={`${provider} model preference`} aria-valuetext={tier} />
                                  <span class="tier-value">{tier}</span>
                                </label>
                              {/each}
                              <div class="tier-labels" aria-hidden="true"><span>Fastest</span><span>Balanced</span><span>Smartest</span><span>Cheapest</span></div>
                            </div>
                          {:else}
                            <span class="sub">Connect a provider to set its preference.</span>
                          {/if}
                        </div>
                        <div class="setting-row model-tiers">
                          <div>
                            <span>Task preferences</span>
                            <p class="sub">Choose the default model trade-off for each kind of work.</p>
                          </div>
                          <div class="task-tier-list">
                            {#each modelTasks as [task, label] (task)}
                              <div class="task-tier-row"><span>{label}</span><Select size="sm" value={app.settings.taskModelTiers?.[task] || "balanced"} options={tierOptions} onValueChange={(tier) => setTaskModelTier(task, String(tier))} aria-label={`${label} model preference`} /></div>
                            {/each}
                          </div>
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

<style>
  .model-tiers { align-items: flex-start; }
  .tier-list { width: min(360px, 100%); display: grid; gap: 8px; }
  .tier-row { display: grid; grid-template-columns: 72px minmax(0, 1fr) 64px; align-items: center; gap: 10px; font-size: 13px; }
  .tier-row input { width: 100%; accent-color: var(--accent); }
  .tier-value { color: var(--text-muted); text-transform: capitalize; text-align: right; }
  .tier-labels { display: grid; grid-template-columns: repeat(4, 1fr); color: var(--text-muted); font-size: 10px; text-align: center; }
  .task-tier-list { width: min(360px, 100%); display: grid; gap: 6px; }
  .task-tier-row { display: flex; align-items: center; justify-content: space-between; gap: 16px; font-size: 13px; }
</style>
