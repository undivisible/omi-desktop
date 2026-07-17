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

<div class="flex items-center gap-2 min-h-[44px] px-3 pl-3.5 bg-bg-elevated border-b border-border-subtle" style="-webkit-app-region: drag" data-tauri-drag-region>
  <div class="group flex items-center gap-2">
    <button type="button" class="relative w-3 h-3 rounded-full border-0 p-0 cursor-pointer grid place-items-center transition-[filter] duration-100 bg-[#ff5f57] hover:brightness-105" style="-webkit-app-region: no-drag" aria-label="Close" onclick={() => void close()}>
      <span class="text-[9px] font-bold opacity-0 text-black/65 pointer-events-none group-hover:opacity-100 transition-opacity" aria-hidden="true">×</span>
    </button>
    <button type="button" class="relative w-3 h-3 rounded-full border-0 p-0 cursor-pointer grid place-items-center transition-[filter] duration-100 bg-[#febc2e] hover:brightness-105" style="-webkit-app-region: no-drag" aria-label="Minimize" onclick={() => void minimize()}>
      <span class="text-[9px] font-bold opacity-0 text-black/65 pointer-events-none group-hover:opacity-100 transition-opacity" aria-hidden="true">−</span>
    </button>
    <button type="button" class="relative w-3 h-3 rounded-full border-0 p-0 cursor-pointer grid place-items-center transition-[filter] duration-100 bg-[#28c840] hover:brightness-105" style="-webkit-app-region: no-drag" aria-label="Zoom" onclick={() => void toggleMax()}>
      <span class="text-[9px] font-bold opacity-0 text-black/65 pointer-events-none group-hover:opacity-100 transition-opacity" aria-hidden="true">+</span>
    </button>
  </div>

  <div class="text-xs uppercase tracking-wider text-text-muted select-none" data-tauri-drag-region>Omi</div>

  <button
    type="button"
    class="flex-shrink-0 w-[30px] h-[30px] rounded-[6px] grid place-items-center cursor-pointer border-0 transition-colors duration-100 {app.sidebarCollapsed ? 'bg-bg-element text-text' : 'bg-transparent text-text-muted'} hover:bg-bg-active hover:text-text"
    style="-webkit-app-region: no-drag"
    title={app.sidebarCollapsed ? "Expand sidebar" : "Collapse sidebar"}
    aria-label={app.sidebarCollapsed ? "Expand sidebar" : "Collapse sidebar"}
    onclick={toggleSidebar}
  >
    <MaterialIcon name={app.sidebarCollapsed ? "left_panel_open" : "left_panel_close"} size={15} />
  </button>

  <button
    type="button"
    class="flex items-center gap-2 ml-1 px-2.5 py-1 rounded-[6px] border border-border-subtle bg-bg-element text-text-muted text-xs cursor-pointer transition-colors duration-100 hover:bg-bg-hover hover:text-text hover:border-border-focus"
    style="-webkit-app-region: no-drag"
    aria-label="Open global search"
    onclick={() => (app.globalSearchOpen = true)}
  >
    <MaterialIcon name="search" size={14} />
    <span class="min-w-[96px] text-left">Search…</span>
    <kbd class="font-inherit text-[11px] px-1.5 py-0.5 rounded bg-bg-active text-text-muted">⌘K</kbd>
  </button>

  <div class="flex-1 min-w-2 self-stretch" data-tauri-drag-region></div>

  <div class="flex items-center gap-2" style="-webkit-app-region: no-drag">
    <button
      type="button"
      class="w-[30px] h-[30px] rounded-[6px] grid place-items-center cursor-pointer border-0 transition-colors duration-100 {app.settings.notchMode ? 'bg-bg-element text-text' : 'bg-transparent text-text-muted hover:bg-bg-active hover:text-text'}"
      title="Notch"
      aria-label="Toggle notch"
      onclick={() => void toggleNotch()}
    >
      <MaterialIcon name="picture_in_picture_alt" size={15} />
    </button>
    <button
      type="button"
      class="w-[30px] h-[30px] rounded-[6px] grid place-items-center cursor-pointer border-0 transition-colors duration-100 {app.screen === 'settings' ? 'bg-bg-element text-text' : 'bg-transparent text-text-muted hover:bg-bg-active hover:text-text'}"
      title="Settings"
      aria-label="Settings"
      onclick={openSettings}
    >
      <MaterialIcon name="settings" size={15} />
    </button>
  </div>
</div>
