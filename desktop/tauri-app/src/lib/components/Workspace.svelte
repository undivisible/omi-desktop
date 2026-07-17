<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import {
    app,
    filterThreads,
    restoreSidebarCollapsed,
    seedHomeCardsFromMemory,
    showToast,
    type AppScreen,
    type SettingsSection,
    setThreadMessages,
  } from "$lib/app.svelte";
  import { isPlaceholderThread } from "$lib/thread-placeholders";
  import { mobileNav, mobileMoreItems } from "$lib/mobile-nav";
  import { moveSidebarItem, visibleSidebarItems } from "$lib/sidebar-navigation";
  import type { HomeCard } from "$lib/home-cards";
  import { fade, slide } from "svelte/transition";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import Rewind from "$lib/components/Rewind.svelte";
  import Focus from "$lib/components/Focus.svelte";
  import Tasks from "$lib/components/Tasks.svelte";
  import Insight from "$lib/components/Insight.svelte";
  import ProactiveBriefing from "$lib/components/ProactiveBriefing.svelte";
  import Chat from "./Chat.svelte";
  import Notes from "./Notes.svelte";
  import Calendar from "./Calendar.svelte";
  import Research from "./Research.svelte";
  import ProjectSourcesPanel from "./ProjectSourcesPanel.svelte";
  import OnboardingStepDevice from "./onboarding/OnboardingStepDevice.svelte";
  import Conversations from "./Conversations.svelte";
  import Memories from "./Memories.svelte";
  import LocationMap from "./LocationMap.svelte";
  import Settings from "./Settings.svelte";
  import {
    defaultSettings,
    disableNotchMode,
    enableNotchMode,
    getChatThreads,
    createChatThread,
    renameChatThread,
    archiveChatThread,
    deleteChatThread,
    setChatThreadPinned,
    listProjects,
    createProject,
    linkProjectChat,
    setProjectInstructions,
    setProjectItemContextMode,
    addProjectFiles,
    readChatAttachment,
    getMemoryGraph,
    listProactiveEvents,
    getMemoryPath,
    saveSettings,
    getCrispUnread,
    getTrialMetadata,
    listLocationMemories,
    type LocationMemory,
  } from "$lib/tauri";
  import { open } from "@tauri-apps/plugin-dialog";
  import { getProactiveBriefing, type ProactiveBriefing as ProactiveBriefingData } from "$lib/proactive-briefing";
  import { crispNotificationBody, newCrispMessages } from "$lib/crisp";
  import { trialNudge, trialNudgeMessage } from "$lib/trial";
  import { listen } from "@tauri-apps/api/event";
  import { isPermissionGranted, sendNotification } from "@tauri-apps/plugin-notification";
  import { Button, Dialog } from "kumo-svelte";

  let memoryPath = $state("");
  let briefing = $state<ProactiveBriefingData | null>(null);
  let unlistenBriefing: (() => void) | undefined;
  let capturingShortcut = $state(false);
  let threadMenu = $state<string | null>(null);
  let suppressThreadOpen = false;
  let currentsHintOpen = $state(false);
  let moreMenuOpen = $state(false);
  let projectName = $state("");
  let projectInstructions = $state("");
  let projectSaving = $state(false);
  let draggedSidebarItem = $state<string | null>(null);
  let workspaceExpanded = $state(true);
  let memoryExpanded = $state(true);
  let locationMemories = $state<LocationMemory[]>([]);

  function markHelpRead() {
    app.helpUnread = 0;
    if (app.helpLatestTimestamp) localStorage.setItem("omi-crisp-last-seen", String(app.helpLatestTimestamp));
  }

  function toggleWorkspace() {
    workspaceExpanded = !workspaceExpanded;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("omi-sidebar-workspace-expanded", String(workspaceExpanded));
    }
  }

  function toggleMemory() {
    memoryExpanded = !memoryExpanded;
    if (typeof localStorage !== "undefined") {
      localStorage.setItem("omi-sidebar-memory-expanded", String(memoryExpanded));
    }
  }

  async function refreshHelpUnread() {
    if (!app.settings.authToken) return;
    const since = Number(localStorage.getItem("omi-crisp-last-seen")) || 0;
    try {
      const unread = await getCrispUnread(app.settings.authToken, since || undefined);
      app.helpLatestTimestamp = Math.max(since, ...unread.messages.map((message) => message.timestamp));
      app.helpUnread = unread.unread_count;
      const lastNotified = Number(localStorage.getItem("omi-crisp-last-notified")) || 0;
      const newMessages = newCrispMessages(unread.messages, lastNotified);
      if (newMessages.length && app.settings.notificationsEnabled !== false && (await isPermissionGranted())) {
        for (const message of newMessages) {
          sendNotification({ title: "Help from Founder", body: crispNotificationBody(message.text) });
        }
        localStorage.setItem("omi-crisp-last-notified", String(newMessages.at(-1)?.timestamp));
      }
    } catch {}
  }

  async function refreshTrialNudge() {
    const token = app.settings.authToken;
    if (!token) return;
    try {
      const nudge = trialNudge(await getTrialMetadata(token));
      if (!nudge) return;
      const key = `omi-trial-nudge-${nudge}`;
      if (localStorage.getItem(key) || app.settings.notificationsEnabled === false || !(await isPermissionGranted())) return;
      const message = trialNudgeMessage(nudge);
      sendNotification({ title: message.title, body: message.body });
      localStorage.setItem(key, "1");
    } catch {}
  }

  function startCaptureShortcut() {
    capturingShortcut = true;
    showToast("Press the shortcut keys now…");
    document.addEventListener("keydown", onShortcutCapture);
  }

  function onShortcutCapture(e: KeyboardEvent) {
    e.preventDefault();
    e.stopPropagation();
    if (["Meta", "Control", "Alt", "Shift"].includes(e.key)) return;
    document.removeEventListener("keydown", onShortcutCapture);
    capturingShortcut = false;
    const mods: string[] = [];
    if (e.metaKey) mods.push("⌘");
    if (e.ctrlKey) mods.push("⌃");
    if (e.altKey) mods.push("⌥");
    if (e.shiftKey) mods.push("⇧");
    const keyName = e.key === " " ? "Space" : e.key.length === 1 ? e.key.toUpperCase() : e.key;
    app.settings.recordShortcut = [...mods, keyName].join("");
    debouncedSave();
    showToast(`Shortcut set to ${app.settings.recordShortcut}`);
  }

  let graphPoll: number | undefined;

  async function refreshGraph() {
    try {
      const [[nodes, edges], proactiveEvents] = await Promise.all([
        getMemoryGraph(app.settings.authToken),
        listProactiveEvents(),
      ]);
      app.nodes = nodes;
      app.edges = edges;
      app.proactiveEvents = proactiveEvents;
      seedHomeCardsFromMemory();
    } catch {
      /* ignore */
    }
  }

  onMount(() => {
    restoreSidebarCollapsed();
    if (typeof localStorage !== "undefined") {
      workspaceExpanded = localStorage.getItem("omi-sidebar-workspace-expanded") !== "false";
      memoryExpanded = localStorage.getItem("omi-sidebar-memory-expanded") !== "false";
    }
    void hydrateWorkspace();
    void listen("proactive-briefing", () => {
      void getProactiveBriefing().then((next) => { briefing = next; }).catch(() => {});
    }).then((unlisten) => { unlistenBriefing = unlisten; });
    graphPoll = window.setInterval(() => {
      if (app.screen === "context") void refreshGraph();
    }, 8000);
    const onKey = (e: KeyboardEvent) => {
      const meta = e.metaKey || e.ctrlKey;
      if (!meta) return;
      // Cmd+N new chat, Cmd+, settings, Cmd+1..4 nav, Cmd+Shift+N notch
      if (e.key === "n" || e.key === "N") {
        if (e.shiftKey) {
          e.preventDefault();
          void toggleNotch();
        } else {
          e.preventDefault();
          newChat();
        }
      } else if (e.key === ",") {
        e.preventDefault();
        openSettings("profile");
      } else if (e.key === "1") {
        e.preventDefault();
        go("dashboard");
      } else if (e.key === "2") {
        e.preventDefault();
        go("memories");
      } else if (e.key === "3") {
        e.preventDefault();
        go("settings");
      } else if (e.key === "4") {
        e.preventDefault();
        go("chat");
      }
    };
    window.addEventListener("keydown", onKey);
    const refreshOnFocus = () => {
      void refreshHelpUnread();
      void refreshTrialNudge();
    };
    window.addEventListener("focus", refreshOnFocus);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("focus", refreshOnFocus);
    };
  });

  onDestroy(() => {
    if (graphPoll) clearInterval(graphPoll);
    unlistenBriefing?.();
  });


  async function hydrateWorkspace() {
    try {
        app.settings.languages = [...new Set((app.settings.languages || []).map((l) => l === "Chinese" ? "Chinese (Simplified)" : l))];
        const storedThreads = await getChatThreads();
        // restore provider keys if stashed on settings blob
        const raw = app.settings as SettingsWithKeys;
        if (raw.providerKeys && typeof raw.providerKeys === "object") {
          app.providerKeys = raw.providerKeys;
        }
        app.threads = storedThreads
          .filter((thread) => !isPlaceholderThread(thread))
          .map((thread) => ({
            id: thread.id,
            title: thread.title,
            preview: thread.messages.at(-1)?.text.slice(0, 80) || "Empty",
            updatedAt: Date.parse(thread.updated_at) || Date.now(),
            messages: thread.messages,
            embeds: [],
            pinned: thread.pinned ?? false,
            projectId: thread.project_id,
          }));
        app.companionThreadId = app.settings.companionThreadId || "t-companion";
        const generalThread = app.threads.find((thread) => thread.id !== app.companionThreadId);
        app.activeThreadId = generalThread?.id || "";
        app.projects = await listProjects();
        app.chat = generalThread?.messages || [];
        await refreshGraph();
        try {
          memoryPath = await getMemoryPath();
        } catch {
          memoryPath = "~/.omi/memory.db";
        }
        try { briefing = await getProactiveBriefing(); } catch { briefing = null; }
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Failed to load");
    }
  }

  type SettingsWithKeys = typeof app.settings & {
    providerKeys?: Record<string, { key: string; endpoint?: string; model?: string }>;
  };

  const threads = $derived([...filterThreads(app.threadQuery).filter((thread) => thread.id !== app.companionThreadId)].sort((a, b) => Number(Boolean(b.pinned)) - Number(Boolean(a.pinned)) || b.updatedAt - a.updatedAt));
  const sidebarNav = $derived(visibleSidebarItems(app.settings.sidebarOrder, app.settings.hiddenSidebarItems));
  const workspaceIds = new Set(["notes", "calendar", "tasks", "focus", "projects", "research", "location"]);
  const memoryIds = new Set(["insights", "memories", "rewind"]);
  const mainIds = new Set(["companion", "conversations", "devices"]);
  const homeItem = $derived(sidebarNav.find((item) => item.id === "home"));
  const mainItems = $derived(sidebarNav.filter((item) => mainIds.has(item.id)));
  const workspaceItems = $derived(sidebarNav.filter((item) => workspaceIds.has(item.id)));
  const memoryItems = $derived(sidebarNav.filter((item) => memoryIds.has(item.id)));
  const activeProject = $derived(app.projects.find((project) => project.id === app.activeProjectId));
  const cards = $derived(app.homeCards);

  async function toggleNotch() {
    try {
      if (app.settings.notchMode) {
        await disableNotchMode();
        app.settings.notchMode = false;
      } else {
        await enableNotchMode();
        app.settings.notchMode = true;
      }
      await saveSettings(app.settings);
      showToast(app.settings.notchMode ? "Notch on" : "Notch off");
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Notch failed");
    }
  }

  async function resetSetup() {
    try {
      app.settings = defaultSettings();
      await saveSettings(app.settings);
      app.onboarded = false;
      app.step = 0;
      app.chat = [];
      app.threads = [];
      app.providerKeys = {};
      showToast("Setup reset");
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Reset failed");
    }
  }

  async function newChat(companion = false) {
    if (companion && app.companionThreadId && app.threads.some((thread) => thread.id === app.companionThreadId)) {
      openThread(app.companionThreadId);
      return;
    }
    const id = `t-${Date.now()}`;
    const thread = { id, title: companion ? "Companion" : "New chat", preview: "Empty", updatedAt: Date.now(), messages: [], embeds: [], pinned: false, projectId: companion ? null : app.activeProjectId || null };
    try { await createChatThread(id, thread.title); } catch (err) { showToast(err instanceof Error ? err.message : "Could not create chat"); return; }
    if (thread.projectId) await linkProjectChat(thread.projectId, id);
    app.threads = [thread, ...app.threads];
    app.activeThreadId = id;
    app.chat = [];
    app.chatMode = companion ? "companion" : "general";
    if (companion) {
      app.companionThreadId = id;
      app.settings.companionThreadId = id;
      await saveSettings(app.settings);
    }
    app.screen = "dashboard";
  }

  function openGeneral() {
    app.chatMode = "general";
    const thread = app.threads.find((item) => item.id !== app.companionThreadId);
    if (thread) openThread(thread.id);
    else void newChat();
  }

  function openThread(id: string) {
    threadMenu = null;
    app.chatMode = id === app.companionThreadId ? "companion" : "general";
    app.activeThreadId = id;
    const t = app.threads.find((x) => x.id === id);
    app.chat = t?.messages ?? [];
    app.screen = "dashboard";
  }

  function openThreadFromList(event: MouseEvent, id: string) {
    if (suppressThreadOpen || event.button !== 0 || event.ctrlKey) return;
    openThread(id);
  }

  function openThreadMenu(event: MouseEvent, id: string) {
    event.preventDefault();
    event.stopPropagation();
    suppressThreadOpen = true;
    threadMenu = id;
    window.setTimeout(() => (suppressThreadOpen = false));
  }

  function closeThreadMenu(event?: MouseEvent) {
    if (event?.target instanceof Element && event.target.closest(".thread-row")) return;
    threadMenu = null;
  }

  function handleThreadMenuKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") closeThreadMenu();
  }

  function sidebarActive(id: string) {
    if (id === "home") return app.screen === "dashboard" && app.chatMode === "general";
    if (id === "companion") return app.screen === "dashboard" && app.chatMode === "companion";
    return app.screen === sidebarNav.find((item) => item.id === id)?.screen;
  }

  function openSidebarItem(id: string) {
    if (id === "home") return openGeneral();
    if (id === "companion") {
      if (app.companionThreadId && app.threads.some((thread) => thread.id === app.companionThreadId)) {
        openThread(app.companionThreadId);
      } else {
        void newChat(true);
      }
      return;
    }
    if (id === "projects") {
      app.chatMode = "general";
      app.screen = "projects";
      return;
    }
    const item = sidebarNav.find((navItem) => navItem.id === id);
    if (item) go(item.screen);
  }

  function reorderSidebar(beforeId: string) {
    if (!draggedSidebarItem || draggedSidebarItem === beforeId) {
      draggedSidebarItem = null;
      return;
    }
    const groupOf = (id: string) => {
      if (id === "home") return "home";
      if (workspaceIds.has(id)) return "workspace";
      if (memoryIds.has(id)) return "memory";
      return null;
    };
    if (groupOf(draggedSidebarItem) !== groupOf(beforeId)) {
      draggedSidebarItem = null;
      return;
    }
    app.settings.sidebarOrder = moveSidebarItem(app.settings.sidebarOrder, draggedSidebarItem, beforeId);
    draggedSidebarItem = null;
    debouncedSave();
  }

  function removeThread(id: string) {
    app.threads = app.threads.filter((thread) => thread.id !== id);
    if (app.activeThreadId !== id) return;
    const next = app.threads[0];
    app.activeThreadId = next?.id ?? "";
    app.chat = next?.messages ?? [];
  }

  async function renameThread(thread: typeof app.threads[number]) {
    const title = window.prompt("Rename chat", thread.title)?.trim();
    if (!title || title === thread.title) {
      closeThreadMenu();
      return;
    }
    try {
      await renameChatThread(thread.id, title);
      app.threads = app.threads.map((item) => item.id === thread.id ? { ...item, title } : item);
      showToast("Chat renamed");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not rename chat");
    } finally {
      closeThreadMenu();
    }
  }

  async function togglePinned(thread: typeof app.threads[number]) {
    try {
      const pinned = !thread.pinned;
      await setChatThreadPinned(thread.id, pinned);
      app.threads = app.threads.map((item) => item.id === thread.id ? { ...item, pinned } : item);
      showToast(pinned ? "Chat pinned" : "Chat unpinned");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not update pin");
    } finally {
      closeThreadMenu();
    }
  }

  async function createNewProject() {
    const name = projectName.trim();
    if (!name || projectSaving) return;
    projectSaving = true;
    try {
      const project = { id: `p-${Date.now()}`, name, instructions: "", created_at: "", updated_at: "", files: [], sources: [] };
      await createProject(project.id, project.name);
      app.projects = [project, ...app.projects];
      app.activeProjectId = project.id;
      projectName = "";
      projectInstructions = project.instructions || "";
      if (app.activeThreadId) await linkProjectChat(project.id, app.activeThreadId);
      showToast("Project created");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not create project");
    } finally {
      projectSaving = false;
    }
  }

  async function selectProject(id: string) {
    app.activeProjectId = id;
    const project = app.projects.find((item) => item.id === id);
    projectInstructions = project?.instructions || "";
  }

  async function chatWithProject() {
    if (!activeProject) return;
    await newChat();
  }

  async function saveProjectInstructions() {
    if (!activeProject || projectSaving) return;
    projectSaving = true;
    try {
      await setProjectInstructions(activeProject.id, projectInstructions);
      app.projects = app.projects.map((project) => project.id === activeProject.id ? { ...project, instructions: projectInstructions } : project);
      showToast("Project instructions saved");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not save instructions");
    } finally {
      projectSaving = false;
    }
  }

  async function setProjectSourceMode(id: string, contextMode: "automatic" | "always" | "exclude") {
    try {
      await setProjectItemContextMode(id, contextMode);
      app.projects = app.projects.map((project) => ({
        ...project,
        files: project.files.map((item) => item.id === id ? { ...item, context_mode: contextMode } : item),
        sources: project.sources.map((item) => item.id === id ? { ...item, context_mode: contextMode } : item),
      }));
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not update source context");
    }
  }

  async function addFilesToProject() {
    if (!activeProject || projectSaving) return;
    const selected = await open({ multiple: true, title: "Add project files" });
    if (!selected) return;
    projectSaving = true;
    try {
      const files = await Promise.all((Array.isArray(selected) ? selected : [selected]).map(async (path) => ({ id: `${activeProject.id}-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`, name: path.split(/[/\\]/).at(-1) || path, content: await readChatAttachment(path) })));
      await addProjectFiles(activeProject.id, files);
      app.projects = app.projects.map((project) => project.id === activeProject.id ? { ...project, files: [...project.files, ...files.map((file) => ({ ...file, project_id: activeProject.id, title: file.name, source_type: "file", context_mode: "automatic" as const, created_at: "", updated_at: "" }))] } : project);
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not add files");
    } finally {
      projectSaving = false;
    }
  }

  async function archiveThread(id: string) {
    try {
      await archiveChatThread(id);
      removeThread(id);
      showToast("Chat archived");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not archive chat");
    } finally {
      closeThreadMenu();
    }
  }

  async function deleteThread(id: string) {
    if (!window.confirm("Delete this chat and its related local memory? This cannot be undone.")) {
      closeThreadMenu();
      return;
    }
    try {
      await deleteChatThread(id);
      removeThread(id);
      showToast("Chat deleted");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not delete chat");
    } finally {
      closeThreadMenu();
    }
  }

  let saveTimer: number | undefined;
  function debouncedSave() {
    if (saveTimer) clearTimeout(saveTimer);
    saveTimer = window.setTimeout(() => {
      void saveSettings(app.settings).catch((err) => {
        showToast(err instanceof Error ? err.message : "Could not save settings");
      });
    }, 500);
  }

  function openHomeCard(card: HomeCard) {
    if (card.id === "currents-hint") {
      currentsHintOpen = true;
    } else if (card.target) {
      app.screen = card.target;
    }
  }

  async function refreshLocationMemories() {
    if (!app.settings.authToken) return;
    try {
      const result = await listLocationMemories(app.settings.authToken);
      locationMemories = result.memories;
    } catch {
      // best-effort
    }
  }

  function go(screen: AppScreen) {
    app.screen = screen;
    if (screen === "memories" || screen === "context") void refreshGraph();
    if (screen === "location") void refreshLocationMemories();
  }

  function openSettings(section: SettingsSection = "profile") {
    app.settingsSection = section;
    app.screen = "settings";
  }

  function iconFor(kind: string) {
    if (kind === "task") return "task_alt";
    if (kind === "screenshot") return "photo_camera";
    if (kind === "appointment") return "event";
    if (kind === "current") return "notifications";
    return "psychology";
  }
