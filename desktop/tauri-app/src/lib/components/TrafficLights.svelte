<script lang="ts">
  import { onMount } from "svelte";
  import { app, restoreSidebarCollapsed, showToast, toggleSidebar } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import {
    disableNotchMode,
    enableNotchMode,
    saveSettings,
  } from "$lib/tauri";

  onMount(() => {
    restoreSidebarCollapsed();
  });

  async function win() {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    return getCurrentWindow();
  }

  async function close() {
    try {
      await (await win()).close();
    } catch {
      /* browser */
    }
  }
  async function minimize() {
    try {
      await (await win()).minimize();
    } catch {
      /* browser */
    }
  }
  async function toggleMax() {
    try {
      const w = await win();
      if (await w.isMaximized()) await w.unmaximize();
      else await w.maximize();
    } catch {
      /* browser */
    }
  }

  async function toggleNotch() {
    if (!app.onboarded) {
      showToast("Finish setup first");
      return;
    }
    try {
      if (app.settings.notchMode) {
        await disableNotchMode();
        app.settings.notchMode = false;
      } else {
        await enableNotchMode();
        app.settings.notchMode = true;
      }
      await saveSettings(app.settings);
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Notch failed");
    }
  }

  function openSettings() {
    if (!app.onboarded) {
      showToast("Finish setup first");
      return;
    }
    app.settingsSection = "profile";
    app.screen = "settings";
  }
</script>

<div class="bar" data-tauri-drag-region>
  <div class="lights">
    <button type="button" class="dot close" aria-label="Close" onclick={() => void close()}>
      <span class="glyph" aria-hidden="true">×</span>
    </button>
    <button type="button" class="dot min" aria-label="Minimize" onclick={() => void minimize()}>
      <span class="glyph" aria-hidden="true">−</span>
    </button>
    <button type="button" class="dot max" aria-label="Zoom" onclick={() => void toggleMax()}>
      <span class="glyph" aria-hidden="true">+</span>
    </button>
  </div>

  <div class="title" data-tauri-drag-region>Omi</div>
  <button
    type="button"
    class="tool collapse"
    class:active={app.sidebarCollapsed}
    title={app.sidebarCollapsed ? "Expand sidebar" : "Collapse sidebar"}
    aria-label={app.sidebarCollapsed ? "Expand sidebar" : "Collapse sidebar"}
    onclick={toggleSidebar}
  >
    <svg width="18" height="18" viewBox="0 0 18 18" fill="none" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
      <rect x="1" y="2" width="16" height="14" rx="2" stroke="currentColor" stroke-width="1.5"/>
      <line x1="6" y1="2" y2="16" x2="6" stroke="currentColor" stroke-width="1.5"/>
      <rect x="2.5" y="3.5" width="2.5" height="11" rx="0.5" fill="currentColor" class="sidebar-tab"/>
    </svg>
  </button>
  <button type="button" class="search-trigger" onclick={() => (app.globalSearchOpen = true)} aria-label="Open global search">
    <MaterialIcon name="search" size={14} />
    <span>Search…</span>
    <kbd>⌘K</kbd>
  </button>
  <div class="spacer" data-tauri-drag-region></div>

  <div class="trailing">
    <button
      type="button"
      class="tool"
      class:on={app.settings.notchMode}
      title="Notch"
      aria-label="Toggle notch"
      onclick={() => void toggleNotch()}
    >
      <MaterialIcon name="picture_in_picture_alt" size={15} />
    </button>
    <button
      type="button"
      class="tool"
      class:on={app.screen === "settings"}
      title="Settings"
      aria-label="Settings"
      onclick={openSettings}
    >
      <MaterialIcon name="settings" size={15} />
    </button>
  </div>
</div>

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
    padding: 0 12px 0 14px;
    background: var(--bg-elevated);
    border-bottom: 1px solid var(--border-subtle);
    -webkit-app-region: drag;
  }
  .lights {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .dot {
    position: relative;
    width: 12px;
    height: 12px;
    border-radius: 999px;
    border: 0;
    padding: 0;
    cursor: pointer;
    display: grid;
    place-items: center;
    -webkit-app-region: no-drag;
    transition: filter 120ms ease;
  }
  .glyph {
    font-size: 9px;
    line-height: 1;
    font-weight: 700;
    opacity: 0;
    color: rgba(0, 0, 0, 0.65);
    transform: translateY(-0.5px);
    transition: opacity 100ms ease;
    pointer-events: none;
  }
  .lights:hover .glyph {
    opacity: 1;
  }
  .close {
    background: #ff5f57;
  }
  .min {
    background: #febc2e;
  }
  .max {
    background: #28c840;
  }
  .dot:hover {
    filter: brightness(1.05);
  }
  .title {
    font-size: 12px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--text-muted);
    user-select: none;
  }
  .spacer {
    flex: 1;
    min-width: 8px;
    align-self: stretch;
  }
  .search-trigger {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-left: 12px;
    padding: 4px 10px;
    border-radius: 8px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-active);
    color: var(--text-muted);
    font-size: 12px;
    cursor: pointer;
    -webkit-app-region: no-drag;
    transition: background 140ms ease, color 140ms ease, border-color 140ms ease;
  }
  .search-trigger:hover {
    background: var(--bg-element);
    color: var(--text);
    border-color: var(--border-focus);
  }
  .search-trigger span {
    min-width: 96px;
    text-align: left;
  }
  .search-trigger kbd {
    font-family: inherit;
    font-size: 11px;
    padding: 2px 5px;
    border-radius: 4px;
    background: var(--bg-element);
    color: var(--text-muted);
  }
  .trailing {
    display: flex;
    align-items: center;
    gap: 4px;
    -webkit-app-region: no-drag;
  }
  .tool {
    -webkit-app-region: no-drag;
    width: 30px;
    height: 30px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text-muted);
    display: grid;
    place-items: center;
    cursor: pointer;
    flex-shrink: 0;
    transition:
      background 140ms ease,
      color 140ms ease;
  }
  .tool:hover,
  .tool.on {
    background: var(--bg-active);
    color: var(--text);
  }
  .tool.collapse {
    color: var(--text-soft, var(--text));
    background: var(--bg-active);
  }
  .tool.collapse:hover {
    color: var(--text);
  }
  .tool.collapse .sidebar-tab {
    transition: opacity 200ms ease, transform 200ms ease;
    transform-origin: center;
  }
  .tool.collapse.active .sidebar-tab {
    opacity: 0.35;
    transform: scaleX(0.5);
  }
</style>
