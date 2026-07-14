<script lang="ts">
  import { showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { playwrightMcpExtensionUrl } from "$lib/browser-extension";

  const chromiumExt = { extensionUrl: playwrightMcpExtensionUrl(), checkPort: 32000 };
  const BROWSERS = [
    { id: "chrome", name: "Chrome", icon: "language", ...chromiumExt },
    { id: "brave", name: "Brave", icon: "shield", ...chromiumExt },
    { id: "edge", name: "Edge", icon: "explore", ...chromiumExt },
    { id: "safari", name: "Safari", icon: "safari", extensionUrl: null, checkPort: 32000 },
    { id: "firefox", name: "Firefox", icon: "firefox", extensionUrl: "https://addons.mozilla.org/en-US/firefox/addon/playwright-mcp-bridge/", checkPort: 32000 },
  ];

  let checking = $state(false);
  let connected = $state(false);
  let lastError = $state<string | null>(null);

  async function checkConnection() {
    checking = true;
    connected = false;
    lastError = null;
    try {
      const r = await fetch("http://localhost:32000/", { signal: AbortSignal.timeout(3000) });
      if (r.ok) {
        connected = true;
        showToast("Browser extension connected");
      } else {
        lastError = `Extension responded with status ${r.status}`;
        showToast(lastError);
      }
    } catch (e) {
      lastError = "Could not reach the extension. Make sure your browser is open and the extension is installed.";
      showToast(lastError);
    } finally {
      checking = false;
    }
  }

  function openUrl(url: string) {
    window.open(url, "_blank");
  }
</script>

<div class="settings-section">
  <h2>Browser extension</h2>
  <p class="sub">
    Connect the Playwright MCP Bridge extension to let the AI use your signed-in browser session — search the web, fill forms, and interact with sites on your behalf.
  </p>

  <div class="setting-row">
    <span>Status</span>
    {#if checking}
      <span class="sub">Checking…</span>
    {:else if connected}
      <span style="color:var(--success)">Connected</span>
    {:else if lastError}
      <span class="sub">Not connected</span>
    {:else}
      <span class="sub">Not checked</span>
    {/if}
    <button type="button" class="ghost sm" onclick={checkConnection} disabled={checking}>
      {checking ? "Checking…" : "Check connection"}
    </button>
  </div>

  {#if lastError}
    <div class="error-banner">{lastError}</div>
  {/if}

  <div class="connect-section-label">Setup instructions</div>
  <p class="sub" style="margin-top:2px">
    Install the Playwright MCP Bridge extension in your browser, then paste the auth token below.
  </p>

  <div class="connect-list">
    {#each BROWSERS as browser (browser.id)}
      <div class="connect-row">
        <div class="connect-left">
          <MaterialIcon name={browser.icon} size={18} />
          <div>
            <div class="connect-title">{browser.name}</div>
            <div class="connect-blurb">
              {browser.extensionUrl ? "Install from store" : "Safari requires manual extension setup"}
            </div>
          </div>
        </div>
        {#if browser.extensionUrl}
          <button type="button" class="ghost sm" onclick={() => openUrl(browser.extensionUrl!)}>
            Install
          </button>
        {:else}
          <span class="sub">Manual setup</span>
        {/if}
      </div>
    {/each}
  </div>

  <div class="connect-section-label" style="margin-top:16px">How it works</div>
  <div class="connect-list">
    <div class="connect-row">
      <div class="connect-left">
        <MaterialIcon name="extension" size={18} />
        <div>
          <div class="connect-title">Playwright MCP Bridge</div>
          <div class="connect-blurb">Runs a local server on port 32000 to relay browser commands</div>
        </div>
      </div>
    </div>
    <div class="connect-row">
      <div class="connect-left">
        <MaterialIcon name="security" size={18} />
        <div>
          <div class="connect-title">Auth token</div>
          <div class="connect-blurb">Secure one-time token copied from the extension settings page</div>
        </div>
      </div>
    </div>
    <div class="connect-row">
      <div class="connect-left">
        <MaterialIcon name="bolt" size={18} />
        <div>
          <div class="connect-title">No popups</div>
          <div class="connect-blurb">Once connected, the AI can browse without Allow/Reject interruptions</div>
        </div>
      </div>
    </div>
  </div>
</div>

<style>
  .settings-section {
    max-width: 600px;
  }
  .error-banner {
    margin-top: 10px;
    padding: 8px 12px;
    border-radius: 4px;
    background: rgba(255, 95, 87, 0.1);
    border: 1px solid rgba(255, 95, 87, 0.25);
    color: var(--text-soft);
    font-size: 12px;
  }
</style>
