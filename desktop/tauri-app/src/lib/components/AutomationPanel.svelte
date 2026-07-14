<script lang="ts">
  import { onMount } from "svelte";
  import { app, showToast, type AppScreen } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";

  let expanded = $state(false);
  let devMode = $state(false);
  let stateJson = $state("");

  onMount(() => {
    const unlisten1 = listen("automation-navigate", (event) => {
      const screen = (event.payload as { screen?: string })?.screen;
      if (screen) app.screen = screen as typeof app.screen;
    });
    const unlisten2 = listen("automation-toast", (event) => {
      const message = (event.payload as { message?: string })?.message;
      if (message) showToast(message);
    });
    return () => {
      unlisten1.then((fn) => fn());
      unlisten2.then((fn) => fn());
    };
  });

  $effect(() => {
    invoke<string>("desktop_automation_action", { action: "state" })
      .then((s) => {
        devMode = true;
        stateJson = s;
      })
      .catch(() => {
        devMode = false;
      });
  });

  function nav(screen: AppScreen) {
    app.screen = screen;
  }

  function doToast() {
    showToast("Test toast from automation panel");
  }

  function doRefresh() {
    window.location.reload();
  }

  const screens: AppScreen[] = [
    "dashboard",
    "conversations",
    "chat",
    "memories",
    "tasks",
    "rewind",
    "focus",
    "insights",
    "context",
    "help",
    "settings",
  ];
</script>

{#if devMode}
  <div class="automation-panel" class:expanded>
    <button class="toggle" onclick={() => (expanded = !expanded)}>
      <MaterialIcon name={expanded ? "close" : "developer_mode"} size={16} />
      <span class:shown={expanded}>Automation</span>
    </button>
    {#if expanded}
      <div class="panel-body">
        <div class="section">
          <span class="label">State</span>
          <pre>{stateJson}</pre>
        </div>
        <div class="section">
          <span class="label">Navigate</span>
          <div class="grid">
            {#each screens as screen}
              <button class:active={app.screen === screen} onclick={() => nav(screen)}>{screen}</button>
            {/each}
          </div>
        </div>
        <div class="section actions">
          <button onclick={doToast}>
            <MaterialIcon name="notifications" size={14} />
            Toast
          </button>
          <button onclick={doRefresh}>
            <MaterialIcon name="refresh" size={14} />
            Refresh
          </button>
        </div>
      </div>
    {/if}
  </div>
{/if}

<style>
  .automation-panel {
    position: fixed;
    bottom: 8px;
    right: 8px;
    z-index: 100;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    border-radius: 12px;
    box-shadow: var(--shadow);
    font-size: 12px;
    max-width: 280px;
    overflow: hidden;
  }
  .toggle {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 10px;
    width: 100%;
    background: none;
    border: none;
    color: var(--text-muted);
    cursor: pointer;
    font-size: 12px;
  }
  .toggle:hover {
    color: var(--text);
  }
  .panel-body {
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-height: 60vh;
    overflow-y: auto;
  }
  .section {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .label {
    color: var(--text-muted);
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  pre {
    margin: 0;
    font-size: 11px;
    color: var(--text);
    background: var(--bg);
    padding: 4px 6px;
    border-radius: 6px;
    overflow-x: auto;
    white-space: pre-wrap;
  }
  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 4px;
  }
  .actions {
    flex-direction: row;
  }
  button {
    padding: 4px 8px;
    border-radius: 6px;
    border: 1px solid var(--border);
    background: var(--bg);
    color: var(--text);
    cursor: pointer;
    font-size: 11px;
    display: flex;
    align-items: center;
    gap: 4px;
  }
  button:hover {
    background: var(--bg-hover);
  }
  button.active {
    background: var(--accent-bg, rgba(255, 255, 255, 0.08));
    border-color: var(--accent, #888);
  }
</style>
