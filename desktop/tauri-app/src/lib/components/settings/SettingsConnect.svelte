<script lang="ts">
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { connectAgentConnector, getAgentConnectorStatus, importAppleNotes, importCalendarEvents, importGmailAtom, importMemoryLog, scanFiles, type AgentConnectorStatus } from "$lib/tauri";

  let agentStatus = $state<AgentConnectorStatus | null>(null);
  let memorySource = $state("chatgpt");
  let memoryLog = $state("");
  const NATIVE_CONNECTORS = [
    { id: "calendar", title: "Calendar", blurb: "Events → memory", icon: "event", group: "core", action: "Import" },
    { id: "gmail", title: "Gmail", blurb: "Recent mail insights", icon: "mail", group: "core", action: "Import" },
    { id: "localFiles", title: "Local files", blurb: "Workspace index", icon: "folder", group: "core", action: "Scan" },
    { id: "appleNotes", title: "Apple Notes", blurb: "Import notes", icon: "note", group: "core", action: "Import" },
    { id: "chatgpt", title: "ChatGPT", blurb: "Import memory log", icon: "smart_toy", group: "memory", action: "Import" },
    { id: "claude", title: "Claude", blurb: "Import memory log", icon: "auto_awesome", group: "memory", action: "Import" },
    { id: "gemini", title: "Gemini", blurb: "Import memory log", icon: "spark", group: "memory", action: "Import" },
    { id: "openclaw", title: "OpenClaw", blurb: "Agent host", icon: "pets", group: "agents", action: "Connect" },
    { id: "hermes", title: "Hermes", blurb: "Agent host", icon: "bolt", group: "agents", action: "Connect" },
  ];
  async function runConnector(id: string) {
    if (id === "localFiles") { try { const scan = await scanFiles(); app.scan = scan; showToast(`${scan.file_count} files indexed`); } catch (e) { showToast(e instanceof Error ? e.message : "Scan failed"); } return; }
    if (id === "appleNotes") { try { const r = await importAppleNotes(); showToast(r.message); } catch(e) { showToast(e instanceof Error ? e.message : "Import failed"); } return; }
    if (id === "calendar") { try { const r = await importCalendarEvents(); showToast(r.message); } catch(e) { showToast(e instanceof Error ? e.message : "Import failed"); } return; }
    if (id === "gmail") { try { const r = await importGmailAtom(); showToast(r.message); } catch(e) { showToast(e instanceof Error ? e.message : "Import failed"); } return; }
    showToast("Select a supported import below.");
  }
  async function importLog() {
    if (!memoryLog.trim()) return;
    try { const result = await importMemoryLog(memorySource, memoryLog); memoryLog = ""; showToast(result.message); }
    catch (error) { showToast(error instanceof Error ? error.message : "Import failed"); }
  }
</script>

<div class="settings-section">

                        <h2>Connect data</h2>
                        <p class="sub">Parity with native ConnectorBrand import sources. Local actions run here; cloud OAuth bridges next.</p>
                        <div class="setting-row">
                          <span>Pi / OpenClaw / Hermes</span>
                          <span class="sub">{agentStatus?.message || "not checked"}</span>
                          <button type="button" class="ghost sm" onclick={async () => { agentStatus = await getAgentConnectorStatus(); showToast(agentStatus.message); }}>Check</button>
                          <button type="button" class="ghost sm" onclick={async () => { agentStatus = await connectAgentConnector("all"); showToast(agentStatus.message); }}>Connect all</button>
                        </div>
                        <div class="connect-section-label">Core context</div>
                        <div class="connect-list">
                          {#each NATIVE_CONNECTORS.filter((c) => c.group === "core") as c (c.id)}
                            <div class="connect-row">
                              <div class="connect-left">
                                <MaterialIcon name={c.icon} size={18} />
                                <div>
                                  <div class="connect-title">{c.title}</div>
                                  <div class="connect-blurb">{c.blurb}</div>
                                </div>
                              </div>
                              <button type="button" class="ghost sm" onclick={() => void runConnector(c.id)}>
                                {c.id === "localFiles" && app.scan?.file_count ? "Rescan" : c.action}
                              </button>
                            </div>
                          {/each}
                        </div>
                        <div class="connect-section-label">Memory import</div>
                        <div class="setting-row" style="flex-direction:column;align-items:stretch;gap:6px">
                          <div style="display:flex;gap:6px"><select class="setting-select" bind:value={memorySource}><option value="chatgpt">ChatGPT</option><option value="claude">Claude</option><option value="gemini">Gemini</option></select><button type="button" class="ghost sm" onclick={() => void importLog()}>Import log</button></div>
                          <textarea class="setting-input" bind:value={memoryLog} placeholder="Paste an exported memory log" style="min-height:72px"></textarea>
                        </div>
                        <div class="connect-list">
                          {#each NATIVE_CONNECTORS.filter((c) => c.group === "memory") as c (c.id)}
                            <div class="connect-row">
                              <div class="connect-left">
                                <MaterialIcon name={c.icon} size={18} />
                                <div>
                                  <div class="connect-title">{c.title}</div>
                                  <div class="connect-blurb">{c.blurb}</div>
                                </div>
                              </div>
                              <button type="button" class="ghost sm" onclick={() => void runConnector(c.id)}>{c.action}</button>
                            </div>
                          {/each}
                        </div>
                        <div class="connect-list">
                          {#each NATIVE_CONNECTORS.filter((c) => c.group === "agents") as c (c.id)}
                            <div class="connect-row">
                              <div class="connect-left">
                                <MaterialIcon name={c.icon} size={18} />
                                <div>
                                  <div class="connect-title">{c.title}</div>
                                  <div class="connect-blurb">{c.blurb}</div>
                                </div>
                              </div>
                              <button type="button" class="ghost sm" onclick={() => void runConnector(c.id)}>{c.action}</button>
                            </div>
                          {/each}
                        </div>
</div>
