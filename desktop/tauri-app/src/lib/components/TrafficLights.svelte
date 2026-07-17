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

<div class="flex items-center gap-3 min-h-[44px] px-3 pl-3.5 bg-bg-elevated border-b border-border-subtle" style="-webkit-app-region: drag" data-tauri-drag-region>
  <div class="flex items-center gap-2">
    <button type="button" class="relative w-3 h-3 rounded-full border-0 p-0 cursor-pointer grid place-items-center transition-[filter] duration-100 bg-[#ff5f57] hover:brightness-105" style="-webkit-app-region: no-drag" aria-label="Close" onclick={() => void close()}>
      <span class="text-[9px] font-bold opacity-0 text-black/65 pointer-events-none group-hover:opacity-100 transition-opacity" aria-hidden="true">×</span>
    </button>
    <button type="button" class="relative w-3 h-3 rounded-full border-0 p-0 cursor-pointer grid place-items-center transition-[filter] duration-100 bg-[#febc2e] hover:brightness-105" style="-webkit-app-region: no-drag" aria-label="Minimize" onclick={() => void minimize()}>
      <span class="text-[9px] font-bold opacity-0 text-black/65 pointer-events-none transition-opacity" aria-hidden="true">−</span>
    </button>
    <button type="button" class="relative w-3 h-3 rounded-full border-0 p-0 cursor-pointer grid place-items-center transition-[filter] duration-100 bg-[#28c840] hover:brightness-105" style="-webkit-app-region: no-drag" aria-label="Zoom" onclick={() => void toggleMax()}>
      <span class="text-[9px] font-bold opacity-0 text-black/65 pointer-events-none transition-opacity" aria-hidden="true">+</span>
    </button>
  </div>

  <div class="text-xs uppercase tracking-wider text-text-muted select-none" data-tauri-drag-region>Omi</div>

  <button
    type="button"
    class="flex-shrink-0 w-8 h-8 rounded-lg grid place-items-center cursor-pointer border-0 bg-bg-element text-text transition-colors duration-100 hover:bg-bg-hover"
    style="-webkit-app-region: no-drag"
    title={app.sidebarCollapsed ? "Expand sidebar" : "Collapse sidebar"}
    aria-label={app.sidebarCollapsed ? "Expand sidebar" : "Collapse sidebar"}
    onclick={toggleSidebar}
  >
    <svg width="16" height="16" viewBox="0 0 16 16" fill="none" xmlns="http://www.w3.org/2000/svg" aria-hidden="true">
      {#if app.sidebarCollapsed}
        <path d="M3 8h10M3 8l4-4M3 8l4 4" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
      {:else}
        <path d="M13 8H3M13 8l-4-4M13 8l-4 4" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>
      {/if}
    </svg>
  </button>

  <button
    type="button"
    class="flex items-center gap-2 ml-3 px-2.5 py-1 rounded-lg border border-border-subtle bg-bg-active text-text-muted text-xs cursor-pointer transition-colors duration-100 hover:bg-bg-element hover:text-text hover:border-border-focus"
    style="-webkit-app-region: no-drag"
    aria-label="Open global search"
    onclick={() => (app.globalSearchOpen = true)}
  >
    <MaterialIcon name="search" size={14} />
    <span class="min-w-[96px] text-left">Search…</span>
    <kbd class="font-inherit text-[11px] px-1.5 py-0.5 rounded bg-bg-element text-text-muted">⌘K</kbd>
  </button>

  <div class="flex-1 min-w-2 self-stretch" data-tauri-drag-region></div>

  <div class="flex items-center gap-1" style="-webkit-app-region: no-drag">
    <button
      type="button"
      class="w-8 h-8 rounded-lg grid place-items-center cursor-pointer border-0 bg-transparent text-text-muted transition-colors duration-100 hover:bg-bg-active hover:text-text {app.settings.notchMode ? 'bg-bg-active text-text' : ''}"
      title="Notch"
      aria-label="Toggle notch"
      onclick={() => void toggleNotch()}
    >
      <MaterialIcon name="picture_in_picture_alt" size={15} />
    </button>
    <button
      type="button"
      class="w-8 h-8 rounded-lg grid place-items-center cursor-pointer border-0 bg-transparent text-text-muted transition-colors duration-100 hover:bg-bg-active hover:text-text {app.screen === 'settings' ? 'bg-bg-active text-text' : ''}"
      title="Settings"
      aria-label="Settings"
      onclick={openSettings}
    >
      <MaterialIcon name="settings" size={15} />
    </button>
  </div>
</div>
