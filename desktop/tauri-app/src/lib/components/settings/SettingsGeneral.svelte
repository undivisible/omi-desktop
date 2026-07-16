<script lang="ts">
  import { Button, Switch } from "kumo-svelte";
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { saveSettings, startOAuth, setLaunchAtLogin, defaultSettings, wipeTauriData } from "$lib/tauri";
  import { moveSidebarItem, visibleSidebarItems } from "$lib/sidebar-navigation";

  let draggedItem = $state<string | null>(null);

  function debouncedSave() {
    if (typeof window !== "undefined" && (window as any).__settingsTimer) clearTimeout((window as any).__settingsTimer);
    (window as any).__settingsTimer = setTimeout(() => saveSettings(app.settings), 300);
  }

  async function resetSetup() {
    app.settings = defaultSettings();
    app.settings.onboarded = false;
    app.onboarded = false;
    app.step = 0;
    await saveSettings(app.settings);
  }

  async function wipeData() {
    if (!window.confirm("Wipe this Tauri app's settings, credentials, memory, and Rewind data? This cannot be undone.")) return;
    try {
      await wipeTauriData();
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not wipe Tauri data");
    }
  }

  async function toggleLaunchAtLogin() {
    const enable = !app.settings.launchAtLogin;
    try {
      await setLaunchAtLogin(enable);
      app.settings.launchAtLogin = enable;
      debouncedSave();
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not update launch at login");
    }
  }

  function setSidebarItemVisible(id: string, visible: boolean) {
    const hidden = new Set(app.settings.hiddenSidebarItems ?? []);
    if (visible) hidden.delete(id);
    else hidden.add(id);
    app.settings.hiddenSidebarItems = [...hidden];
    debouncedSave();
  }

  function reorderSidebar(beforeId: string) {
    if (!draggedItem || draggedItem === beforeId) return;
    app.settings.sidebarOrder = moveSidebarItem(app.settings.sidebarOrder, draggedItem, beforeId);
    draggedItem = null;
    debouncedSave();
  }
</script>

<div class="settings-section">
                        <div class="setting-row">
                          <span>Notch overlay</span>
                          <Switch size="sm" checked={app.settings.notchEnabled} onCheckedChange={(notchEnabled) => { app.settings.notchEnabled = notchEnabled; debouncedSave(); }} aria-label="Notch overlay" />
                        </div>
                        <div class="setting-row">
                          <span>Launch at login</span>
                          <Switch size="sm" checked={app.settings.launchAtLogin} onCheckedChange={() => void toggleLaunchAtLogin()} aria-label="Launch at login" />
                        </div>
                        <Button type="button" size="sm" variant="outline" onclick={() => void resetSetup()}>Reset onboarding</Button>
                        <Button type="button" size="sm" variant="outline" onclick={() => void wipeData()}>Wipe Tauri data</Button>
                        <div class="sidebar-settings">
                          <div class="sidebar-settings-title">Sidebar</div>
                          <p>Drag items to reorder them. Settings is available from the title bar.</p>
                          {#each visibleSidebarItems(app.settings.sidebarOrder, []) as item (item.id)}
                            <div
                              class="sidebar-setting-row"
                              role="listitem"
                              class:dragging={draggedItem === item.id}
                              draggable="true"
                              ondragstart={() => (draggedItem = item.id)}
                              ondragend={() => (draggedItem = null)}
                              ondragover={(event) => event.preventDefault()}
                              ondrop={() => reorderSidebar(item.id)}
                            >
                              <MaterialIcon name="drag_indicator" size={16} />
                              <span>{item.label}</span>
                              <Switch size="sm" checked={!app.settings.hiddenSidebarItems?.includes(item.id)} onCheckedChange={(visible) => setSidebarItemVisible(item.id, visible)} aria-label={`Show ${item.label} in sidebar`} />
                            </div>
                          {/each}
                        </div>
</div>

<style>
  .sidebar-settings { width: 100%; margin-top: 20px; border-top: 1px solid var(--border-subtle); padding-top: 14px; }
  .sidebar-settings-title { font-size: 14px; font-weight: 600; }
  .sidebar-settings p { margin: 4px 0 10px; color: var(--text-muted); font-size: 12px; }
  .sidebar-setting-row { display: flex; align-items: center; gap: 8px; min-height: 34px; padding: 2px 0; color: var(--text); }
  .sidebar-setting-row > span:nth-child(2) { flex: 1; }
  .sidebar-setting-row.dragging { opacity: 0.5; }
</style>
