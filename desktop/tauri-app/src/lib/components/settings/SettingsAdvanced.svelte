<script lang="ts">
  import { playwrightMcpExtensionUrl } from "$lib/browser-extension";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { showToast } from "$lib/app.svelte";
  import { startBrowserExtensionRelay, stopBrowserExtensionRelay, browserExtensionRelayStatus } from "$lib/tauri";
  import { onMount } from "svelte";

  let relayRunning = $state(false);
  let relayStarting = $state(false);

  async function refreshStatus() {
    try {
      relayRunning = await browserExtensionRelayStatus();
    } catch {
      relayRunning = false;
    }
  }

  onMount(() => {
    void refreshStatus();
  });

  async function installBrowserExtension() {
    try {
      await openUrl(playwrightMcpExtensionUrl());
      showToast("Opening the Playwright MCP Bridge listing");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not open the extension listing");
    }
  }

  async function toggleRelay() {
    relayStarting = true;
    try {
      if (relayRunning) {
        await stopBrowserExtensionRelay();
        relayRunning = false;
        showToast("Browser extension relay stopped");
      } else {
        await startBrowserExtensionRelay();
        relayRunning = true;
        showToast("Browser extension relay started — open the extension popup in Chrome to connect a tab");
      }
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Relay toggle failed");
    } finally {
      relayStarting = false;
    }
  }
</script>

<div class="settings-section">
  <div class="setting-row">
    <span>Browser extension</span>
    <button type="button" class="ghost sm" onclick={() => void installBrowserExtension()}>Install</button>
  </div>
  <div class="setting-row">
    <span>
      Extension relay
      <span class="text-[11px] text-[var(--text-muted)]">
        {relayRunning ? "· connected" : "· not running"}
      </span>
    </span>
    <button
      type="button"
      class="ghost sm"
      onclick={() => void toggleRelay()}
      disabled={relayStarting}
    >
      {relayStarting ? "…" : relayRunning ? "Stop" : "Start"}
    </button>
  </div>
</div>
