<script lang="ts">
  import { playwrightMcpExtensionUrl } from "$lib/browser-extension";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { showToast } from "$lib/app.svelte";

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

                        <div class="setting-row"><span>Browser extension</span><button type="button" class="ghost sm" onclick={() => void installBrowserExtension()}>Install</button></div>
</div>
