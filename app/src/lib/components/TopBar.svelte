<script lang="ts">
  import { app, showToast, type AppScreen, type SettingsSection, type TimelineView, type WorkspaceView } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { disableNotchMode, enableNotchMode, saveSettings } from "$lib/tauri";

  const mainTabs: { id: AppScreen; label: string; icon: string }[] = [
    { id: "chat", label: "chat", icon: "chat" },
    { id: "timeline", label: "timeline", icon: "timeline" },
    { id: "workspace", label: "workspace", icon: "work" },
  ];

  const timelineSubTabs: { id: TimelineView; label: string }[] = [
    { id: "conversations", label: "conversations" },
    { id: "rewind", label: "timeline" },
    { id: "memories", label: "memories" },
    { id: "location", label: "location" },
  ];

  const workspaceSubTabs: { id: WorkspaceView; label: string }[] = [
    { id: "projects", label: "projects" },
    { id: "notes", label: "notes" },
    { id: "tasks", label: "tasks" },
    { id: "calendar", label: "calendars" },
    { id: "companions", label: "companions" },
  ];

  function resetChat() {
    app.activeThreadId = "";
    app.chat = [];
    app.chatMode = "chat";
  }

  function go(screen: AppScreen) {
    if (screen === "chat" && app.screen === "chat") {
      resetChat();
      return;
    }
    app.screen = screen;
  }

  function setTimelineView(view: TimelineView) {
    app.timelineView = view;
    app.screen = "timeline";
  }

  function setWorkspaceView(view: WorkspaceView) {
    app.workspaceView = view;
    app.screen = "workspace";
  }

  function openSettings(section: SettingsSection = "profile") {
    app.settingsSection = section;
    app.screen = "settings";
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

  async function win() {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    return getCurrentWindow();
  }

  async function close() {
    try { await (await win()).close(); } catch {}
  }

  async function minimize() {
    try { await (await win()).minimize(); } catch {}
  }

  async function toggleMax() {
    try {
      const w = await win();
      if (await w.isMaximized()) await w.unmaximize();
      else await w.maximize();
    } catch {}
  }
</script>

<div class="flex items-center justify-between h-14 px-3 bg-[#111111]" data-tauri-drag-region="deep">
  {#if !app.mobile}
    <div class="flex-none flex items-center p-1 rounded-[20px] bg-[#191919] transition-all duration-200">
      <div class="flex items-center gap-2 h-9 px-2 transition-all duration-200">
        <button type="button" class="w-3 h-3 rounded-full border-0 p-0 grid place-items-center transition-all duration-200 group bg-[#ff5f57] hover:brightness-105" style="-webkit-app-region: no-drag" aria-label="Close" onclick={() => void close()}><span class="text-[9px] font-bold opacity-0 group-hover:opacity-100 transition-opacity duration-150 text-black/65 pointer-events-none" aria-hidden="true">×</span></button>
        <button type="button" class="w-3 h-3 rounded-full border-0 p-0 grid place-items-center transition-all duration-200 group bg-[#febc2e] hover:brightness-105" style="-webkit-app-region: no-drag" aria-label="Minimize" onclick={() => void minimize()}><span class="text-[9px] font-bold opacity-0 group-hover:opacity-100 transition-opacity duration-150 text-black/65 pointer-events-none" aria-hidden="true">−</span></button>
        <button type="button" class="w-3 h-3 rounded-full border-0 p-0 grid place-items-center transition-all duration-200 group bg-[#28c840] hover:brightness-105" style="-webkit-app-region: no-drag" aria-label="Zoom" onclick={() => void toggleMax()}><span class="text-[9px] font-bold opacity-0 group-hover:opacity-100 transition-opacity duration-150 text-black/65 pointer-events-none" aria-hidden="true">+</span></button>
      </div>
    </div>
  {/if}

  <div class="flex-1 flex justify-center min-w-0 px-3" role="tablist">
    <div class="flex items-center justify-center p-1 rounded-[20px] bg-[#191919] overflow-x-auto scrollbar-none transition-all duration-200 min-w-0">
      {#each mainTabs as tab (tab.id)}
        {#if app.screen === tab.id}
          {#if tab.id === "chat"}
            <button
              type="button"
              role="tab"
              aria-selected={true}
              class="flex items-center h-9 rounded-full bg-[#2a2a2a] px-1 gap-1 text-white transition-all duration-200"
              style="-webkit-app-region: no-drag"
              onclick={() => go("chat")}
            >
              <span class="px-2 text-[13px] font-medium whitespace-nowrap">{tab.label}</span>
            </button>
          {:else}
            <div
              role="tab"
              aria-selected={true}
              tabindex="0"
              class="flex items-center h-9 rounded-full bg-[#2a2a2a] px-1 gap-1 text-white transition-all duration-200"
              data-tauri-drag-region="deep"
            >
              <span class="px-2 text-[13px] font-medium whitespace-nowrap">{tab.label}</span>
              {#if tab.id === "timeline"}
                <div class="sub-tabs-wrap" class:open={app.screen === "timeline"} data-tauri-drag-region="false">
                  <div class="sub-tabs-inner">
                    {#each timelineSubTabs as st (st.id)}
                      <button
                        type="button"
                        role="tab"
                        aria-selected={app.timelineView === st.id}
                        class="h-7 px-2.5 rounded-full text-xs font-medium transition-all duration-200 {app.timelineView === st.id ? 'bg-white text-black' : 'text-white/70 hover:text-white'}"
                        style="-webkit-app-region: no-drag"
                        onclick={() => setTimelineView(st.id)}
                      >
                        {st.label}
                      </button>
                    {/each}
                  </div>
                </div>
              {:else if tab.id === "workspace"}
                <div class="sub-tabs-wrap" class:open={app.screen === "workspace"} data-tauri-drag-region="false">
                  <div class="sub-tabs-inner">
                    {#each workspaceSubTabs as st (st.id)}
                      <button
                        type="button"
                        role="tab"
                        aria-selected={app.workspaceView === st.id}
                        class="h-7 px-2.5 rounded-full text-xs font-medium transition-all duration-200 {app.workspaceView === st.id ? 'bg-white text-black' : 'text-white/70 hover:text-white'}"
                        style="-webkit-app-region: no-drag"
                        onclick={() => setWorkspaceView(st.id)}
                      >
                        {st.label}
                      </button>
                    {/each}
                  </div>
                </div>
              {/if}
            </div>
          {/if}
        {:else}
          <button
            type="button"
            role="tab"
            aria-selected={false}
            class="h-9 px-3 rounded-full text-[13px] font-medium text-text-muted hover:text-text hover:bg-bg-element transition-all duration-200"
            style="-webkit-app-region: no-drag"
            onclick={() => go(tab.id)}
          >
            {tab.label}
          </button>
        {/if}
      {/each}
    </div>
  </div>

  <div class="flex-none flex items-center p-1 rounded-[20px] bg-[#191919] transition-all duration-200">
    {#if app.screen === "chat" && app.chatMode !== "companion"}
      <button
        type="button"
        class="w-8 h-8 rounded-full border-0 bg-transparent text-text-muted cursor-pointer transition-all duration-200 hover:bg-bg-element hover:text-text flex items-center justify-center"
        style="-webkit-app-region: no-drag"
        title="New chat"
        aria-label="New chat"
        onclick={() => resetChat()}
      >
        <MaterialIcon name="add" size={18} />
      </button>
    {/if}

    <button
      type="button"
      class="w-8 h-8 rounded-full border-0 bg-transparent text-text-muted cursor-pointer transition-all duration-200 hover:bg-bg-element hover:text-text flex items-center justify-center"
      class:bg-bg-active={app.settings.notchMode}
      class:text-text={app.settings.notchMode}
      style="-webkit-app-region: no-drag"
      title="Notch"
      aria-label="Toggle notch"
      onclick={() => void toggleNotch()}
    >
      <MaterialIcon name="picture_in_picture_alt" size={16} />
    </button>
    <button
      type="button"
      class="w-8 h-8 rounded-full border-0 bg-transparent text-text-muted cursor-pointer transition-all duration-200 hover:bg-bg-element hover:text-text flex items-center justify-center"
      class:bg-bg-active={app.settingsSection === "devices"}
      class:text-text={app.settingsSection === "devices"}
      style="-webkit-app-region: no-drag"
      title="Devices"
      aria-label="Devices"
      onclick={() => openSettings("devices")}
    >
      <MaterialIcon name="devices" size={18} />
    </button>
    <button
      type="button"
      class="w-8 h-8 rounded-full border-0 bg-transparent text-text-muted cursor-pointer transition-all duration-200 hover:bg-bg-element hover:text-text flex items-center justify-center"
      class:bg-bg-active={app.screen === "settings" && app.settingsSection !== "devices"}
      class:text-text={app.screen === "settings" && app.settingsSection !== "devices"}
      style="-webkit-app-region: no-drag"
      title="Settings"
      aria-label="Settings"
      onclick={() => openSettings("profile")}
    >
      <MaterialIcon name="settings" size={18} />
    </button>
  </div>
</div>

<style>
  .sub-tabs-wrap {
    display: flex;
    max-width: 0;
    opacity: 0;
    overflow: hidden;
    transition: max-width 300ms ease, opacity 200ms ease;
  }
  .sub-tabs-wrap.open {
    max-width: 520px;
    opacity: 1;
  }
  .sub-tabs-inner {
    min-width: 0;
    display: flex;
    gap: 4px;
  }
</style>
