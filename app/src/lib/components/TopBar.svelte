<script lang="ts">
  import { app, showToast, type AppScreen, type SettingsSection, type TimelineView, type WorkspaceView } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { captureRewindFrame, createNoteNotebook, disableNotchMode, enableNotchMode, saveSettings } from "$lib/tauri";

  let capturingFrame = $state(false);
  const notebookColors = ["#5e9eff", "#37b77c", "#d79035", "#e36d75", "#44a9a0"];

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
    { id: "companions", label: "companions" },
    { id: "notes", label: "notes" },
    { id: "calendar", label: "calendar" },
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

  async function captureFrame() {
    capturingFrame = true;
    try {
      const result = await captureRewindFrame("Omi", document.title);
      if (result.persisted) app.rewindRefreshRequested += 1;
      else showToast("Frame was not saved");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not capture frame");
    } finally {
      capturingFrame = false;
    }
  }

  async function selectNotebook(event: Event) {
    const name = (event.currentTarget as HTMLSelectElement).value;
    if (name !== "__new__") {
      app.activeNotebook = name;
      return;
    }
    const newName = window.prompt("Notebook name")?.trim();
    if (!newName) return;
    try {
      const notebook = await createNoteNotebook(newName, notebookColors[app.noteNotebooks.length % notebookColors.length]);
      app.noteNotebooks = [...app.noteNotebooks.filter((item) => item.name !== notebook.name), notebook].sort((left, right) => left.name.localeCompare(right.name));
      app.activeNotebook = notebook.name;
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not create notebook");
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

<div class="relative flex items-center justify-between h-14 px-3 bg-[#111111]" data-tauri-drag-region="deep">
  <div class="flex-none flex items-center gap-2">
    {#if !app.mobile}
      <div class="titlebar-island flex-none flex items-center p-1 rounded-[20px] bg-[#191919] transition-all duration-200" data-tauri-drag-region="deep">
        <div class="group flex items-center gap-2 h-9 px-2 transition-all duration-200" data-tauri-drag-region="false">
        <button type="button" class="w-3 h-3 rounded-full border-0 p-0 grid place-items-center transition-all duration-200 bg-[#ff5f57] hover:brightness-105" aria-label="Close" onclick={() => void close()}><svg class="w-[7px] h-[7px] opacity-0 group-hover:opacity-100 transition-opacity duration-150 text-black/65 pointer-events-none" viewBox="0 0 8 8" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" aria-hidden="true"><path d="m1.5 1.5 5 5m0-5-5 5" /></svg></button>
        <button type="button" class="w-3 h-3 rounded-full border-0 p-0 grid place-items-center transition-all duration-200 bg-[#febc2e] hover:brightness-105" aria-label="Minimize" onclick={() => void minimize()}><svg class="w-[7px] h-[7px] opacity-0 group-hover:opacity-100 transition-opacity duration-150 text-black/65 pointer-events-none" viewBox="0 0 8 8" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" aria-hidden="true"><path d="M1.5 4h5" /></svg></button>
        <button type="button" class="w-3 h-3 rounded-full border-0 p-0 grid place-items-center transition-all duration-200 bg-[#28c840] hover:brightness-105" aria-label="Zoom" onclick={() => void toggleMax()}><svg class="w-[7px] h-[7px] opacity-0 group-hover:opacity-100 transition-opacity duration-150 text-black/65 pointer-events-none" viewBox="0 0 8 8" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" aria-hidden="true"><path d="M4 1.5v5M1.5 4h5" /></svg></button>
        </div>
      </div>
    {/if}

    {#if app.screen === "workspace" && app.workspaceView === "notes"}
      <div class="titlebar-island flex-none flex items-center gap-1 p-1 rounded-[20px] bg-[#191919] transition-all duration-200" data-tauri-drag-region="false">
        <select class="h-8 max-w-36 rounded-full border-0 bg-transparent px-2 text-xs text-white outline-none" value={app.activeNotebook} onchange={selectNotebook} aria-label="Notebook">
          <option value="">All notes</option>
          {#each app.noteNotebooks as notebook (notebook.name)}<option value={notebook.name}>{notebook.name}</option>{/each}
          <option value="__new__">New notebook…</option>
        </select>
        <button type="button" class="flex size-8 items-center justify-center rounded-full border-0 bg-transparent text-white/70 cursor-pointer transition-colors hover:bg-[#2a2a2a] hover:text-white" onclick={() => { app.notesSidebarCollapsed = !app.notesSidebarCollapsed; }} aria-label={app.notesSidebarCollapsed ? "Show note folders" : "Hide note folders"}><MaterialIcon name={app.notesSidebarCollapsed ? "right_panel_open" : "left_panel_close"} size={16} /></button>
        <button type="button" class="flex size-8 items-center justify-center rounded-full border-0 bg-transparent text-white/70 cursor-pointer transition-colors hover:bg-[#2a2a2a] hover:text-white" onclick={() => { app.notesCreateRequest = "folder"; }} aria-label="New folder"><MaterialIcon name="create_new_folder" size={16} /></button>
        <button type="button" class="flex size-8 items-center justify-center rounded-full border-0 bg-transparent text-white/70 cursor-pointer transition-colors hover:bg-[#2a2a2a] hover:text-white" onclick={() => { app.notesCreateRequest = "note"; }} aria-label="New note"><MaterialIcon name="note_add" size={16} /></button>
      </div>
    {/if}

    {#if app.screen === "workspace" && app.workspaceView === "calendar"}
      <div class="titlebar-island flex-none flex items-center gap-2 p-1 rounded-[20px] bg-[#191919] transition-all duration-200" data-tauri-drag-region="false">
        <div class="flex items-center p-1 rounded-[16px] bg-[#111111]">
          <button type="button" class="calendar-toggle h-7 px-2.5 rounded-full text-xs font-medium transition-all duration-200 {app.calendarMode === "events" ? 'bg-white text-black' : 'text-white/70 hover:text-white'}" aria-pressed={app.calendarMode === "events"} onclick={() => { app.calendarMode = "events"; }}>Events</button>
          <button type="button" class="calendar-toggle h-7 px-2.5 rounded-full text-xs font-medium transition-all duration-200 {app.calendarMode === "tasks" ? 'bg-white text-black' : 'text-white/70 hover:text-white'}" aria-pressed={app.calendarMode === "tasks"} onclick={() => { app.calendarMode = "tasks"; }}>Tasks</button>
        </div>
        <div class="flex items-center p-1 rounded-[16px] bg-[#111111]">
          <button type="button" class="calendar-toggle h-7 px-2.5 rounded-full text-xs font-medium transition-all duration-200 {app.calendarView === "list" ? 'bg-white text-black' : 'text-white/70 hover:text-white'}" aria-pressed={app.calendarView === "list"} onclick={() => { app.calendarView = "list"; }}>List</button>
          <button type="button" class="calendar-toggle h-7 px-2.5 rounded-full text-xs font-medium transition-all duration-200 {app.calendarView === "calendar" ? 'bg-white text-black' : 'text-white/70 hover:text-white'}" aria-pressed={app.calendarView === "calendar"} onclick={() => { app.calendarView = "calendar"; }}>Calendar</button>
        </div>
        {#if app.calendarMode === "events"}
          <button type="button" class="flex size-7 items-center justify-center rounded-full border-0 bg-transparent text-white/70 cursor-pointer transition-colors hover:bg-[#2a2a2a] hover:text-white disabled:opacity-50" onclick={() => { app.calendarRefreshRequested += 1; }} aria-label="Refresh calendar" title="Refresh calendar"><MaterialIcon name="refresh" size={16} /></button>
        {/if}
      </div>
    {/if}

    {#if app.screen === "timeline" && app.timelineView === "rewind"}
      <div class="titlebar-island flex items-center p-1 rounded-[20px] bg-[#191919]" data-tauri-drag-region="false">
        <button type="button" class="flex h-8 items-center gap-1.5 rounded-full border-0 bg-transparent px-3 text-xs text-white/70 cursor-pointer transition-colors hover:bg-[#2a2a2a] hover:text-white disabled:cursor-default disabled:opacity-50" onclick={() => void captureFrame()} disabled={capturingFrame}><MaterialIcon name="fiber_manual_record" size={14} />{capturingFrame ? "Capturing…" : "Capture frame"}</button>
      </div>
    {/if}
  </div>

  <div class="absolute left-1/2 -translate-x-1/2 min-w-0 max-w-[calc(100%-24px)]" role="tablist">
    <div class="titlebar-island flex items-center justify-center p-1 rounded-[20px] bg-[#191919] overflow-x-auto scrollbar-none transition-all duration-200 min-w-0">
      {#each mainTabs as tab (tab.id)}
        {#if tab.id === "chat"}
          <button
            type="button"
            role="tab"
            aria-selected={app.screen === tab.id}
            class="h-9 rounded-full text-[13px] font-medium whitespace-nowrap transition-all duration-200 {app.screen === tab.id ? 'bg-[#2a2a2a] text-white px-3' : 'text-text-muted hover:text-text hover:bg-bg-element px-3'}"
            onclick={() => go("chat")}
          >
            {tab.label}
          </button>
        {:else}
          <div
            role="tab"
            aria-selected={app.screen === tab.id}
            tabindex="0"
            class="group flex items-center h-9 rounded-full text-[13px] font-medium whitespace-nowrap transition-all duration-200 {app.screen === tab.id ? 'bg-[#2a2a2a] text-white px-1 gap-1 cursor-default' : 'text-text-muted hover:text-text hover:bg-bg-element px-3 gap-0 cursor-pointer'}"
            data-tauri-drag-region="deep"
            onclick={() => { if (app.screen !== tab.id) go(tab.id); }}
            onkeydown={(event) => { if (app.screen !== tab.id && (event.key === 'Enter' || event.key === ' ')) { event.preventDefault(); go(tab.id); } }}
          >
            <span class="px-2">{tab.label}</span>
            {#if tab.id === "timeline"}
              <div class="sub-tabs-wrap" class:open={app.screen === "timeline"} data-tauri-drag-region="false">
                <div class="sub-tabs-inner">
                  {#each timelineSubTabs as st (st.id)}
                    <button
                      type="button"
                      role="tab"
                      aria-selected={app.timelineView === st.id}
                      class="h-7 px-2.5 rounded-full text-xs font-medium transition-all duration-200 {app.timelineView === st.id ? 'bg-white text-black' : 'text-white/70 hover:text-white'}"
                      onclick={(event) => { event.stopPropagation(); setTimelineView(st.id); }}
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
                      onclick={(event) => { event.stopPropagation(); setWorkspaceView(st.id); }}
                    >
                      {st.label}
                    </button>
                  {/each}
                </div>
              </div>
            {/if}
          </div>
        {/if}
      {/each}
    </div>
  </div>

  <div class="titlebar-island flex-none flex items-center p-1 rounded-[20px] bg-[#191919] transition-all duration-200">
    {#if app.screen === "chat" && app.chatMode !== "companion"}
      <button
        type="button"
        class="w-8 h-8 rounded-full border-0 bg-transparent text-text-muted cursor-pointer transition-all duration-200 hover:bg-bg-element hover:text-text flex items-center justify-center"
       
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
  .calendar-toggle[aria-pressed="true"] { transform: scale(1.03); }
  .titlebar-island { animation: island-in 180ms ease-out both; }
  @keyframes island-in { from { opacity: 0; transform: translateY(-4px) scale(.98); } to { opacity: 1; transform: none; } }
  @media (prefers-reduced-motion: reduce) { .calendar-toggle, .titlebar-island { transition: none; animation: none; } }
</style>
