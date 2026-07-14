<script lang="ts">
  import { app, showToast } from "$lib/app.svelte";
  import { playwrightMcpExtensionUrl } from "$lib/browser-extension";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { openUrl } from "@tauri-apps/plugin-opener";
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

  async function installBrowserExtension() {
    try {
      await openUrl(playwrightMcpExtensionUrl());
      showToast("Opening the Playwright MCP Bridge listing");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not open the extension listing");
    }
  }
</script>

<div class="settings-section">

                        <h2>Advanced</h2>
                        <h3 class="h3">Assistants</h3>
                        {#each [{label:"Focus",desc:"Screen focus with glow overlay",icon:"center_focus_strong"},{label:"Task",desc:"Extract action items",icon:"checklist"},{label:"Insight",desc:"Proactive insights",icon:"lightbulb"},{label:"Memory",desc:"Build memory from conversations",icon:"psychology"}] as a}
                          <div class="setting-row">
                            <div style="display:flex;align-items:center;gap:8px"><MaterialIcon name={a.icon} size={16} /><div><div style="font-size:13px;font-weight:600">{a.label}</div><div style="font-size:11px;color:var(--text-muted)">{a.desc}</div></div></div>
                            <button type="button" class="toggle">Off</button>
                          </div>
                        {/each}
                        <h3 class="h3">Developer</h3>
                        <div class="setting-row"><span>Dev mode</span><button type="button" class="toggle">Off</button></div>
                        <div class="setting-row"><span>Browser extension</span><button type="button" class="ghost sm" onclick={() => void installBrowserExtension()}>Install</button></div>
                        <button type="button" class="ghost" onclick={() => void resetSetup()}>Reset onboarding</button>
</div>
