<script lang="ts">
  import { playwrightMcpExtensionUrl } from "$lib/browser-extension";
  import { openUrl } from "@tauri-apps/plugin-opener";
  import { showToast, app } from "$lib/app.svelte";
  import { Switch } from "kumo-svelte";
  import {
    startBrowserExtensionRelay,
    stopBrowserExtensionRelay,
    browserExtensionRelayStatus,
    saveSettings,
    computerUseDoctor,
    computerUseScreenshot,
  } from "$lib/tauri";
  import { onMount } from "svelte";

  let relayRunning = $state(false);
  let relayStarting = $state(false);
  let doctorResult = $state<null | string>(null);
  let doctorLoading = $state(false);
  let screenshotResult = $state<null | string>(null);
  let screenshotLoading = $state(false);

  function debouncedSave() {
    if (typeof window !== "undefined" && (window as any).__settingsTimer) clearTimeout((window as any).__settingsTimer);
    (window as any).__settingsTimer = setTimeout(() => saveSettings(app.settings), 300);
  }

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

  async function runDoctor() {
    doctorLoading = true;
    try {
      const result = await computerUseDoctor();
      doctorResult = JSON.stringify(result, null, 2);
    } catch (e) {
      doctorResult = e instanceof Error ? e.message : "Doctor failed";
    } finally {
      doctorLoading = false;
    }
  }

  async function takeScreenshot() {
    screenshotLoading = true;
    try {
      const result = await computerUseScreenshot("screen");
      screenshotResult = result.path;
      showToast(`Screenshot saved: ${result.path}`);
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Screenshot failed");
    } finally {
      screenshotLoading = false;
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

  <div class="setting-divider"></div>

  <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:4px">
    <div class="setting-row" style="width:100%">
      <span>
        Computer use
        <span class="text-[11px] text-[var(--text-muted)]">
          · rs_peekaboo · agent tools via rotary
        </span>
      </span>
      <Switch
        size="sm"
        checked={app.settings.computerUseEnabled ?? false}
        onCheckedChange={(computerUseEnabled) => { app.settings.computerUseEnabled = computerUseEnabled; debouncedSave(); }}
        aria-label="Computer use"
      />
    </div>
    {#if app.settings.computerUseEnabled}
      <div class="cu-actions">
        <button type="button" class="ghost sm" onclick={() => void runDoctor()} disabled={doctorLoading}>
          {doctorLoading ? "…" : "Doctor"}
        </button>
        <button type="button" class="ghost sm" onclick={() => void takeScreenshot()} disabled={screenshotLoading}>
          {screenshotLoading ? "…" : "Screenshot"}
        </button>
      </div>
      {#if doctorResult}
        <pre class="cu-output">{doctorResult}</pre>
      {/if}
      {#if screenshotResult}
        <div class="text-[11px] text-[var(--text-muted)]">Last screenshot: {screenshotResult}</div>
      {/if}
    {/if}
  </div>
</div>

<style>
  .setting-divider {
    height: 1px;
    background: var(--border-subtle);
    margin: 12px 0;
  }
  .cu-actions {
    display: flex;
    gap: 8px;
    margin-top: 4px;
  }
  .cu-output {
    font-size: 11px;
    line-height: 1.4;
    max-height: 200px;
    overflow: auto;
    background: var(--bg-active);
    border-radius: 4px;
    padding: 8px;
    margin-top: 4px;
    white-space: pre-wrap;
    word-break: break-word;
  }
</style>
