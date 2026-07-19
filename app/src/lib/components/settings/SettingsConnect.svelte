<script lang="ts">
  import { Select, Textarea } from "kumo-svelte";
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { importAppleNotes, importCalendarEvents, importGmailAtom, importMemoryLog, indexFiles, scanFiles } from "$lib/tauri";
  import { confirm } from "@tauri-apps/plugin-dialog";
  let memorySource = $state("chatgpt");
  let memoryLog = $state("");
  const NATIVE_CONNECTORS = [
    { id: "calendar", title: "Calendar", blurb: "Events → memory", icon: "event", group: "core", action: "Import" },
    { id: "gmail", title: "Gmail", blurb: "Recent mail insights", icon: "mail", group: "core", action: "Import" },
    { id: "localFiles", title: "Local files", blurb: "Workspace index", icon: "folder", group: "core", action: "Scan" },
    { id: "appleNotes", title: "Apple Notes", blurb: "Import notes", icon: "note", group: "core", action: "Import" },
  ];
  async function runConnector(id: string) {
    if (id === "localFiles") { try { const scan = await scanFiles(); const indexed = await indexFiles(); app.scan = scan; showToast(`${scan.file_count} files mapped · ${indexed} added to memory`); } catch (e) { showToast(e instanceof Error ? e.message : "Scan failed"); } return; }
    if (id === "appleNotes") { try { const r = await importAppleNotes(); showToast(r.message); } catch(e) { showToast(e instanceof Error ? e.message : "Import failed"); } return; }
    if (id === "calendar") { try { const r = await importCalendarEvents(); showToast(r.message); } catch(e) { showToast(e instanceof Error ? e.message : "Import failed"); } return; }
    if (id === "gmail") {
      const confirmed = await confirm(
        "Omi can read cookies from Chrome, Brave, Edge, or Chromium to import recent Gmail messages without signing in. This accesses browser cookie stores and decrypts them using the system keychain. Allow this one-time access?",
        { title: "Allow browser cookie access", kind: "warning" },
      );
      if (!confirmed) { showToast("Gmail import cancelled"); return; }
      try { const r = await importGmailAtom(50, true); showToast(r.message); } catch(e) { showToast(e instanceof Error ? e.message : "Import failed"); } return;
    }
    showToast("Select a supported import below.");
  }
  async function importLog() {
    if (!memoryLog.trim()) return;
    try { const result = await importMemoryLog(memorySource, memoryLog); memoryLog = ""; showToast(result.message); }
    catch (error) { showToast(error instanceof Error ? error.message : "Import failed"); }
  }
</script>

<div class="settings-section">

                        <p class="sub">Import context and memory from this Mac.</p>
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
                          <div style="display:flex;gap:6px;align-items:center"><Select size="sm" style="width:140px" bind:value={memorySource} options={[{ value: "chatgpt", label: "ChatGPT" }, { value: "claude", label: "Claude" }, { value: "gemini", label: "Gemini" }]} aria-label="Memory import source" /><button type="button" class="ghost sm" style="white-space:nowrap" onclick={() => void importLog()}>Import log</button></div>
                          <Textarea class="setting-input" bind:value={memoryLog} placeholder="Paste an exported memory log" style="min-height:72px" />
                        </div>
</div>