</script>

<svelte:window onclick={closeThreadMenu} onkeydown={handleThreadMenuKeydown} />

<div class="flex-1 min-h-0 flex bg-bg text-text font-sans" class:flex-col={app.mobile}>
  {#if !app.mobile}
    <aside class="border-r border-border-subtle bg-bg-elevated flex flex-col min-h-0 transition-[width,flex-basis] duration-200 ease" class:w-[260px]={!app.sidebarCollapsed} class:flex-[0_0_260px]={!app.sidebarCollapsed} class:w-16={app.sidebarCollapsed} class:flex-[0_0_64px]={app.sidebarCollapsed}>
      {#if !app.sidebarCollapsed}
        {#if homeItem}
          <button
            type="button"
            class="flex items-center gap-2.5 text-text-soft py-2.5 px-2.5 text-[13px] font-medium cursor-pointer text-left transition-colors duration-150 ease {sidebarActive(homeItem.id) ? 'bg-bg-active text-text' : 'hover:bg-bg-element hover:text-text'}"
            draggable="true"
            ondragstart={() => (draggedSidebarItem = homeItem.id)}
            ondragend={() => (draggedSidebarItem = null)}
            ondragover={(event) => event.preventDefault()}
            ondrop={() => reorderSidebar(homeItem.id)}
            onclick={() => openSidebarItem(homeItem.id)}
          >
            <MaterialIcon name={homeItem.icon} size={18} />
            <span>{homeItem.label}</span>
          </button>
        {/if}

        {#if mainItems.length}
          {#each mainItems as item (item.id)}
            <button
              type="button"
              class="flex items-center gap-2.5 text-text-soft py-2.5 px-2.5 text-[13px] font-medium cursor-pointer text-left transition-colors duration-150 ease {sidebarActive(item.id) ? 'bg-bg-active text-text' : 'hover:bg-bg-element hover:text-text'}"
              draggable="true"
              ondragstart={() => (draggedSidebarItem = item.id)}
              ondragend={() => (draggedSidebarItem = null)}
              ondragover={(event) => event.preventDefault()}
              ondrop={() => reorderSidebar(item.id)}
              onclick={() => openSidebarItem(item.id)}
            >
              <MaterialIcon name={item.icon} size={18} />
              <span>{item.label}</span>
            </button>
          {/each}
        {/if}

        <div class="h-px bg-border-subtle"></div>

        <div class="flex flex-col mb-2">
          <button type="button" class="group flex items-center gap-1 w-full py-1.5 px-2.5 text-text-muted text-[11px] font-semibold uppercase tracking-wider text-left cursor-pointer select-none transition-colors duration-100 hover:text-text" onclick={toggleWorkspace} aria-expanded={workspaceExpanded}>
            <MaterialIcon name="chevron_right" size={14} class={`transition-transform duration-200 ${workspaceExpanded ? 'rotate-90' : ''}`} />
            Workspace
          </button>
          {#if workspaceExpanded}
            <nav class="flex flex-col gap-0.5 px-2" aria-label="Workspace" transition:slide={{ duration: 150 }}>
              {#each workspaceItems as item (item.id)}
                <button
                  type="button"
                  class="flex items-center gap-2.5 text-text-soft py-2 px-2.5 text-[13px] font-medium cursor-pointer text-left transition-colors duration-150 ease rounded-md {sidebarActive(item.id) ? 'bg-bg-active text-text' : 'hover:bg-bg-element hover:text-text'}"
                  draggable="true"
                  ondragstart={() => (draggedSidebarItem = item.id)}
                  ondragend={() => (draggedSidebarItem = null)}
                  ondragover={(event) => event.preventDefault()}
                  ondrop={() => reorderSidebar(item.id)}
                  onclick={() => openSidebarItem(item.id)}
                >
                  <MaterialIcon name={item.icon} size={18} />
                  <span>{item.label}</span>
                </button>
              {/each}
            </nav>
          {/if}
        </div>

        <div class="flex flex-col mb-2 border-t border-border-subtle">
          <button type="button" class="group flex items-center gap-1 w-full py-1.5 px-2.5 text-text-muted text-[11px] font-semibold uppercase tracking-wider text-left cursor-pointer select-none transition-colors duration-100 hover:text-text" onclick={toggleMemory} aria-expanded={memoryExpanded}>
            <MaterialIcon name="chevron_right" size={14} class={`transition-transform duration-200 ${memoryExpanded ? 'rotate-90' : ''}`} />
            Memory
          </button>
          {#if memoryExpanded}
            <nav class="flex flex-col gap-0.5 px-2" aria-label="Memory" transition:slide={{ duration: 150 }}>
              {#each memoryItems as item (item.id)}
                <button
                  type="button"
                  class="flex items-center gap-2.5 text-text-soft py-2 px-2.5 text-[13px] font-medium cursor-pointer text-left transition-colors duration-150 ease rounded-md {sidebarActive(item.id) ? 'bg-bg-active text-text' : 'hover:bg-bg-element hover:text-text'}"
                  draggable="true"
                  ondragstart={() => (draggedSidebarItem = item.id)}
                  ondragend={() => (draggedSidebarItem = null)}
                  ondragover={(event) => event.preventDefault()}
                  ondrop={() => reorderSidebar(item.id)}
                  onclick={() => openSidebarItem(item.id)}
                >
                  <MaterialIcon name={item.icon} size={18} />
                  <span>{item.label}</span>
                  {#if item.id === "memories"}
                    <span class="ml-auto text-[11px] text-text-muted">{app.nodes.length}</span>
                  {/if}
                </button>
              {/each}
            </nav>
          {/if}
        </div>

        <div class="flex-1 flex flex-col">
          <div class="flex-1 min-h-0 flex flex-col">
            <label class="flex items-center gap-2 py-2.5 px-2.5 border-y border-border-subtle bg-bg text-text-muted transition-colors duration-100 hover:bg-white/[0.04] focus-within:bg-white/[0.06]">
              <MaterialIcon name="search" size={15} />
              <input bind:value={app.threadQuery} placeholder="Search chats…" aria-label="Search chats" class="flex-1 border-0 outline-none bg-transparent text-text text-xs" />
            </label>
            <div class="flex-1 min-h-0 overflow-auto flex flex-col">
              {#each threads as t (t.id)}
                <div class="thread-row relative group">
                  <button
                    type="button"
                    class="w-full text-left p-2.5 transition-colors duration-150 ease {t.id === app.activeThreadId && app.screen === 'dashboard' ? 'bg-bg-active' : 'hover:bg-bg-element'}"
                    onclick={(event) => openThreadFromList(event, t.id)}
                    oncontextmenu={(event) => openThreadMenu(event, t.id)}
                    aria-haspopup="menu"
                    aria-expanded={threadMenu === t.id}
                  >
                    <div class="flex items-center gap-0.5 text-xs font-semibold">{t.title}</div>
                    <div class="text-[11px] text-text-muted mt-0.5 whitespace-nowrap overflow-hidden text-ellipsis">{t.preview}</div>
                  </button>
                  {#if t.pinned}
                    <span class="absolute top-3 right-2.5 grid text-text-muted pointer-events-none transition-opacity duration-100 group-hover:opacity-0 {threadMenu === t.id ? 'opacity-0' : ''}" aria-label="Pinned"><MaterialIcon name="push_pin" size={14} /></span>
                  {/if}
                  <button
                    type="button"
                    class="absolute top-1/2 right-1.5 grid w-6 h-6 place-items-center -translate-y-1/2 border-0 rounded bg-bg-active text-text-muted cursor-pointer transition-opacity duration-100 hover:text-text hover:bg-bg-element hover:outline-none focus-visible:text-text focus-visible:bg-bg-element focus-visible:outline-none {threadMenu === t.id || false ? 'opacity-100' : 'opacity-0 group-hover:opacity-100 group-focus-within:opacity-100'}"
                    onclick={(event) => { event.stopPropagation(); void archiveThread(t.id); }}
                    aria-label={`Archive ${t.title}`}
                    title="Archive chat"
                  >
                    <MaterialIcon name="archive" size={15} />
                  </button>
                  {#if threadMenu === t.id}
                    <div class="absolute z-[2] top-full right-1 min-w-[128px] p-1 border border-border-subtle rounded-[10px] bg-bg-elevated shadow-[0_10px_26px_rgba(0,0,0,0.32)]" role="menu" tabindex="-1" aria-label={`Actions for ${t.title}`} onclick={(event) => event.stopPropagation()} onkeydown={(event) => event.stopPropagation()}>
                      <button type="button" role="menuitem" class="w-full py-1.5 px-2 border-0 rounded bg-transparent text-inherit cursor-pointer text-xs text-left hover:bg-bg-element hover:outline-none focus-visible:bg-bg-element focus-visible:outline-none" onclick={() => void togglePinned(t)}>{t.pinned ? "Unpin" : "Pin"}</button>
                      <button type="button" role="menuitem" class="w-full py-1.5 px-2 border-0 rounded bg-transparent text-inherit cursor-pointer text-xs text-left hover:bg-bg-element hover:outline-none focus-visible:bg-bg-element focus-visible:outline-none" onclick={() => void renameThread(t)}>Rename</button>
                      <button type="button" role="menuitem" class="w-full py-1.5 px-2 border-0 rounded bg-transparent text-inherit cursor-pointer text-xs text-left hover:bg-bg-element hover:outline-none focus-visible:bg-bg-element focus-visible:outline-none" onclick={() => void archiveThread(t.id)}>Archive</button>
                      <button type="button" role="menuitem" class="w-full py-1.5 px-2 border-0 rounded bg-transparent text-danger cursor-pointer text-xs text-left hover:bg-bg-element hover:outline-none focus-visible:bg-bg-element focus-visible:outline-none" onclick={() => void deleteThread(t.id)}>Delete</button>
                    </div>
                  {/if}
                </div>
              {/each}
              {#if !threads.length}
                <div class="p-3 text-text-muted text-xs">No chats yet</div>
              {/if}
            </div>
          </div>
        </div>
      {:else}
        <div class="flex flex-col items-center py-2 gap-1 flex-1 min-h-0 overflow-auto" aria-label="Collapsed sidebar">
          {#each sidebarNav as item (item.id)}
            <div class="group relative">
              <button
                type="button"
                class="flex items-center justify-center w-12 h-11 p-0 rounded-lg text-text-soft text-[13px] font-medium cursor-pointer transition-colors duration-150 ease {sidebarActive(item.id) ? 'bg-bg-active text-text' : 'hover:bg-bg-element hover:text-text'}"
                onclick={() => openSidebarItem(item.id)}
              >
                <MaterialIcon name={item.icon} size={22} />
              </button>
              <span class="pointer-events-none absolute left-full top-1/2 z-50 ml-2 -translate-y-1/2 whitespace-nowrap rounded-md bg-bg-elevated px-2 py-1 text-[11px] font-medium text-text opacity-0 shadow-lg border border-border-subtle transition-opacity duration-100 group-hover:opacity-100">{item.label}</span>
            </div>
          {/each}
        </div>
      {/if}
    </aside>
  {/if}

  <main class={`flex-1 min-w-0 min-h-0 flex flex-col ${app.mobile ? 'pb-14' : ''}`}>
    <div class="relative flex-1 min-h-0">
      {#key app.screen}
        <div class={`absolute inset-0 flex flex-col min-h-0 overflow-auto will-change-[opacity] ${app.screen === 'settings' ? 'p-0' : app.mobile ? 'p-2' : 'p-4'}`} in:fade={{ duration: 160 }}>
            {#if app.screen === "settings"}
              <Settings />
            {:else if app.screen === "focus"}
              <Focus />
            {:else if app.screen === "insights"}
              <Insight />
            {:else if app.screen === "rewind"}
              <Rewind />
            {:else if app.screen === "memories"}
              <Memories />
            {:else if app.screen === "research"}
              <div class="flex-1 min-h-0 max-w-none flex flex-col"><Research /></div>
            {:else if app.screen === "location"}
              <div class="flex-1 min-h-0 max-w-none flex flex-col"><LocationMap memories={locationMemories} authToken={app.settings.authToken} /></div>
            {:else if app.screen === "notes"}
              <div class="flex-1 min-h-0 max-w-none flex flex-col"><Notes /></div>
            {:else if app.screen === "calendar"}
              <div class="flex-1 min-h-0 max-w-none flex flex-col"><Calendar /></div>
            {:else if app.screen === "devices"}
              <div class="flex-1 min-h-0 max-w-none flex flex-col"><OnboardingStepDevice /></div>
            {:else if app.screen === "conversations"}
              <div class="flex-1 min-h-0 max-w-none flex flex-col" style="padding:0">
                <Conversations />
              </div>
            {:else if app.screen === "tasks"}
              <div class="flex-1 min-h-0 max-w-none flex flex-col">
                <Tasks />
              </div>
            {:else if app.screen === "projects"}
              <div class="h-full overflow-auto py-9 px-[clamp(24px,5vw,72px)] max-[720px]:py-6 max-[720px]:px-4">
                <div class="flex items-end justify-between gap-6 max-w-[1120px] mx-auto mb-7 max-[720px]:flex-col max-[720px]:items-start">
                  <div><h1 class="m-0 text-[22px] tracking-tight">Projects</h1><p class="mt-1.5 text-text-muted text-[13px]">Shared local context for focused work.</p></div>
                  <div class="flex gap-2 items-center"><input bind:value={projectName} placeholder="New project" aria-label="New project name" onkeydown={(event) => { if (event.key === "Enter") void createNewProject(); }} class="min-w-0 w-full border border-border-subtle bg-bg-elevated text-text text-[13px] py-2 px-2.5" /><button type="button" onclick={() => void createNewProject()} disabled={!projectName.trim() || projectSaving} class="py-2 px-2.5 bg-bg-element text-text text-xs border-0 cursor-pointer hover:bg-bg-active disabled:opacity-50 disabled:cursor-default">Create</button></div>
                </div>
                <div class="grid grid-cols-[minmax(200px,260px)_minmax(0,720px)] gap-10 max-w-[1120px] mx-auto max-[720px]:grid-cols-1 max-[720px]:gap-7">
                  <div class="flex flex-col min-h-[180px] m-0 border-t border-b border-border-subtle" aria-label="Projects">
                    {#each app.projects as project (project.id)}<button type="button" class={`flex items-center justify-between gap-3 p-3 text-left rounded-lg mb-1 border-0 cursor-pointer text-xs transition-colors duration-100 ${project.id === app.activeProjectId ? 'bg-bg-active' : 'bg-transparent hover:bg-bg-active'}`} onclick={() => void selectProject(project.id)}><div class="flex items-center gap-2.5 min-w-0"><MaterialIcon name="folder" size={18} class="text-text-muted" /><span class="overflow-hidden text-ellipsis whitespace-nowrap text-text">{project.name}</span></div><small class="flex-[0_0_auto] text-text-muted text-[11px]">{project.files.length + project.sources.length} sources</small></button>{/each}
                    {#if !app.projects.length}<p class="m-0 p-3 text-text-muted text-xs leading-relaxed">Create a project to give Omi shared context.</p>{/if}
                  </div>
                  {#if activeProject}
                    <section class="min-w-0">
                      <header class="flex items-start justify-between gap-5 pb-6 border-b border-border-subtle max-[720px]:flex-col max-[720px]:items-start">
                        <div><h2 class="m-0 text-[22px] tracking-tight">{activeProject.name}</h2><p class="mt-1.5 text-text-muted text-[13px]">Omi's local context is included automatically.</p></div>
                        <div class="flex items-center gap-2 flex-wrap">
                          <button type="button" class="inline-flex items-center gap-1.5 py-2 px-2.5 border-0 text-xs cursor-pointer bg-bg-active text-text hover:bg-bg-element disabled:opacity-50 disabled:cursor-default" onclick={() => void chatWithProject()} disabled={projectSaving}><MaterialIcon name="chat" size={16} /> Chat</button>
                          <button type="button" class="inline-flex items-center gap-1.5 py-2 px-2.5 border-0 text-xs cursor-pointer bg-text text-bg hover:opacity-90 disabled:opacity-50 disabled:cursor-default" onclick={() => void addFilesToProject()} disabled={projectSaving}><MaterialIcon name="add" size={16} /> Add source</button>
                        </div>
                      </header>
                      <div class="flex gap-7 py-5 border-b border-border-subtle">
                        <div class="grid gap-0.5"><strong class="text-sm text-text">{activeProject.files.length + activeProject.sources.length}</strong><span class="text-text-muted text-xs">sources</span></div>
                        <div class="grid gap-0.5"><strong class="text-sm text-text">Local</strong><span class="text-text-muted text-xs">files and embeddings stay on this device</span></div>
                      </div>
                      <label for="project-instructions" class="block mt-6 mb-2 text-text text-[13px] font-semibold">Project instructions</label>
                      <textarea id="project-instructions" bind:value={projectInstructions} placeholder="How should Omi use this project's context?" class="min-w-0 w-full min-h-[112px] resize-y leading-relaxed border border-border-subtle bg-bg-elevated text-text text-[13px] py-2 px-2.5"></textarea>
                      <div class="flex justify-between items-center gap-4 mt-2"><span class="text-text-muted text-xs">Applied before project context.</span><button type="button" class="py-1.5 px-2.5 bg-bg-element text-text text-xs border-0 cursor-pointer hover:bg-bg-active disabled:opacity-50 disabled:cursor-default" onclick={() => void saveProjectInstructions()} disabled={projectSaving}>Save</button></div>
                      <section class="mt-7" aria-label="Project sources"><h3 class="m-0 mb-2.5 text-text text-[13px]">Context</h3><ProjectSourcesPanel projectId={activeProject.id} onSourceClick={(source) => showToast(`Source: ${source.title}`)} /></section>
                    </section>
                  {:else}<div class="text-text-muted py-4.5 border-t border-b border-border-subtle">Create or select a project to set its context.</div>{/if}
                </div>
              </div>
            {:else}
              <!-- Home = chat surface -->
              <div class="flex-1 min-h-0 flex flex-col h-full">
                <ProactiveBriefing {briefing} />
                <div class="flex-1 min-h-0 flex flex-col">
                  <Chat>
                    <div class="flex-1 min-h-0 flex flex-col justify-center gap-2">
                      <div class="text-center mb-2">
                        <div class="text-[32px] font-bold mb-1 bg-gradient-to-br from-text to-accent bg-clip-text text-transparent">Hi {app.settings.name || "there"}</div>
                        <div class="text-[22px] font-normal text-text-soft">What should Omi work on?</div>
                      </div>
                      {#if cards.length}
                        <div class="grid grid-cols-[repeat(auto-fit,minmax(min(100%,220px),280px))] justify-center gap-2.5 w-[min(920px,100%)] mx-auto">
                          {#each cards as c (c.id)}
                            <button type="button" class="text-left border border-border-subtle bg-bg-elevated rounded-2xl p-3 text-inherit cursor-pointer transition-[border-color,transform] duration-150 ease hover:border-border-focus hover:-translate-y-px disabled:cursor-default" disabled={!c.target} onclick={() => openHomeCard(c)}>
                              <div class="flex items-center gap-2 text-text-soft mb-2">
                                <MaterialIcon name={iconFor(c.kind)} size={18} />
                                <span class="text-[10px] uppercase tracking-wider">{c.kind}</span>
                                {#if c.when}<span class="ml-auto text-[11px] text-text-muted">{c.when}</span>{/if}
                              </div>
                              <div class="text-sm font-semibold">{c.title}</div>
                              <div class="mt-1 text-xs text-text-muted leading-relaxed">{c.body}</div>
                            </button>
                          {/each}
                        </div>
                      {/if}
                    </div>
                  </Chat>
                </div>
              </div>
            {/if}
        </div>
      {/key}
    </div>
  </main>

  {#if app.mobile}
    <nav class="fixed bottom-0 left-0 right-0 h-14 flex items-stretch justify-around border-t border-border-subtle bg-bg-elevated z-50" style="padding-bottom: env(safe-area-inset-bottom, 0);" aria-label="Mobile navigation">
      {#each mobileNav as item (item.id)}
        <button
          type="button"
          class={`flex-1 flex items-center justify-center border-0 bg-transparent cursor-pointer min-h-11 transition-colors duration-150 ease ${app.screen === item.id || (item.id === "more" && moreMenuOpen) ? 'text-text' : 'text-text-muted'}`}
          onclick={() => item.id === "more" ? (moreMenuOpen = !moreMenuOpen) : go(item.id as AppScreen)}
          aria-label={item.label}
          aria-current={app.screen === item.id ? "page" : undefined}
        >
          <MaterialIcon name={item.icon} size={22} />
        </button>
      {/each}
    </nav>
  {/if}

  {#if app.mobile && moreMenuOpen}
    <div class="fixed inset-0 z-[60]" onclick={() => (moreMenuOpen = false)} role="presentation">
      <div class="absolute inset-0 bg-black/40" in:fade={{ duration: 120 }}></div>
      <div class="absolute bottom-14 left-0 right-0 bg-bg-elevated border-t border-border-subtle rounded-t-2xl p-2 shadow-lg" style="padding-bottom: env(safe-area-inset-bottom, 0);" in:slide={{ duration: 200 }}>
        <div class="flex items-center justify-between px-3 py-2">
          <span class="text-sm font-medium text-text">More</span>
          <button type="button" class="border-0 bg-transparent cursor-pointer text-text-muted p-1" onclick={() => (moreMenuOpen = false)} aria-label="Close">
            <MaterialIcon name="close" size={18} />
          </button>
        </div>
        <div class="grid grid-cols-3 gap-1">
          {#each mobileMoreItems as item (item.label)}
            <button
              type="button"
              class="flex flex-col items-center gap-1.5 border-0 bg-transparent cursor-pointer rounded-lg p-3 transition-colors hover:bg-bg-element text-text-soft"
              onclick={() => { moreMenuOpen = false; if (item.screen === "settings") { openSettings(item.section ?? "general"); } else { go(item.screen); } }}
            >
              <MaterialIcon name={item.icon} size={24} />
              <span class="text-[11px]">{item.label}</span>
            </button>
          {/each}
        </div>
      </div>
    </div>
  {/if}
</div>

<Dialog bind:open={currentsHintOpen} class="!p-0" style="padding: 0; background: var(--bg-elevated); color: var(--text); border: 1px solid var(--border-subtle); box-shadow: 0 20px 48px rgb(0 0 0 / 0.45);">
  <div class="p-6">
    <h2 class="m-0 mb-1.5 text-text text-xl">Currents</h2>
    <p class="m-0 mb-3.5 text-text-muted text-[13px]">Short, timely updates Omi thinks deserve your attention.</p>
    <p class="m-0 text-text-soft text-[13px] leading-relaxed">As Omi learns about your work, this space will surface tasks, meeting follow-ups, and other essential updates when they matter.</p>
    <div class="flex justify-end gap-2 mt-4.5">
      <Button type="button" size="sm" variant="secondary" onclick={() => (currentsHintOpen = false)}>Not now</Button>
      <Button type="button" size="sm" onclick={() => { currentsHintOpen = false; app.screen = "insights"; }}>Open Insights</Button>
    </div>
  </div>
</Dialog>
