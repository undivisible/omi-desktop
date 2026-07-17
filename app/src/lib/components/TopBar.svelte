<script lang="ts">
  import { app, showToast, type AppScreen, type SettingsSection, type TimelineView, type WorkspaceView } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { disableNotchMode, enableNotchMode, saveSettings } from "$lib/tauri";

  const mainTabs: { id: AppScreen; label: string; icon: string }[] = [
    { id: "chat", label: "Chat", icon: "chat" },
    { id: "timeline", label: "Timeline", icon: "timeline" },
    { id: "workspace", label: "Workspace", icon: "work" },
  ];

  const timelineSubTabs: { id: TimelineView; label: string }[] = [
    { id: "conversations", label: "Conversations" },
    { id: "rewind", label: "Rewind" },
    { id: "memories", label: "Memories" },
    { id: "location", label: "Location" },
  ];

  const workspaceSubTabs: { id: WorkspaceView; label: string }[] = [
    { id: "projects", label: "Projects" },
    { id: "notes", label: "Notes" },
    { id: "tasks", label: "Tasks" },
    { id: "calendar", label: "Calendar" },
  ];

  function go(screen: AppScreen) {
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

<div class="flex items-center gap-1.5 h-11 px-2.5 border-b border-border-subtle bg-bg-elevated flex-shrink-0" data-tauri-drag-region>
  {#if !app.mobile}
    <div class="flex items-center gap-2 pr-2.5" style="-webkit-app-region: no-drag">
      <button type="button" class="w-3 h-3 rounded-full border-0 p-0 grid place-items-center transition-[filter] bg-[#ff5f57] hover:brightness-105" style="-webkit-app-region: no-drag" aria-label="Close" onclick={() => void close()}><span class="text-[9px] font-bold opacity-0 text-black/65 pointer-events-none" aria-hidden="true">×</span></button>
      <button type="button" class="w-3 h-3 rounded-full border-0 p-0 grid place-items-center transition-[filter] bg-[#febc2e] hover:brightness-105" style="-webkit-app-region: no-drag" aria-label="Minimize" onclick={() => void minimize()}><span class="text-[9px] font-bold opacity-0 text-black/65 pointer-events-none" aria-hidden="true">−</span></button>
      <button type="button" class="w-3 h-3 rounded-full border-0 p-0 grid place-items-center transition-[filter] bg-[#28c840] hover:brightness-105" style="-webkit-app-region: no-drag" aria-label="Zoom" onclick={() => void toggleMax()}><span class="text-[9px] font-bold opacity-0 text-black/65 pointer-events-none" aria-hidden="true">+</span></button>
    </div>
  {/if}

  <div class="flex items-center gap-1 overflow-x-auto scrollbar-none" role="tablist" style="-webkit-app-region: no-drag">
    {#each mainTabs as tab (tab.id)}
      <button
        type="button"
        role="tab"
        aria-selected={app.screen === tab.id}
        class="flex items-center gap-1.5 px-3 py-1.5 rounded-lg border-0 bg-transparent text-text-muted text-[13px] font-medium cursor-pointer transition-colors duration-100 whitespace-nowrap flex-shrink-0 hover:bg-bg-element hover:text-text"
        class:bg-bg-active={app.screen === tab.id}
        class:text-text={app.screen === tab.id}
        onclick={() => go(tab.id)}
      >
        <MaterialIcon name={tab.icon} size={16} />
        <span>{tab.label}</span>
      </button>
    {/each}

    {#if app.screen === "timeline"}
      <div class="w-px h-4.5 bg-border-subtle mx-1.5 flex-shrink-0" aria-hidden="true"></div>
      {#each timelineSubTabs as tab (tab.id)}
        <button
          type="button"
          role="tab"
          aria-selected={app.timelineView === tab.id}
          class="px-2.5 py-1 rounded-lg border-0 bg-transparent text-text-muted text-xs font-normal cursor-pointer transition-colors duration-100 whitespace-nowrap flex-shrink-0 hover:bg-bg-element hover:text-text"
          class:bg-bg-active={app.timelineView === tab.id}
          class:text-text={app.timelineView === tab.id}
          onclick={() => setTimelineView(tab.id)}
        >
          {tab.label}
        </button>
      {/each}
    {/if}

    {#if app.screen === "workspace"}
      <div class="w-px h-4.5 bg-border-subtle mx-1.5 flex-shrink-0" aria-hidden="true"></div>
      {#each workspaceSubTabs as tab (tab.id)}
        <button
          type="button"
          role="tab"
          aria-selected={app.workspaceView === tab.id}
          class="px-2.5 py-1 rounded-lg border-0 bg-transparent text-text-muted text-xs font-normal cursor-pointer transition-colors duration-100 whitespace-nowrap flex-shrink-0 hover:bg-bg-element hover:text-text"
          class:bg-bg-active={app.workspaceView === tab.id}
          class:text-text={app.workspaceView === tab.id}
          onclick={() => setWorkspaceView(tab.id)}
        >
          {tab.label}
        </button>
      {/each}
    {/if}
  </div>

  <div class="flex-1 min-w-2 self-stretch" data-tauri-drag-region></div>

  <div class="flex items-center gap-1" style="-webkit-app-region: no-drag">
    <button
      type="button"
      class="w-8 h-8 rounded-lg border-0 bg-transparent text-text-muted cursor-pointer transition-colors duration-100 hover:bg-bg-element hover:text-text"
      class:bg-bg-active={app.settings.notchMode}
      class:text-text={app.settings.notchMode}
      title="Notch"
      aria-label="Toggle notch"
      onclick={() => void toggleNotch()}
    >
      <MaterialIcon name="picture_in_picture_alt" size={15} />
    </button>
    <button
      type="button"
      class="w-8 h-8 rounded-lg border-0 bg-transparent text-text-muted cursor-pointer transition-colors duration-100 hover:bg-bg-element hover:text-text"
      class:bg-bg-active={app.screen === "settings"}
      class:text-text={app.screen === "settings"}
      title="Settings"
      aria-label="Settings"
      onclick={() => openSettings("profile")}
    >
      <MaterialIcon name="settings" size={16} />
    </button>
  </div>
</div>
