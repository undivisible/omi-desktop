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
  import { mobileNav } from "$lib/mobile-nav";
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
  let projectName = $state("");
  let projectInstructions = $state("");
  let projectSaving = $state(false);
  let draggedSidebarItem = $state<string | null>(null);
  let workspaceExpanded = $state(true);
  let memoryExpanded = $state(true);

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
  const workspaceIds = new Set(["notes", "calendar", "tasks", "focus", "projects", "research"]);
  const memoryIds = new Set(["insights", "memories", "rewind"]);
  const homeItem = $derived(sidebarNav.find((item) => item.id === "home"));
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
    return app.screen === sidebarNav.find((item) => item.id === id)?.screen;
  }

  function openSidebarItem(id: string) {
    if (id === "home") return openGeneral();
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

  function go(screen: AppScreen) {
    app.screen = screen;
    if (screen === "memories" || screen === "context") void refreshGraph();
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

<div class="workspace" class:mobile={app.mobile}>
  {#if !app.mobile}
    <aside class="sidebar" class:collapsed={app.sidebarCollapsed}>
      {#if !app.sidebarCollapsed}
        {#if homeItem}
          <button
            type="button"
            class="nav-item home"
            class:on={sidebarActive(homeItem.id)}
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

        <div class="sidebar-divider"></div>

        <div class="sidebar-section">
          <button type="button" class="group-label" onclick={toggleWorkspace} aria-expanded={workspaceExpanded}>
            <MaterialIcon name="chevron_right" size={14} class="chevron" />
            Workspace
          </button>
          {#if workspaceExpanded}
            <nav class="side-nav" aria-label="Workspace" transition:slide={{ duration: 150 }}>
              {#each workspaceItems as item (item.id)}
                <button
                  type="button"
                  class="nav-item"
                  class:on={sidebarActive(item.id)}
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

        <div class="sidebar-section">
          <button type="button" class="group-label" onclick={toggleMemory} aria-expanded={memoryExpanded}>
            <MaterialIcon name="chevron_right" size={14} class="chevron" />
            Memory
          </button>
          {#if memoryExpanded}
            <nav class="side-nav" aria-label="Memory" transition:slide={{ duration: 150 }}>
              {#each memoryItems as item (item.id)}
                <button
                  type="button"
                  class="nav-item"
                  class:on={sidebarActive(item.id)}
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
                    <span class="count">{app.nodes.length}</span>
                  {/if}
                </button>
              {/each}
            </nav>
          {/if}
        </div>

        <div class="sidebar-section chats-section">
          <div class="thread-block">
            <label class="search">
              <MaterialIcon name="search" size={15} />
              <input bind:value={app.threadQuery} placeholder="Search chats…" aria-label="Search chats" />
            </label>
            <div class="thread-list">
              {#each threads as t (t.id)}
                <div class="thread-row" class:menu-open={threadMenu === t.id}>
                  <button
                    type="button"
                    class="thread"
                    class:active={t.id === app.activeThreadId && app.screen === "dashboard"}
                    onclick={(event) => openThreadFromList(event, t.id)}
                    oncontextmenu={(event) => openThreadMenu(event, t.id)}
                    aria-haspopup="menu"
                    aria-expanded={threadMenu === t.id}
                  >
                    <div class="tt">{t.title}</div>
                    <div class="tp">{t.preview}</div>
                  </button>
                  {#if t.pinned}
                    <span class="thread-pin" aria-label="Pinned"><MaterialIcon name="push_pin" size={14} /></span>
                  {/if}
                  <button
                    type="button"
                    class="thread-archive"
                    onclick={(event) => { event.stopPropagation(); void archiveThread(t.id); }}
                    aria-label={`Archive ${t.title}`}
                    title="Archive chat"
                  >
                    <MaterialIcon name="archive" size={15} />
                  </button>
                  {#if threadMenu === t.id}
                    <div class="thread-menu" role="menu" tabindex="-1" aria-label={`Actions for ${t.title}`} onclick={(event) => event.stopPropagation()} onkeydown={(event) => event.stopPropagation()}>
                      <button type="button" role="menuitem" onclick={() => void togglePinned(t)}>{t.pinned ? "Unpin" : "Pin"}</button>
                      <button type="button" role="menuitem" onclick={() => void renameThread(t)}>Rename</button>
                      <button type="button" role="menuitem" onclick={() => void archiveThread(t.id)}>Archive</button>
                      <button type="button" role="menuitem" class="danger" onclick={() => void deleteThread(t.id)}>Delete</button>
                    </div>
                  {/if}
                </div>
              {/each}
              {#if !threads.length}
                <div class="empty-side">No chats yet</div>
              {/if}
            </div>
          </div>
        </div>
      {:else}
        <div class="sidebar-collapsed" aria-label="Collapsed sidebar">
          {#each sidebarNav as item (item.id)}
            <button
              type="button"
              class="nav-item icon-only"
              class:on={sidebarActive(item.id)}
              title={item.label}
              onclick={() => openSidebarItem(item.id)}
            >
              <MaterialIcon name={item.icon} size={22} />
            </button>
          {/each}
        </div>
      {/if}
    </aside>
  {/if}

  <main class="main" class:mobile={app.mobile}>
    <div class="stage">
      {#key app.screen}
        <div class="pane" class:settings-stage={app.screen === "settings"} in:fade={{ duration: 160 }}>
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
              <div class="list-page full"><Research /></div>
            {:else if app.screen === "notes"}
              <div class="list-page full"><Notes /></div>
            {:else if app.screen === "calendar"}
              <div class="list-page full"><Calendar /></div>
            {:else if app.screen === "devices"}
              <div class="list-page full"><OnboardingStepDevice /></div>
            {:else if app.screen === "conversations"}
              <div class="list-page full" style="padding:0">
                <Conversations />
              </div>
            {:else if app.screen === "tasks"}
              <div class="list-page full">
                <Tasks />
              </div>
            {:else if app.screen === "projects"}
              <div class="projects-page">
                <div class="projects-header"><div><h1>Projects</h1><p>Shared local context for focused work.</p></div><div class="project-create"><input bind:value={projectName} placeholder="New project" aria-label="New project name" onkeydown={(event) => { if (event.key === "Enter") void createNewProject(); }} /><button type="button" onclick={() => void createNewProject()} disabled={!projectName.trim() || projectSaving}>Create</button></div></div>
                <div class="projects-layout">
                  <div class="project-list" aria-label="Projects">
                    {#each app.projects as project (project.id)}<button type="button" class:active={project.id === app.activeProjectId} onclick={() => void selectProject(project.id)}><div class="project-card-main"><MaterialIcon name="folder" size={18} /><span>{project.name}</span></div><small>{project.files.length + project.sources.length} sources</small></button>{/each}
                    {#if !app.projects.length}<p class="project-list-empty">Create a project to give Omi shared context.</p>{/if}
                  </div>
                  {#if activeProject}
                    <section class="project-detail">
                      <header class="project-detail-header"><div><h2>{activeProject.name}</h2><p>Omi’s local context is included automatically.</p></div><div class="project-actions"><button type="button" class="project-chat" onclick={() => void chatWithProject()} disabled={projectSaving}><MaterialIcon name="chat" size={16} /> Chat</button><button type="button" class="project-add-source" onclick={() => void addFilesToProject()} disabled={projectSaving}><MaterialIcon name="add" size={16} /> Add source</button></div></header>
                      <div class="project-summary"><div><strong>{activeProject.files.length + activeProject.sources.length}</strong><span>sources</span></div><div><strong>Local</strong><span>files and embeddings stay on this device</span></div></div>
                      <label for="project-instructions">Project instructions</label>
                      <textarea id="project-instructions" bind:value={projectInstructions} placeholder="How should Omi use this project’s context?"></textarea>
                      <div class="project-instructions-footer"><span>Applied before project context.</span><button type="button" class="project-save" onclick={() => void saveProjectInstructions()} disabled={projectSaving}>Save</button></div>
                      <section class="project-context" aria-label="Project sources"><h3>Context</h3><ProjectSourcesPanel projectId={activeProject.id} onSourceClick={(source) => showToast(`Source: ${source.title}`)} /></section>
                    </section>
                  {:else}<div class="project-empty">Create or select a project to set its context.</div>{/if}
                </div>
              </div>
            {:else}
              <!-- Home = chat surface -->
              <div class="home-chat">
                <ProactiveBriefing {briefing} />
                <div class="chat-wrap" class:empty={app.chat.length === 0}>
                  <Chat>
                    <div class="empty-home-content">
                      <div class="home-hero">
                        <div class="greeting">Hi {app.settings.name || "there"}</div>
                        <div class="question">What should Omi work on?</div>
                      </div>
                      {#if cards.length}
                        <div class="cards">
                          {#each cards as c (c.id)}
                            <button type="button" class="card" disabled={!c.target} onclick={() => openHomeCard(c)}>
                              <div class="card-top">
                                <MaterialIcon name={iconFor(c.kind)} size={18} />
                                <span class="kind">{c.kind}</span>
                                {#if c.when}<span class="when">{c.when}</span>{/if}
                              </div>
                              <div class="card-title">{c.title}</div>
                              <div class="card-body">{c.body}</div>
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
    <nav class="mobile-tab-bar" aria-label="Mobile navigation">
      {#each mobileNav as item (item.id)}
        <button
          type="button"
          class="mobile-tab"
          class:on={app.screen === item.id || (item.id === "dashboard" && app.screen === "dashboard")}
          onclick={() => item.id === "settings" ? openSettings() : go(item.id)}
          aria-label={item.label}
          aria-current={app.screen === item.id ? "page" : undefined}
        >
          <MaterialIcon name={item.icon} size={22} />
        </button>
      {/each}
    </nav>
  {/if}
</div>

<Dialog bind:open={currentsHintOpen} class="!p-0" style="padding: 0; background: var(--bg-elevated); color: var(--text); border: 1px solid var(--border-subtle); box-shadow: 0 20px 48px rgb(0 0 0 / 0.45);">
  <div class="currents-explainer">
    <h2>Currents</h2>
    <p class="currents-summary">Short, timely updates Omi thinks deserve your attention.</p>
    <p>As Omi learns about your work, this space will surface tasks, meeting follow-ups, and other essential updates when they matter.</p>
    <div class="currents-actions">
      <Button type="button" size="sm" variant="secondary" onclick={() => (currentsHintOpen = false)}>Not now</Button>
      <Button type="button" size="sm" onclick={() => { currentsHintOpen = false; app.screen = "insights"; }}>Open Insights</Button>
    </div>
  </div>
</Dialog>

<style>
  .sidebar-section {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .sidebar-section + .sidebar-section {
    border-top: 1px solid var(--border-subtle);
  }
  .chats-section {
    flex: 1;
    min-height: 0;
  }
  .sidebar-section:first-of-type {
    margin-top: 4px;
  }
  .sidebar-section {
    margin-top: 8px;
    margin-bottom: 8px;
  }
  .sidebar-divider {
    height: 1px;
    margin: 4px 10px;
    background: var(--border-subtle);
  }
  .group-label {
    display: flex;
    align-items: center;
    gap: 4px;
    width: 100%;
    padding: 6px 10px;
    margin: 0;
    border: 0;
    background: transparent;
    color: var(--text-muted);
    font: inherit;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    text-align: left;
    cursor: pointer;
    user-select: none;
    transition: color 120ms ease;
  }
  .group-label:hover {
    color: var(--text);
  }
  .group-label :global(.material-symbols-outlined) {
    transition: transform 200ms ease;
    font-size: 14px;
    width: 14px;
    height: 14px;
  }
  .group-label[aria-expanded="true"] :global(.chevron) {
    transform: rotate(90deg);
  }
  .workspace {
    flex: 1;
    min-height: 0;
    display: flex;
    background: var(--bg);
    color: var(--text);
    font-family: var(--font);
  }
  .sidebar {
    width: 260px;
    flex: 0 0 260px;
    border-right: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    display: flex;
    flex-direction: column;
    min-height: 0;
    transition: width 200ms ease, flex-basis 200ms ease;
  }
  .sidebar.collapsed {
    width: 64px;
    flex: 0 0 64px;
  }
  .sidebar-collapsed {
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 8px 0;
    gap: 4px;
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
  .side-nav {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 0 8px;
  }
  .side-nav .nav-item {
    border-radius: 6px;
    margin: 0;
    padding: 8px 10px;
  }
  .nav-item {
    display: flex;
    align-items: center;
    gap: 10px;
    border: 0;
    background: transparent;
    color: var(--text-soft);
    border-radius: 0;
    padding: 10px 10px;
    margin: 0;
    font: inherit;
    font-size: 13px;
    font-weight: 500;
    cursor: pointer;
    text-align: left;
    transition:
      background var(--dur-fast) var(--ease-soft),
      color var(--dur-fast) var(--ease-soft);
  }
  .nav-item:hover {
    background: var(--bg-element);
    color: var(--text);
  }
  .nav-item.on {
    background: var(--bg-active);
    color: var(--text);
  }
  .nav-item.home {
    margin: 2px 0 4px;
  }
  .nav-item.icon-only {
    justify-content: center;
    width: 48px;
    height: 44px;
    padding: 0;
    border-radius: 8px;
  }
  .count {
    margin-left: auto;
    font-size: 11px;
    color: var(--text-muted);
  }
  .thread-block {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .project-list button, .project-save, .project-create button, .project-add-source {
    border: 0;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    font: inherit;
    font-size: 12px;
  }
  .project-list button:hover, .project-list button.active, .project-save:hover, .project-create button:hover { background: var(--bg-active); color: var(--text); }
  .project-create { display: flex; gap: 8px; align-items: center; }
  .project-create input, .project-detail textarea {
    min-width: 0;
    width: 100%;
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    color: var(--text);
    font: inherit;
    font-size: 13px;
    padding: 8px 10px;
  }
  .project-create button { padding: 8px 10px; background: var(--bg-element); color: var(--text); }
  .project-list { display: flex; flex-direction: column; min-height: 180px; }
  .project-list button { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 12px; text-align: left; border-radius: 8px; margin-bottom: 4px; background: transparent; transition: background 120ms ease; }
  .project-list button:hover, .project-list button.active { background: var(--bg-active); }
  .project-card-main { display: flex; align-items: center; gap: 10px; min-width: 0; }
  .project-card-main :global(svg) { color: var(--text-muted); }
  .project-list button span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text); }
  .project-list button small { flex: 0 0 auto; color: var(--text-muted); font-size: 11px; }
  .project-list-empty { margin: 0; padding: 12px; color: var(--text-muted); font-size: 12px; line-height: 1.5; }
  .project-detail textarea { min-height: 112px; resize: vertical; line-height: 1.5; }
  .projects-page { height: 100%; overflow: auto; padding: 36px clamp(24px, 5vw, 72px); }
  .projects-header { display: flex; align-items: flex-end; justify-content: space-between; gap: 24px; max-width: 1120px; margin: 0 auto 28px; }
  .projects-header h1, .project-detail h2 { margin: 0; font-size: 22px; letter-spacing: -0.02em; }
  .projects-header p, .project-detail-header p { margin: 6px 0 0; color: var(--text-muted); font-size: 13px; }
  .projects-layout { display: grid; grid-template-columns: minmax(200px, 260px) minmax(0, 720px); gap: 40px; max-width: 1120px; margin: 0 auto; }
  .projects-layout .project-list { margin: 0; border-top: 1px solid var(--border-subtle); border-bottom: 1px solid var(--border-subtle); }
  .project-detail { min-width: 0; }
  .project-detail-header { display: flex; align-items: flex-start; justify-content: space-between; gap: 20px; padding-bottom: 24px; border-bottom: 1px solid var(--border-subtle); }
  .project-actions { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .project-chat, .project-add-source { display: inline-flex; align-items: center; gap: 6px; padding: 8px 10px; border: 0; font: inherit; font-size: 12px; cursor: pointer; }
  .project-chat { background: var(--bg-active); color: var(--text); }
  .project-chat:hover { background: var(--bg-element); }
  .project-add-source { background: var(--text); color: var(--bg); }
  .project-chat:disabled, .project-add-source:disabled { opacity: 0.5; cursor: default; }
  .project-summary { display: flex; gap: 28px; padding: 20px 0; border-bottom: 1px solid var(--border-subtle); }
  .project-summary div { display: grid; gap: 2px; }
  .project-summary strong { font-size: 14px; color: var(--text); }
  .project-summary span { color: var(--text-muted); font-size: 12px; }
  .project-detail label { display: block; margin: 24px 0 8px; color: var(--text); font-size: 13px; font-weight: 600; }
  .project-instructions-footer { display: flex; justify-content: space-between; align-items: center; gap: 16px; margin-top: 8px; }
  .project-instructions-footer span { color: var(--text-muted); font-size: 12px; }
  .project-save { padding: 7px 10px; background: var(--bg-element); color: var(--text); }
  .project-context { margin-top: 28px; }
  .project-context h3 { margin: 0 0 10px; color: var(--text); font-size: 13px; }
  .project-empty { color: var(--text-muted); padding: 18px 0; border-top: 1px solid var(--border-subtle); border-bottom: 1px solid var(--border-subtle); }
  @media (max-width: 720px) {
    .projects-page { padding: 24px 16px; }
    .projects-header, .project-detail-header { align-items: flex-start; flex-direction: column; }
    .projects-layout { grid-template-columns: 1fr; gap: 28px; }
  }
  .search {
    margin: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 10px;
    border-radius: 0;
    background: transparent;
    border: 0;
    border-bottom: 1px solid var(--border-subtle);
    color: var(--text-muted);
    transition: background 120ms ease;
  }
  .search:hover {
    background: rgba(255, 255, 255, 0.04);
  }
  .search:focus-within {
    background: rgba(255, 255, 255, 0.06);
  }
  .search input {
    flex: 1;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: 12px;
  }
  .thread-list {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 0;
  }
  .thread-row {
    position: relative;
    margin: 0;
    border-radius: 0;
  }
  .thread {
    width: 100%;
    text-align: left;
    border: 0;
    border-radius: 0;
    padding: 10px;
    background: transparent;
    color: inherit;
    cursor: pointer;
    font: inherit;
    transition: background var(--dur-fast) var(--ease-soft);
  }
  .thread:hover {
    background: var(--bg-element);
  }
  .thread.active {
    background: var(--bg-active);
  }
  .thread-pin {
    position: absolute;
    top: 11px;
    right: 10px;
    display: grid;
    color: var(--text-muted);
    pointer-events: none;
  }
  .thread-archive {
    position: absolute;
    top: 50%;
    right: 5px;
    display: grid;
    width: 24px;
    height: 24px;
    place-items: center;
    transform: translateY(-50%);
    border: 0;
    border-radius: 4px;
    background: var(--bg-active);
    color: var(--text-muted);
    cursor: pointer;
    opacity: 0;
  }
  .thread-row:hover .thread-archive,
  .thread-row:focus-within .thread-archive,
  .thread-row.menu-open .thread-archive {
    opacity: 1;
  }
  .thread-row:hover .thread-pin,
  .thread-row:focus-within .thread-pin,
  .thread-row.menu-open .thread-pin {
    opacity: 0;
  }
  .thread-archive:hover,
  .thread-archive:focus-visible {
    color: var(--text);
    background: var(--bg-element);
    outline: none;
  }
  .thread-menu {
    position: absolute;
    z-index: 2;
    top: calc(100% + 2px);
    right: 4px;
    min-width: 128px;
    padding: 4px;
    border: 1px solid var(--border-subtle);
    border-radius: var(--radius);
    background: var(--bg-elevated);
    box-shadow: 0 10px 26px rgba(0, 0, 0, 0.32);
  }
  .thread-menu button {
    width: 100%;
    padding: 6px 8px;
    border: 0;
    border-radius: 4px;
    background: transparent;
    color: inherit;
    cursor: pointer;
    font: inherit;
    font-size: 12px;
    text-align: left;
  }
  .thread-menu button:hover,
  .thread-menu button:focus-visible {
    background: var(--bg-element);
    outline: none;
  }
  .thread-menu .danger {
    color: var(--danger);
  }
  .tt {
    display: flex;
    align-items: center;
    gap: 3px;
    font-size: 12px;
    font-weight: 600;
  }
  .tp {
    font-size: 11px;
    color: var(--text-muted);
    margin-top: 2px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .empty-side {
    padding: 12px;
    color: var(--text-muted);
    font-size: 12px;
  }
  .main {
    flex: 1;
    min-width: 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .stage {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .pane {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: auto;
    padding: var(--pane-inset);
    /* prevent out-transition layout jump: only fade in */
    will-change: opacity;
  }
  .pane.settings-stage {
    padding: 0;
  }
  .home-chat {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    height: 100%;
  }
  .empty-home-content {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 8px;
  }
  .home-hero {
    text-align: center;
    padding-top: 0;
    margin-bottom: 8px;
  }
  .greeting {
    font-size: 32px;
    font-weight: 700;
    margin-bottom: 4px;
    background: linear-gradient(135deg, var(--text) 0%, var(--accent) 100%);
    -webkit-background-clip: text;
    -webkit-text-fill-color: transparent;
    background-clip: text;
  }
  .question {
    font-size: 22px;
    font-weight: 400;
    color: var(--text-soft);
  }
  .cards {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 220px), 280px));
    justify-content: center;
    gap: 10px;
    width: min(920px, 100%);
    margin: 0 auto;
  }
  .card {
    text-align: left;
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    border-radius: var(--radius-lg);
    padding: 12px;
    color: inherit;
    font: inherit;
    cursor: pointer;
    transition:
      border-color var(--dur-fast) var(--ease-soft),
      transform var(--dur-fast) var(--ease-soft);
  }
  .card:hover {
    border-color: var(--border-focus);
    transform: translateY(-1px);
  }
  .card-top {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--text-soft);
    margin-bottom: 8px;
  }
  .kind {
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }
  .when {
    margin-left: auto;
    font-size: 11px;
    color: var(--text-muted);
  }
  .card-title {
    font-size: 14px;
    font-weight: 600;
  }
  .card-body {
    margin-top: 4px;
    font-size: 12px;
    color: var(--text-muted);
    line-height: 1.4;
  }
  .currents-explainer p {
    margin: 0;
    color: var(--text-soft);
    font-size: 13px;
    line-height: 1.5;
  }
  .currents-explainer {
    padding: 24px;
  }
  .currents-explainer h2 {
    margin: 0 0 6px;
    color: var(--text);
    font-size: 20px;
  }
  .currents-explainer .currents-summary {
    margin-bottom: 14px;
    color: var(--text-muted);
  }
  .currents-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 18px;
  }
  .chat-wrap {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .chat-wrap.empty {
    /* keep composer anchored bottom even with empty messages */
    flex: 1;
    min-height: 0;
  }
  .list-page {
    max-width: 720px;
  }
  .list-page.full {
    flex: 1;
    min-height: 0;
    max-width: none;
    display: flex;
    flex-direction: column;
  }
  .workspace.mobile {
    flex-direction: column;
  }
  .main.mobile {
    flex: 1;
    min-height: 0;
    padding-bottom: 56px;
  }
  .main.mobile .pane {
    padding: 8px;
  }
  .main.mobile .pane.settings-stage {
    padding: 0;
  }
  .mobile-tab-bar {
    position: fixed;
    bottom: 0;
    left: 0;
    right: 0;
    height: 56px;
    flex: 0 0 56px;
    display: flex;
    align-items: stretch;
    justify-content: space-around;
    border-top: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    z-index: 50;
    padding-bottom: env(safe-area-inset-bottom, 0);
  }
  .mobile-tab {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    border: 0;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    min-height: 44px;
    transition: color var(--dur-fast) var(--ease-soft);
  }
  .mobile-tab.on {
    color: var(--text);
  }
</style>
