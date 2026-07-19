<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import { Switch } from "kumo-svelte";
  import {
    app,
    seedHomeCardsFromMemory,
    showToast,
    type AppScreen,
    type SettingsSection,
    type TimelineView,
    type WorkspaceView,
    type ChatMode,
  } from "$lib/app.svelte";
  import { isPlaceholderThread } from "$lib/thread-placeholders";
  import { fade, slide } from "svelte/transition";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import TopBar from "$lib/components/TopBar.svelte";
  import Omnibar from "$lib/components/Omnibar.svelte";
  import Rewind from "$lib/components/Rewind.svelte";
  import Chat from "./Chat.svelte";
  import Notes from "./Notes.svelte";
  import Calendar from "./Calendar.svelte";
  import ProjectSourcesPanel from "./ProjectSourcesPanel.svelte";
  import Conversations from "./Conversations.svelte";
  import Memories from "./Memories.svelte";
  import LocationMap from "./LocationMap.svelte";
  import Settings from "./Settings.svelte";
  import {
    defaultSettings,
    getChatThreads,
    createChatThread,
    renameChatThread,
    deleteChatThread,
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
    setChatThreadPersonality,
    setChatThreadPinned,
    type LocationMemory,
  } from "$lib/tauri";
  import { open } from "@tauri-apps/plugin-dialog";
  import { getProactiveBriefing, type ProactiveBriefing as ProactiveBriefingData } from "$lib/proactive-briefing";
  import { crispNotificationBody, newCrispMessages } from "$lib/crisp";
  import { trialNudge, trialNudgeMessage } from "$lib/trial";
  import { listen } from "@tauri-apps/api/event";
  import { isPermissionGranted, sendNotification } from "@tauri-apps/plugin-notification";

  let briefing = $state<ProactiveBriefingData | null>(null);
  let unlistenBriefing: (() => void) | undefined;
  let projectName = $state("");
  let projectInstructions = $state("");
  let projectSaving = $state(false);
  let locationMemories = $state<LocationMemory[]>([]);

  let newCompanionName = $state("");
  let editingCompanionId = $state("");
  let editingCompanionTitle = $state("");
  let editingCompanionPersonality = $state("");
  let editingCompanionDescription = $state("");
  let editingCompanionScenario = $state("");
  let editingCompanionGreeting = $state("");
  let editingCompanionExamples = $state("");
  let editingCompanionPinned = $state(false);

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
    } catch {}
  }

  $effect(() => {
    if (app.screen !== "timeline" || app.timelineView !== "memories") return;
    const interval = window.setInterval(() => void refreshGraph(), 8000);
    return () => clearInterval(interval);
  });

  onMount(() => {
    void hydrateWorkspace();
    void listen("proactive-briefing", () => {
      void getProactiveBriefing().then((next) => { briefing = next; }).catch(() => {});
    }).then((unlisten) => { unlistenBriefing = unlisten; });
    const onKey = (e: KeyboardEvent) => {
      const meta = e.metaKey || e.ctrlKey;
      if (!meta) return;
      if (e.key === "n" || e.key === "N") {
        e.preventDefault();
        void newChat();
      } else if (e.key === ",") {
        e.preventDefault();
        openSettings("profile");
      } else if (e.key === "1") {
        e.preventDefault();
        go("chat");
      } else if (e.key === "2") {
        e.preventDefault();
        go("timeline");
      } else if (e.key === "3") {
        e.preventDefault();
        go("workspace");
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
    unlistenBriefing?.();
  });

  async function hydrateWorkspace() {
    try {
      app.settings.languages = [...new Set((app.settings.languages || []).map((l) => l === "Chinese" ? "Chinese (Simplified)" : l))];
      const storedThreads = await getChatThreads();
      let legacyCompanions: { id: string }[] = [];
      try {
        const stored = JSON.parse(localStorage.getItem("omi_companions") || "[]");
        if (Array.isArray(stored)) legacyCompanions = stored.filter((item): item is { id: string } => typeof item === "object" && item !== null && "id" in item && typeof item.id === "string");
      } catch {}
      const companionIds = new Set([app.settings.companionThreadId || "t-companion", ...legacyCompanions.map((companion) => companion.id)]);
      await Promise.all(storedThreads
        .filter((thread) => thread.id !== "t-companion" && !thread.is_companion && companionIds.has(thread.id))
        .map((thread) => createChatThread(thread.id, thread.title, true)));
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
          isCompanion: thread.is_companion || companionIds.has(thread.id),
          personality: thread.personality,
        }));
      app.companionThreadId = app.settings.companionThreadId || "t-companion";
      app.companionThreads = app.threads.filter((thread) => thread.isCompanion).map((thread) => ({ id: thread.id, title: thread.title, personality: thread.personality || "" }));
      const generalThread = app.threads.find((thread) => !thread.isCompanion);
      app.activeThreadId = generalThread?.id || "";
      app.projects = await listProjects();
      app.chat = generalThread?.messages || [];
      await refreshGraph();
      try { await getMemoryPath(); } catch {}
      try { briefing = await getProactiveBriefing(); } catch { briefing = null; }
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Failed to load");
    }
  }

  type SettingsWithKeys = typeof app.settings & {
    providerKeys?: Record<string, { key: string; endpoint?: string; model?: string }>;
  };

  const activeProject = $derived(app.projects.find((project) => project.id === app.activeProjectId));

  const visibleProjects = $derived(
    app.projects.filter((project) => {
      const q = app.globalSearchQuery.trim().toLowerCase();
      if (!q) return true;
      return project.name.toLowerCase().includes(q);
    }),
  );

  async function newChat(companion = false) {
    if (companion && app.companionThreadId && app.threads.some((thread) => thread.id === app.companionThreadId)) {
      openThread(app.companionThreadId);
      return;
    }
    const id = `t-${Date.now()}`;
    const thread = { id, title: companion ? "Companion" : "New chat", preview: "Empty", updatedAt: Date.now(), messages: [], embeds: [], pinned: false, projectId: companion ? null : app.activeProjectId || null, isCompanion: companion };
    try { await createChatThread(id, thread.title, companion); } catch (err) { showToast(err instanceof Error ? err.message : "Could not create chat"); return; }
    if (thread.projectId) await linkProjectChat(thread.projectId, id);
    app.threads = [thread, ...app.threads];
    app.activeThreadId = id;
    app.chat = [];
    app.chatMode = companion ? "companion" : "chat";
    if (companion) {
      app.companionThreadId = id;
      app.settings.companionThreadId = id;
      await saveSettings(app.settings);
    }
    app.screen = "chat";
  }

  function openThread(id: string) {
    const t = app.threads.find((x) => x.id === id);
    const isCompanion = t?.isCompanion || id === app.companionThreadId;
    if (isCompanion && t?.personality !== undefined) {
      app.companionThreads = app.companionThreads.some((c) => c.id === t.id)
        ? app.companionThreads.map((c) => (c.id === t.id ? { ...c, personality: t.personality || c.personality } : c))
        : [...app.companionThreads, { id: t.id, title: t.title, personality: t.personality || "" }];
    }
    app.chatMode = isCompanion ? "companion" : "chat";
    app.activeThreadId = id;
    app.chat = t?.messages ?? [];
    app.screen = "chat";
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
    if (app.activeProjectId === id) {
      app.activeProjectId = "";
      projectInstructions = "";
      return;
    }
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

  async function refreshLocationMemories() {
    if (!app.settings.authToken) return;
    try {
      const result = await listLocationMemories(app.settings.authToken);
      locationMemories = result.memories;
    } catch {}
  }

  function go(screen: AppScreen) {
    app.screen = screen;
    if (screen === "timeline" && app.timelineView === "memories") void refreshGraph();
    if (screen === "timeline" && app.timelineView === "location") void refreshLocationMemories();
  }

  function openSettings(section: SettingsSection = "profile") {
    app.settingsSection = section;
    app.screen = "settings";
  }

  function setChatMode(mode: ChatMode) {
    app.chatMode = mode;
    if (mode === "companion") {
      if (app.companionThreadId && app.threads.some((thread) => thread.id === app.companionThreadId)) openThread(app.companionThreadId);
      else void newChat(true);
    }
  }

  function personalityProfile(personality: string) {
    const match = personality.match(/^Description:\n([\s\S]*?)\n\nPersonality:\n([\s\S]*?)\n\nScenario:\n([\s\S]*?)\n\nFirst message:\n([\s\S]*?)\n\nExample dialogue:\n([\s\S]*)$/);
    return match
      ? { description: match[1], personality: match[2], scenario: match[3], greeting: match[4], examples: match[5] }
      : { description: "", personality, scenario: "", greeting: "", examples: "" };
  }

  function profilePersonality(description: string, personality: string, scenario: string, greeting: string, examples: string) {
    return `Description:\n${description.trim()}\n\nPersonality:\n${personality.trim()}\n\nScenario:\n${scenario.trim()}\n\nFirst message:\n${greeting.trim()}\n\nExample dialogue:\n${examples.trim()}`;
  }

  async function createCompanion() {
    const name = newCompanionName.trim();
    if (!name) return;
    const personality = "";
    const id = `t-${Date.now()}`;
    try {
      await createChatThread(id, name, true);
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Could not create companion");
      return;
    }
    void setChatThreadPersonality(id, personality).catch(() => {});
    const thread = { id, title: name, preview: "Empty", updatedAt: Date.now(), messages: [], embeds: [], pinned: false, projectId: null, isCompanion: true, personality };
    app.threads = [thread, ...app.threads];
    app.companionThreads = [...app.companionThreads, { id, title: name, personality }];
    newCompanionName = "";
  }

  function startEditCompanion(companion: { id: string; title: string; personality: string }) {
    const profile = personalityProfile(companion.personality);
    editingCompanionId = companion.id;
    editingCompanionTitle = companion.title;
    editingCompanionDescription = profile.description;
    editingCompanionPersonality = profile.personality;
    editingCompanionScenario = profile.scenario;
    editingCompanionGreeting = profile.greeting;
    editingCompanionExamples = profile.examples;
    editingCompanionPinned = app.threads.find((thread) => thread.id === companion.id)?.pinned ?? false;
  }

  function cancelEditCompanion() {
    editingCompanionId = "";
    editingCompanionTitle = "";
    editingCompanionPersonality = "";
    editingCompanionDescription = "";
    editingCompanionScenario = "";
    editingCompanionGreeting = "";
    editingCompanionExamples = "";
    editingCompanionPinned = false;
  }

  async function saveEditCompanion() {
    const id = editingCompanionId;
    if (!id) return;
    const title = editingCompanionTitle.trim();
    if (!title) return;
    const personality = profilePersonality(editingCompanionDescription, editingCompanionPersonality, editingCompanionScenario, editingCompanionGreeting, editingCompanionExamples);
    app.companionThreads = app.companionThreads.map((c) => (c.id === id ? { ...c, title, personality } : c));
    app.threads = app.threads.map((t) => (t.id === id ? { ...t, title, personality, pinned: editingCompanionPinned } : t));
    void setChatThreadPersonality(id, personality).catch(() => {});
    void setChatThreadPinned(id, editingCompanionPinned).catch(() => {});
    try {
      await renameChatThread(id, title);
    } catch {}
    editingCompanionId = "";
    editingCompanionTitle = "";
    editingCompanionPersonality = "";
    editingCompanionDescription = "";
    editingCompanionScenario = "";
    editingCompanionGreeting = "";
    editingCompanionExamples = "";
    editingCompanionPinned = false;
  }

  async function deleteCompanion(id: string) {
    const wasActive = app.activeThreadId === id;
    app.companionThreads = app.companionThreads.filter((c) => c.id !== id);
    app.threads = app.threads.filter((t) => t.id !== id);
    if (wasActive) {
      app.activeThreadId = "";
      app.chat = [];
      app.chatMode = "chat";
    }
    try {
      await deleteChatThread(id);
    } catch {}
  }
</script>

<div class="flex flex-col flex-1 min-h-0 bg-bg text-text font-sans">
  <TopBar />

  <main class="flex-1 min-h-0 flex flex-col min-w-0">
    <div class="relative flex-1 min-h-0">
      {#key app.screen}
        <div class="absolute inset-0 flex flex-col min-h-0 overflow-auto" in:fade={{ duration: 160 }}>
          {#if app.screen === "settings"}
            <Settings />
          {:else if app.screen === "chat"}
            <Chat />
          {:else if app.screen === "timeline"}
            {#if app.timelineView === "conversations"}
              <div class="flex-1 min-h-0 max-w-none flex flex-col p-0"><Conversations /></div>
            {:else if app.timelineView === "rewind"}
              <div class="flex-1 min-h-0 flex flex-col"><Rewind /></div>
            {:else if app.timelineView === "memories"}
              <div class="flex-1 min-h-0 flex flex-col"><Memories /></div>
            {:else if app.timelineView === "location"}
              <div class="flex-1 min-h-0 max-w-none flex flex-col"><LocationMap memories={locationMemories} authToken={app.settings.authToken} /></div>
            {/if}
          {:else if app.screen === "workspace"}
            {#if app.workspaceView === "projects"}
              <div class="h-full overflow-auto py-9 px-[clamp(24px,5vw,72px)] max-[720px]:py-6 max-[720px]:px-4">
                <div class="flex flex-col gap-2 max-w-[1120px] mx-auto" aria-label="Projects">
                  {#each visibleProjects as project (project.id)}
                    <section class="rounded-xl border border-border-subtle bg-bg-elevated shadow-[0_1px_2px_rgba(0,0,0,0.16)]">
                      <button type="button" class="flex w-full items-center justify-between gap-3 p-4 text-left border-0 rounded-xl bg-transparent cursor-pointer hover:bg-bg-active transition-colors duration-150" aria-expanded={project.id === app.activeProjectId} onclick={() => void selectProject(project.id)}>
                        <span class="flex items-center gap-2.5 min-w-0"><MaterialIcon name="folder" size={18} class="text-text-muted" /><span class="overflow-hidden text-ellipsis whitespace-nowrap text-sm text-text">{project.name}</span></span>
                        <span class="flex items-center gap-3 flex-none"><small class="text-text-muted text-[11px]">{project.files.length + project.sources.length} sources</small><MaterialIcon name={project.id === app.activeProjectId ? "expand_less" : "expand_more"} size={18} class="text-text-muted" /></span>
                      </button>
                      {#if project.id === app.activeProjectId}
                        <div in:slide={{ duration: 160 }} out:slide={{ duration: 120 }} class="px-4 pb-4 border-t border-border-subtle">
                          <div class="flex items-start justify-between gap-5 py-5 max-[720px]:flex-col max-[720px]:items-start">
                            <div><p class="m-0 text-text-muted text-[13px]">Omi's local context is included automatically.</p></div>
                            <div class="flex items-center gap-2 flex-wrap">
                              <button type="button" class="inline-flex items-center gap-1.5 py-2 px-2.5 border-0 text-xs cursor-pointer rounded-lg bg-bg-active text-text hover:bg-bg-element disabled:opacity-50 disabled:cursor-default" onclick={() => void chatWithProject()} disabled={projectSaving}><MaterialIcon name="chat" size={16} /> Chat</button>
                              <button type="button" class="inline-flex items-center gap-1.5 py-2 px-2.5 border-0 text-xs cursor-pointer rounded-lg bg-text text-bg hover:opacity-90 disabled:opacity-50 disabled:cursor-default" onclick={() => void addFilesToProject()} disabled={projectSaving}><MaterialIcon name="add" size={16} /> Add source</button>
                            </div>
                          </div>
                          <div class="flex gap-7 py-4 border-y border-border-subtle">
                            <div class="grid gap-0.5"><strong class="text-sm text-text">{project.files.length + project.sources.length}</strong><span class="text-text-muted text-xs">sources</span></div>
                            <div class="grid gap-0.5"><strong class="text-sm text-text">Local</strong><span class="text-text-muted text-xs">files and embeddings stay on this device</span></div>
                          </div>
                          <label for="project-instructions" class="block mt-5 mb-2 text-text text-[13px] font-semibold">Project instructions</label>
                          <textarea id="project-instructions" bind:value={projectInstructions} placeholder="How should Omi use this project's context?" class="min-w-0 w-full min-h-[112px] resize-y leading-relaxed border border-border-subtle bg-bg-element text-text text-[13px] py-2 px-2.5 rounded-lg outline-none focus:ring-1 focus:ring-text-muted"></textarea>
                          <div class="flex justify-between items-center gap-4 mt-2"><span class="text-text-muted text-xs">Applied before project context.</span><button type="button" class="py-1.5 px-2.5 bg-bg-element text-text text-xs border-0 rounded-lg cursor-pointer hover:bg-bg-active disabled:opacity-50 disabled:cursor-default" onclick={() => void saveProjectInstructions()} disabled={projectSaving}>Save</button></div>
                          <section class="mt-6" aria-label="Project sources"><h3 class="m-0 mb-2.5 text-text text-[13px]">Context</h3><ProjectSourcesPanel projectId={project.id} onSourceClick={(source) => showToast(`Source: ${source.title}`)} /></section>
                        </div>
                      {/if}
                    </section>
                  {:else}<div class="rounded-xl border border-border-subtle bg-bg-elevated p-5 text-text-muted shadow-[0_1px_2px_rgba(0,0,0,0.16)]">{app.globalSearchQuery ? "No matching projects." : "Create a project to give Omi shared context."}</div>{/each}
                  <div class="flex w-full items-center gap-2 rounded-xl border border-border-subtle bg-bg-elevated p-1.5 shadow-[0_1px_2px_rgba(0,0,0,0.16)]">
                    <input bind:value={projectName} placeholder="New project" aria-label="New project name" onkeydown={(event) => { if (event.key === "Enter") void createNewProject(); }} class="min-w-0 flex-1 border-0 bg-transparent text-text text-[13px] py-2 px-1 outline-none placeholder:text-text-muted" />
                    <button type="button" onclick={() => void createNewProject()} disabled={!projectName.trim() || projectSaving} class="py-2 px-3 bg-text text-bg text-xs border-0 rounded-lg cursor-pointer hover:opacity-90 disabled:opacity-50 disabled:cursor-default">Create</button>
                  </div>
                </div>
              </div>
            {:else if app.workspaceView === "notes"}
              <div class="flex-1 min-h-0 max-w-none flex flex-col"><Notes /></div>
            {:else if app.workspaceView === "calendar"}
              <div class="flex-1 min-h-0 max-w-none flex flex-col"><Calendar /></div>
            {:else if app.workspaceView === "companions"}
              <div class="h-full overflow-auto py-9 px-[clamp(24px,5vw,72px)] max-[720px]:py-6 max-[720px]:px-4">
                <div class="max-w-[1120px] mx-auto">
                  <div class="flex flex-col gap-2 min-h-[180px] m-0" aria-label="Companions">
                    {#each app.companionThreads as companion (companion.id)}
                      <section class="rounded-xl border border-border-subtle bg-bg-elevated shadow-[0_1px_2px_rgba(0,0,0,0.16)]">
                        <div class="flex items-center gap-1.5 p-2">
                          <button type="button" class="inline-flex size-9 items-center justify-center shrink-0 border-0 rounded-lg bg-transparent text-text-muted cursor-pointer hover:bg-bg-active hover:text-text" onclick={() => openThread(companion.id)} aria-label={`Chat with ${companion.title}`} title="Chat"><MaterialIcon name="chat" size={17} /></button>
                          <button
                            type="button"
                            class="flex flex-1 min-w-0 items-center justify-between gap-3 p-2 text-left border-0 rounded-lg bg-transparent cursor-pointer hover:bg-bg-active transition-colors duration-150"
                            aria-expanded={editingCompanionId === companion.id}
                            onclick={() => editingCompanionId === companion.id ? cancelEditCompanion() : startEditCompanion(companion)}
                          >
                            <span class="min-w-0 text-sm text-text truncate">{companion.title}</span>
                            <MaterialIcon name={editingCompanionId === companion.id ? "expand_less" : "expand_more"} size={18} class="flex-none text-text-muted" />
                          </button>
                        </div>
                        {#if editingCompanionId === companion.id}
                          <form
                            in:slide={{ duration: 160 }} out:slide={{ duration: 120 }}
                            onsubmit={(event) => { event.preventDefault(); void saveEditCompanion(); }}
                            class="flex flex-col gap-4 px-4 pb-4 pt-4 border-t border-border-subtle"
                          >
                            <label class="grid gap-1.5 text-[12px] font-medium text-text-muted">Name
                            <input
                              type="text"
                              bind:value={editingCompanionTitle}
                              class="min-w-0 w-full border border-border-subtle bg-bg-element text-text text-[13px] py-1.5 px-2 rounded-lg outline-none focus:ring-1 focus:ring-text-muted"
                            />
                            </label>
                            <div class="grid gap-3 min-[620px]:grid-cols-2">
                              <label class="grid gap-1.5 text-[12px] font-medium text-text-muted">Description
                              <textarea
                                bind:value={editingCompanionDescription}
                                placeholder="Who is this companion?"
                                class="min-w-0 w-full min-h-[64px] resize-y border border-border-subtle bg-bg-element text-text text-[13px] py-1.5 px-2 rounded-lg outline-none focus:ring-1 focus:ring-text-muted"
                              ></textarea>
                              </label>
                              <label class="grid gap-1.5 text-[12px] font-medium text-text-muted">Personality
                            <textarea
                              bind:value={editingCompanionPersonality}
                              placeholder="Traits, voice, and boundaries"
                              class="min-w-0 w-full min-h-[64px] resize-y border border-border-subtle bg-bg-element text-text text-[13px] py-1.5 px-2 rounded-lg outline-none focus:ring-1 focus:ring-text-muted"
                            ></textarea>
                            </label>
                            </div>
                            <label class="grid gap-1.5 text-[12px] font-medium text-text-muted">Scenario
                            <textarea bind:value={editingCompanionScenario} placeholder="The context this companion should assume" class="min-w-0 w-full min-h-[56px] resize-y border border-border-subtle bg-bg-element text-text text-[13px] py-1.5 px-2 rounded-lg outline-none focus:ring-1 focus:ring-text-muted"></textarea>
                            </label>
                            <div class="grid gap-3 min-[620px]:grid-cols-2">
                              <label class="grid gap-1.5 text-[12px] font-medium text-text-muted">First message
                              <textarea bind:value={editingCompanionGreeting} placeholder="How this companion opens a chat" class="min-w-0 w-full min-h-[56px] resize-y border border-border-subtle bg-bg-element text-text text-[13px] py-1.5 px-2 rounded-lg outline-none focus:ring-1 focus:ring-text-muted"></textarea>
                              </label>
                              <label class="grid gap-1.5 text-[12px] font-medium text-text-muted">Example dialogue
                              <textarea bind:value={editingCompanionExamples} placeholder="A short example of the preferred voice" class="min-w-0 w-full min-h-[56px] resize-y border border-border-subtle bg-bg-element text-text text-[13px] py-1.5 px-2 rounded-lg outline-none focus:ring-1 focus:ring-text-muted"></textarea>
                              </label>
                            </div>
                            <div class="flex items-center justify-between gap-3 rounded-lg bg-bg-element px-3 py-2.5 text-[13px] text-text"><span>Pin companion</span><Switch size="sm" checked={editingCompanionPinned} onCheckedChange={(pinned) => { editingCompanionPinned = pinned; }} aria-label="Pin companion" /></div>
                            <div class="flex items-center justify-end gap-1.5">
                              <button type="button" class="inline-flex size-8 items-center justify-center border-0 rounded-lg bg-transparent text-text-muted cursor-pointer hover:bg-bg-active hover:text-text" onclick={() => void deleteCompanion(companion.id)} aria-label={`Delete ${companion.title}`} title="Delete"><MaterialIcon name="delete" size={17} /></button>
                              <button type="submit" class="inline-flex size-8 items-center justify-center border-0 rounded-lg bg-text text-bg cursor-pointer hover:opacity-90" aria-label="Save companion" title="Save"><MaterialIcon name="check" size={17} /></button>
                            </div>
                          </form>
                        {/if}
                      </section>
                    {:else}
                      <p class="m-0 p-3 text-text-muted text-xs leading-relaxed">No companions yet. Add one to start a focused conversation.</p>
                    {/each}
                    <form onsubmit={(event) => { event.preventDefault(); void createCompanion(); }} class="flex w-full items-center gap-2 rounded-xl border border-border-subtle bg-bg-elevated p-1.5 shadow-[0_1px_2px_rgba(0,0,0,0.16)]">
                      <input type="text" placeholder="New companion" aria-label="New companion name" bind:value={newCompanionName} class="min-w-0 flex-1 border-0 bg-transparent px-1 py-2 text-[13px] text-text outline-none placeholder:text-text-muted" />
                      <button type="submit" disabled={!newCompanionName.trim()} class="py-2 px-3 rounded-lg border-0 bg-text text-xs text-bg cursor-pointer hover:opacity-90 disabled:cursor-default disabled:opacity-50">Add</button>
                    </form>
                  </div>
                </div>
              </div>
            {/if}
          {/if}
        </div>
      {/key}

      <div class="absolute bottom-4 left-1/2 -translate-x-1/2 z-50 w-full max-w-[600px] px-4 pointer-events-none">
        <div class="pointer-events-auto">
          <Omnibar />
        </div>
      </div>
    </div>
  </main>
</div>
