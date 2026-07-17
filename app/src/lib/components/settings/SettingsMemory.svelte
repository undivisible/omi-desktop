<script lang="ts">
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import ViewExport from "$lib/components/ViewExport.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { defaultSettings, getMemoryPath, getScanRoots, indexFiles, indexWorkspaceEmbeddings, listAssistantResults, listAssistants, saveSettings, setScanRoots, upsertAssistant, type AssistantConfig, type AssistantResult } from "$lib/tauri";
  import { embeddingProviderConfig } from "$lib/embedding-provider";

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

  const SOUL_SECTIONS = ["Identity","Goals","Work","Preferences","Routines","Beliefs","Constraints","People","Health","Context"];
  let memoryPath = $state("");
  import { onMount } from "svelte";
  onMount(async () => { try { memoryPath = await getMemoryPath(); } catch {} });
  import { getCachedScan, scanFiles } from "$lib/tauri";
  async function forceScan() {
    app.scanning = true;
    try {
      const snap = await scanFiles();
      app.scan = snap;
      app.settings.scan = snap;
      const indexed = await indexFiles();
      showToast(`Scan complete: ${snap.file_count} files mapped · ${indexed} added to memory`);
    } catch(e) { showToast(e instanceof Error ? e.message : "Scan failed"); }
    finally { app.scanning = false; }
  }
  async function indexWorkspace() {
    const embedding = embeddingProviderConfig(app.settings, app.providerKeys);
    try {
      await indexFiles();
      const result = await indexWorkspaceEmbeddings(embedding.provider, embedding.apiKey, embedding.endpoint, embedding.model);
      showToast(result.status);
    } catch (error) { showToast(error instanceof Error ? error.message : "Indexing failed"); }
  }

  let customRoots = $state<string[]>([]);
  let newRoot = $state("");
  let assistants = $state<AssistantConfig[]>([]);
  let assistantResults = $state<AssistantResult[]>([]);
  onMount(async () => {
    try {
      if (app.settings.customScanRoots?.length) {
        customRoots = [...app.settings.customScanRoots];
      } else {
        customRoots = await getScanRoots();
      }
    } catch {}
  });
  async function loadAssistants() {
    [assistants, assistantResults] = await Promise.all([listAssistants(), listAssistantResults(5)]);
  }
  onMount(async () => { try { await loadAssistants(); } catch {} });
  async function toggleAssistant(assistant: AssistantConfig) {
    await upsertAssistant({ ...assistant, enabled: !assistant.enabled });
    await loadAssistants();
  }
  async function saveRoots() {
    try {
      await setScanRoots(customRoots);
      app.settings.customScanRoots = customRoots;
      showToast("Scan roots updated");
    } catch(e) { showToast(e instanceof Error ? e.message : "Failed"); }
  }
  function addRoot() {
    const r = newRoot.trim();
    if (!r || customRoots.includes(r)) return;
    customRoots = [...customRoots, r];
    newRoot = "";
    saveRoots();
  }
  function removeRoot(idx: number) {
    customRoots = customRoots.filter((_, i) => i !== idx);
    saveRoots();
  }
</script>

<div class="settings-section">

                        <p class="sub">Local SQLite graph + soul-style personal context (openclaw soul.md patterns).</p>
                        <div class="setting-row"><span>Database</span><span class="sub">{memoryPath || "~/.omi/memory.db"}</span></div>
                        <div class="setting-row"><span>Nodes</span><span class="sub">{app.nodes.length}</span></div>
                        <div class="setting-row"><span>Edges</span><span class="sub">{app.edges.length}</span></div>
                        <div class="setting-row"><span>Rescan workspace</span>
                          <button type="button" class="ghost sm" onclick={() => void forceScan()}>Scan now</button>
                        </div>
                        <div class="setting-row"><span>Semantic file index</span>
                          <button type="button" class="ghost sm" onclick={() => void indexWorkspace()}>Index files</button>
                        </div>
                        <div class="connect-section-label">Scan roots</div>
                        <div class="setting-row" style="flex-direction:column;align-items:stretch;gap:6px">
                          <div class="scan-roots-list">
                            {#each customRoots as root, i (root)}
                              <div class="scan-root-item">
                                <span>{root}</span>
                                <button type="button" class="ghost xs" onclick={() => removeRoot(i)}>
                                  <MaterialIcon name="close" size={12} />
                                </button>
                              </div>
                            {/each}
                          </div>
                          <form class="scan-root-add" onsubmit={(e) => { e.preventDefault(); addRoot(); }}>
                            <input type="text" bind:value={newRoot} placeholder="Add path (~/Code or /absolute/path)" aria-label="New scan root" />
                            <button type="submit" class="ghost sm"><MaterialIcon name="add" size={14} /></button>
                          </form>
                        </div>
                        <div class="setting-row"><span>Dream cycle</span>
                          <button type="button" class="ghost sm" onclick={async () => { try { const r: string = await invoke('run_dream_cycle'); showToast(r); } catch(e) { showToast(e instanceof Error ? e.message : 'Dream cycle failed'); }}}>Close stale loops</button>
                        </div>
                        <ViewExport />
                        <div class="connect-section-label">Assistants</div>
                        {#each assistants as assistant (assistant.name)}
                          <div class="setting-row"><span>{assistant.name}</span><button type="button" class="ghost sm" onclick={() => void toggleAssistant(assistant)}>{assistant.enabled ? "Enabled" : "Enable"}</button></div>
                        {:else}
                          <p class="sub">No assistants configured.</p>
                        {/each}
                        {#if assistantResults.length}
                          <div class="connect-section-label">Recent runs</div>
                          {#each assistantResults as result (result.created_at + result.assistant)}
                            <div class="setting-row assistant-result"><span>{result.assistant}</span><span class="sub">{result.error || result.output_json || "Completed"}</span></div>
                          {/each}
                        {/if}
                        <div class="connect-section-label">Personal context (soul)</div>
                        {#each SOUL_SECTIONS as sec (sec)}
                          <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:6px">
                            <span>{sec}</span>
                            <textarea class="setting-input" style="width:100%;min-height:56px" placeholder={`${sec}…`} value={app.settings.soul?.[sec] || ""} oninput={(e) => { app.settings.soul = { ...(app.settings.soul || {}), [sec]: (e.target as HTMLTextAreaElement).value }; debouncedSave(); }}></textarea>
                          </div>
                        {/each}
</div>
