<script lang="ts">
  import { app, setThreadMessages, showToast, type OmnibarAttachment } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import {
    chatCompletion,
    createChatThread,
    createProject,
    deleteChatDraft,
    deleteChatThread,
    getAudioLevel,
    getMemoryGraph,
    langgraphChat,
    linkProjectChat,
    loadChatDraft,
    renameChatThread,
    saveChatDraft,
    saveSettings,
    setChatThreadPinned,
    setChatThreadPersonality,
    startCapture,
    stopCapture,
    sttStart,
    sttStop,
  } from "$lib/tauri";
  import { connectedProviders } from "$lib/provider-models";
  import { chatProviderConfig, selectedChatModel } from "$lib/chat-provider";
  import { chatCommandHelp, parseChatCommand, resolveModelSelection } from "$lib/chat-commands";
  import { chatSystemPrompt } from "$lib/chat-system-prompt";
  import { renderMarkdown } from "$lib/markdown";
  import { refreshProviderModels } from "$lib/provider-model-refresh";
  import { listen } from "@tauri-apps/api/event";
  import { onMount, type Snippet } from "svelte";
  import { slide } from "svelte/transition";

  let { children }: { children?: Snippet } = $props();

  let recording = $state(false);
  let audioLevel = $state(0);
  let levelTimer: number | undefined;
  let recordingTimer: number | undefined;
  let recordingStartedAt = 0;
  let recordingSeconds = $state(0);
  let waveformBars = $state<number[]>([0, 0, 0, 0, 0]);
  let scroller: HTMLDivElement | undefined = $state();
  let draftTimer: number | undefined;
  let loadedDraftThreadId = $state("");
  let draftReady = $state(false);
  let liveTranscript = $state("");
  let modelsLoading = $state(false);
  let companionFormOpen = $state(false);
  let newCompanionName = $state("");
  let newCompanionPersonality = $state("");
  let projectFormOpen = $state(false);
  let newProjectName = $state("");
  let editingId = $state<string | null>(null);
  let editingType = $state<"thread" | "project" | "companion" | null>(null);
  let editTitle = $state("");
  let renameInput = $state<HTMLInputElement | undefined>();
  let contextMenu = $state<{ x: number; y: number; type: "thread" | "project" | "companion"; target: string } | null>(null);
  let predictTimer: ReturnType<typeof setTimeout> | undefined;
  let leftHover = $state(false);
  let rightHover = $state(false);
  let leftTimer: ReturnType<typeof setTimeout> | undefined;
  let rightTimer: ReturnType<typeof setTimeout> | undefined;
  let currentsModalOpen = $state(false);
  const streamingThreads = new Set<string>();

  onMount(() => {
    try {
      const stored = JSON.parse(localStorage.getItem("omi_companions") || "[]");
      if (Array.isArray(stored)) app.companionThreads = stored;
      for (const companion of app.companionThreads) {
        const t = app.threads.find((thread) => thread.id === companion.id);
        if (t) {
          t.isCompanion = true;
          if (companion.personality) t.personality = companion.personality;
        }
      }
      const defaultCompanion = app.threads.find((thread) => thread.id === app.companionThreadId);
      if (defaultCompanion) defaultCompanion.isCompanion = true;
    } catch {}

    let unlistenTranscript: (() => void) | undefined;
    let unlistenError: (() => void) | undefined;
    let unlistenChatStream: (() => void) | undefined;
    let unlistenAgent: (() => void) | undefined;
    void listen<{ transcript: string; is_final: boolean }>("stt-transcript", (event) => {
      if (event.payload.is_final) {
        app.omnibarDraft = [app.omnibarDraft, event.payload.transcript].filter(Boolean).join(" ");
        liveTranscript = "";
      } else {
        liveTranscript = event.payload.transcript;
      }
    }).then((stop) => { unlistenTranscript = stop; });
    void listen<string>("stt-error", (event) => showToast(event.payload)).then((stop) => { unlistenError = stop; });
    void listen<{ thread_id: string; content: string; done: boolean; interrupted?: boolean }>("chat-stream", (event) => {
      const threadId = event.payload.thread_id;
      if (!threadId) return;
      streamingThreads.add(threadId);
      const messages = app.threads.find((thread) => thread.id === threadId)?.messages || [];
      const assistant = { sender: "assistant", text: event.payload.content, timestamp: "" };
      setThreadMessages(threadId, messages.at(-1)?.sender === "assistant" ? [...messages.slice(0, -1), assistant] : [...messages, assistant]);
      if (event.payload.done && event.payload.interrupted) showToast("Chat response stalled; kept the partial reply.");
    }).then((stop) => { unlistenChatStream = stop; });
    void listen<string>("agent-message", (event) => {
      app.omnibarDraft = event.payload;
      void send();
    }).then((stop) => { unlistenAgent = stop; });
    if (activeProvider) void refreshModels(activeProvider);
    return () => { unlistenTranscript?.(); unlistenError?.(); unlistenChatStream?.(); unlistenAgent?.(); };
  });

  function getProviderConfig() {
    return chatProviderConfig(app.settings, app.providerKeys, app.providerModels);
  }

  const activeProvider = $derived(app.settings.provider);
  const activeModel = $derived.by(() => selectedChatModel(activeProvider, app.settings.chatModel, app.providerKeys[activeProvider], app.providerModels));
  const chatProviders = $derived.by(() => connectedProviders(app.settings, app.providerKeys));
  const activeProject = $derived(app.projects.find((project) => project.id === app.activeProjectId));
  const streamingText = $derived(app.busy && app.chat.at(-1)?.sender === "assistant" ? app.chat.at(-1)?.text || "" : "");
  const streamingLine = $derived(streamingText.trim().split(/\n+/).filter(Boolean).at(-1) || "Thinking through your context…");

  const railThreads = $derived.by(() => {
    const query = app.globalSearchQuery.trim().toLowerCase();
    return [...app.threads]
      .filter((thread) => {
        if (app.chatMode === "chat") return !thread.isCompanion && !thread.projectId;
        if (app.chatMode === "project") {
          if (app.activeProjectId) return thread.projectId === app.activeProjectId;
          return !!thread.projectId;
        }
        if (app.chatMode === "companion") return thread.isCompanion || app.companionThreads.some((c) => c.id === thread.id);
        return true;
      })
      .filter((thread) => {
        if (!query) return true;
        return thread.title.toLowerCase().includes(query) || thread.preview.toLowerCase().includes(query);
      })
      .sort((a, b) => Number(!!b.pinned) - Number(!!a.pinned) || b.updatedAt - a.updatedAt);
  });

  const currents = $derived(
    app.homeCards.filter((card) => ["task", "appointment", "current", "memory", "note", "email", "reminder"].includes(card.kind)),
  );

  function currentIcon(kind: string) {
    if (kind === "task" || kind === "reminder") return "task_alt";
    if (kind === "appointment") return "event";
    if (kind === "memory") return "psychology";
    if (kind === "note") return "description";
    if (kind === "email") return "mail";
    return "notifications";
  }

  function openCurrent(card: (typeof app.homeCards)[number]) {
    if (card.id === "currents-hint") {
      currentsModalOpen = true;
      return;
    }
    if (card.target === "workspace") {
      app.screen = "workspace";
      app.workspaceView = card.kind === "note" ? "notes" : "tasks";
      return;
    }
    if (card.target === "timeline") {
      app.screen = "timeline";
      app.timelineView = "memories";
      return;
    }
    app.screen = "chat";
  }

  const currentsCols = $derived(
    currents.length === 1 ? 1 : currents.length === 2 ? 2 : currents.length === 3 ? 3 : currents.length === 4 ? 2 : 3,
  );

  function openThread(id: string) {
    const t = app.threads.find((x) => x.id === id);
    if (!t) return;
    const switching = app.activeThreadId !== id || app.chat !== t.messages;
    if (switching) app.predictedNextQuestion = "";
    app.activeThreadId = id;
    app.chat = t.messages;
    app.activeProjectId = t.projectId || "";
    const isCompanion =
      t.isCompanion ||
      t.id === app.companionThreadId ||
      app.companionThreads.some((c) => c.id === t.id);
    if (isCompanion && t.personality !== undefined) {
      app.companionThreads = app.companionThreads.some((c) => c.id === t.id)
        ? app.companionThreads.map((c) => (c.id === t.id ? { ...c, personality: t.personality || c.personality } : c))
        : [...app.companionThreads, { id: t.id, title: t.title, personality: t.personality || "" }];
    }
    if (t.projectId) {
      app.chatMode = "project";
    } else if (isCompanion) {
      app.chatMode = "companion";
    } else {
      app.chatMode = "chat";
    }
  }

  async function openCompanion(companionId?: string) {
    if (companionId) {
      const t = app.threads.find((x) => x.id === companionId);
      if (t) {
        openThread(t.id);
        return;
      }
      const meta = app.companionThreads.find((c) => c.id === companionId);
      if (meta) {
        const id = meta.id;
        const thread = { id, title: meta.title, preview: "Empty", updatedAt: Date.now(), messages: [], embeds: [], pinned: false, projectId: null, isCompanion: true, personality: meta.personality };
        try {
          await createChatThread(id, thread.title);
          app.threads = [thread, ...app.threads];
          openThread(id);
        } catch (err) {
          showToast(err instanceof Error ? err.message : "Could not open companion");
        }
        return;
      }
    }
    const existing = app.threads.find((t) => t.id === app.companionThreadId);
    if (existing) {
      openThread(existing.id);
      return;
    }
    const id = `t-${Date.now()}`;
    const thread = { id, title: "Omi", preview: "Empty", updatedAt: Date.now(), messages: [], embeds: [], pinned: false, projectId: null, isCompanion: true };
    try {
      await createChatThread(id, thread.title);
      app.threads = [thread, ...app.threads];
      app.companionThreadId = id;
      app.settings.companionThreadId = id;
      await saveSettings(app.settings);
      openThread(id);
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Could not open companion");
    }
  }

  async function refreshModels(provider: string) {
    const credential = app.providerKeys[provider];
    if (provider === "langgraph") return;
    if (!connectedProviders(app.settings, app.providerKeys).includes(provider)) return;
    modelsLoading = true;
    try {
      await refreshProviderModels(provider, credential);
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not load provider models");
    } finally {
      if (provider === activeProvider) modelsLoading = false;
    }
  }

  async function selectChatMode(mode: "chat" | "project" | "companion") {
    app.chatMode = mode;
    const active = app.threads.find((t) => t.id === app.activeThreadId);
    const activeIsCompanion =
      active?.isCompanion ||
      active?.id === app.companionThreadId ||
      app.companionThreads.some((c) => c.id === active?.id);
    const activeIsProject = !!active?.projectId;
    if (mode === "chat" && (!active || activeIsCompanion || activeIsProject)) {
      await newChat();
    } else if (mode === "project" && (!active || !activeIsProject)) {
      const projectId = app.activeProjectId || app.projects[0]?.id;
      if (projectId) selectProject(projectId);
    } else if (mode === "companion" && !activeIsCompanion) {
      await openCompanion();
    }
  }

  function selectProject(projectId: string) {
    app.activeProjectId = projectId;
    app.chatMode = "project";
    app.activeThreadId = "";
    app.chat = [];
    app.predictedNextQuestion = "";
  }

  async function newProjectChat() {
    if (!app.activeProjectId) return;
    const project = app.projects.find((p) => p.id === app.activeProjectId);
    if (!project) return;
    const id = `t-${Date.now()}`;
    const thread = { id, title: project.name, preview: "Empty", updatedAt: Date.now(), messages: [], embeds: [], pinned: false, projectId: project.id };
    try {
      await createChatThread(id, thread.title);
      await linkProjectChat(project.id, id);
      app.threads = [thread, ...app.threads];
      openThread(id);
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Could not create project chat");
    }
  }

  async function openProject(projectId: string) {
    selectProject(projectId);
    const existing = [...app.threads]
      .filter((t) => t.projectId === projectId)
      .sort((a, b) => b.updatedAt - a.updatedAt)[0];
    if (existing) {
      openThread(existing.id);
    }
  }

  async function newChat() {
    const id = `t-${Date.now()}`;
    const thread = { id, title: "New chat", preview: "Empty", updatedAt: Date.now(), messages: [], embeds: [], pinned: false, projectId: null };
    try {
      await createChatThread(id, thread.title);
      app.threads = [thread, ...app.threads];
      app.activeThreadId = id;
      app.chat = [];
      app.predictedNextQuestion = "";
      app.chatMode = "chat";
      app.activeProjectId = "";
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Could not create chat");
    }
  }

  async function createCompanion() {
    const name = newCompanionName.trim();
    const personality = newCompanionPersonality.trim();
    if (!name) return;
    const id = `t-${Date.now()}`;
    const thread = { id, title: name, preview: "Empty", updatedAt: Date.now(), messages: [], embeds: [], pinned: false, projectId: null, isCompanion: true, personality };
    try {
      await createChatThread(id, thread.title);
      void setChatThreadPersonality(id, personality).catch(() => {});
      app.threads = [thread, ...app.threads];
      app.companionThreads = [...app.companionThreads, { id, title: name, personality }];
      newCompanionName = "";
      newCompanionPersonality = "";
      companionFormOpen = false;
      openThread(id);
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Could not create companion");
    }
  }

  function cancelCompanionForm() {
    newCompanionName = "";
    newCompanionPersonality = "";
    companionFormOpen = false;
  }

  async function submitNewProject() {
    const name = newProjectName.trim();
    if (!name) return;
    const id = `p-${Date.now()}`;
    try {
      await createProject(id, name);
      app.projects = [
        { id, name, instructions: "", created_at: "", updated_at: "", files: [], sources: [] },
        ...app.projects,
      ];
      newProjectName = "";
      projectFormOpen = false;
      await openProject(id);
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Could not create project");
    }
  }

  function handleProjectKeydown(event: KeyboardEvent) {
    if (event.key === "Enter") void submitNewProject();
  }

  function openContextMenu(event: MouseEvent, type: "thread" | "project" | "companion", target: string) {
    event.preventDefault();
    contextMenu = { x: event.clientX, y: event.clientY, type, target };
  }

  function closeContextMenu() {
    contextMenu = null;
  }

  function startRename(id: string, type: "thread" | "project" | "companion") {
    editingType = type;
    editingId = id;
    if (type === "thread") {
      const thread = app.threads.find((t) => t.id === id);
      editTitle = thread?.title || "";
    } else if (type === "project") {
      const project = app.projects.find((p) => p.id === id);
      editTitle = project?.name || "";
    } else if (type === "companion") {
      const companion = app.companionThreads.find((c) => c.id === id);
      const thread = app.threads.find((t) => t.id === id);
      editTitle = companion?.title || thread?.title || "";
    }
    contextMenu = null;
  }

  function cancelRename() {
    editingId = null;
    editingType = null;
    editTitle = "";
  }

  function submitRename() {
    const trimmed = editTitle.trim();
    if (!trimmed || !editingId || !editingType) return cancelRename();
    const id = editingId;
    const type = editingType;
    if (type === "thread") {
      const thread = app.threads.find((t) => t.id === id);
      if (thread && thread.title !== trimmed) {
        app.threads = app.threads.map((t) => (t.id === id ? { ...t, title: trimmed } : t));
        if (thread.isCompanion) {
          app.companionThreads = app.companionThreads.map((c) => (c.id === id ? { ...c, title: trimmed } : c));
        }
        void renameChatThread(id, trimmed).catch(() => {});
      }
    } else if (type === "project") {
      const project = app.projects.find((p) => p.id === id);
      if (project && project.name !== trimmed) {
        app.projects = app.projects.map((p) => (p.id === id ? { ...p, name: trimmed } : p));
        app.threads = app.threads.map((t) => (t.projectId === id ? { ...t, title: t.title === project.name ? trimmed : t.title } : t));
      }
    } else if (type === "companion") {
      const companion = app.companionThreads.find((c) => c.id === id);
      if (companion && companion.title !== trimmed) {
        app.companionThreads = app.companionThreads.map((c) => (c.id === id ? { ...c, title: trimmed } : c));
      }
      const thread = app.threads.find((t) => t.id === id);
      if (thread && thread.title !== trimmed) {
        app.threads = app.threads.map((t) => (t.id === id ? { ...t, title: trimmed } : t));
        void renameChatThread(id, trimmed).catch(() => {});
      }
    }
    cancelRename();
  }

  function handleRenameKeydown(event: KeyboardEvent) {
    if (event.key === "Enter") {
      event.preventDefault();
      submitRename();
    } else if (event.key === "Escape") {
      cancelRename();
    }
  }

  function renameThread(id: string) {
    startRename(id, "thread");
  }

  function renameProject(id: string) {
    startRename(id, "project");
  }

  function renameCompanion(id: string) {
    startRename(id, "companion");
  }

  function togglePinThread(id: string) {
    const thread = app.threads.find((t) => t.id === id);
    if (!thread) return;
    const pinned = !thread.pinned;
    app.threads = app.threads.map((t) => (t.id === id ? { ...t, pinned } : t));
    void setChatThreadPinned(id, pinned).catch(() => {});
  }

  async function deleteThread(id: string) {
    const wasActive = app.activeThreadId === id;
    app.threads = app.threads.filter((t) => t.id !== id);
    app.companionThreads = app.companionThreads.filter((c) => c.id !== id);
    if (wasActive) {
      app.activeThreadId = "";
      app.chat = [];
      app.predictedNextQuestion = "";
    }
    try {
      await deleteChatThread(id);
    } catch {}
  }

  async function deleteProject(projectId: string) {
    const associated = app.threads.filter((t) => t.projectId === projectId);
    app.projects = app.projects.filter((p) => p.id !== projectId);
    app.threads = app.threads.filter((t) => t.projectId !== projectId);
    if (app.activeProjectId === projectId) app.activeProjectId = "";
    if (associated.some((t) => t.id === app.activeThreadId)) {
      app.activeThreadId = "";
      app.chat = [];
    }
    for (const t of associated) {
      try {
        await deleteChatThread(t.id);
      } catch {}
    }
  }

  function editCompanionPersonality(id: string) {
    const companion = app.companionThreads.find((c) => c.id === id);
    const thread = app.threads.find((t) => t.id === id);
    const personality = prompt("Edit personality", companion?.personality || thread?.personality || "");
    if (personality === null) return;
    const trimmed = personality.trim();
    app.companionThreads = app.companionThreads.map((c) => (c.id === id ? { ...c, personality: trimmed } : c));
    if (thread) {
      app.threads = app.threads.map((t) => (t.id === id ? { ...t, personality: trimmed } : t));
    }
    void setChatThreadPersonality(id, trimmed).catch(() => {});
  }

  async function deleteCompanion(id: string) {
    const wasActive = app.activeThreadId === id;
    app.companionThreads = app.companionThreads.filter((c) => c.id !== id);
    app.threads = app.threads.filter((t) => t.id !== id);
    if (wasActive) {
      app.activeThreadId = "";
      app.chat = [];
    }
    try {
      await deleteChatThread(id);
    } catch {}
  }

  function buildAttachmentPrompt(content: string, files: OmnibarAttachment[]) {
    if (!files.length) return content;
    const blocks = files.map((file) => {
      const body = (file.content || "").trim();
      const clipped = body.length > 12000 ? `${body.slice(0, 12000)}\n…[truncated]` : body;
      return `Attachment: ${file.name}\n\`\`\`\n${clipped}\n\`\`\``;
    });
    return [content.trim(), blocks.join("\n\n")].filter(Boolean).join("\n\n");
  }

  function handleSlashCommand(content: string): boolean {
    const command = parseChatCommand(content);
    if (!command) return false;
    if (command.kind === "help") {
      showToast(chatCommandHelp());
      app.omnibarDraft = "";
      return true;
    }
    if (command.query) {
      const match = resolveModelSelection(command.query, chatProviders, app.providerKeys, app.providerModels);
      if (match) {
        app.settings.provider = match.provider;
        app.settings.chatModel = match.model;
        app.providerKeys = { ...app.providerKeys, [match.provider]: { ...app.providerKeys[match.provider], key: app.providerKeys[match.provider]?.key || "", model: match.model } };
        app.settings.providerKeys = app.providerKeys;
        void saveSettings(app.settings);
        showToast(`${match.provider} · ${match.model}`);
        app.omnibarDraft = "";
        return true;
      }
    }
    app.omnibarModelPickerOpen = true;
    app.omnibarDraft = "";
    return true;
  }

  function showLeft() {
    if (leftTimer) {
      clearTimeout(leftTimer);
      leftTimer = undefined;
    }
    leftHover = true;
  }

  function hideLeft() {
    if (leftTimer) clearTimeout(leftTimer);
    leftTimer = window.setTimeout(() => {
      leftHover = false;
      leftTimer = undefined;
    }, 250);
  }

  function showRight() {
    if (rightTimer) {
      clearTimeout(rightTimer);
      rightTimer = undefined;
    }
    rightHover = true;
  }

  function hideRight() {
    if (rightTimer) clearTimeout(rightTimer);
    rightTimer = window.setTimeout(() => {
      rightHover = false;
      rightTimer = undefined;
    }, 250);
  }

  async function predictNextQuestion() {
    const provider = activeProvider;
    const model = activeModel;
    if (!provider || !model || !chatProviders.includes(provider)) {
      app.predictedNextQuestion = "";
      return;
    }
    const { key, endpoint } = getProviderConfig();
    if (!key && provider !== "grok") {
      app.predictedNextQuestion = "";
      return;
    }
    const recent = app.chat.slice(-6);
    const systemContent = "Predict the single most likely follow-up question the user will ask next. Return only the question.";
    try {
      const result = await chatCompletion({
        threadId: "prediction",
        messages: [
          { role: "system", content: systemContent },
          ...recent.map((m) => ({ role: m.sender === "user" ? "user" : "assistant", content: m.text })),
        ],
        model,
        apiKey: key,
        endpoint,
        stream: false,
        engine: app.settings.engine ?? "direct",
        systemPrompt: systemContent,
      });
      const text = result.content.trim();
      app.predictedNextQuestion = text.length > 80 ? text.slice(0, 80) : text;
    } catch {
      app.predictedNextQuestion = "";
    }
  }

  async function send() {
    if (app.omnibarModelPickerOpen) return;
    const content = app.omnibarDraft.trim();
    const pendingAttachments = app.omnibarAttachments;
    if ((!content && !pendingAttachments.length) || app.busy) return;
    if (content && handleSlashCommand(content)) return;
    const threadId = app.activeThreadId || `t-${Date.now()}`;
    app.predictedNextQuestion = "";
    app.busy = true;
    app.omnibarDraft = "";
    app.omnibarAttachments = [];
    try { await deleteChatDraft(threadId); } catch {}
    const displayText = content || pendingAttachments.map((file) => file.name).join(", ");
    const promptText = buildAttachmentPrompt(content, pendingAttachments);
    const userMessage = { sender: "user", text: displayText, timestamp: "" };
    if (!app.activeThreadId) {
      let thread = { id: threadId, title: "New chat", preview: displayText.slice(0, 80), updatedAt: Date.now(), messages: [], embeds: [], pinned: false, projectId: null as string | null | undefined, isCompanion: false };
      if (app.chatMode === "project" && app.activeProjectId) {
        const project = app.projects.find((p) => p.id === app.activeProjectId);
        thread = { ...thread, title: project?.name || "Project chat", projectId: app.activeProjectId };
      } else if (app.chatMode === "companion") {
        thread = { ...thread, title: "Omi", projectId: null, isCompanion: true };
      }
      await createChatThread(thread.id, thread.title);
      if (thread.projectId) await linkProjectChat(thread.projectId, thread.id);
      app.threads = [thread, ...app.threads];
      app.activeThreadId = thread.id;
    }
    const existing = app.threads.find((thread) => thread.id === threadId)?.messages || [];
    const threadMessages = [...existing, userMessage];
    const providerMessages = [...existing, { sender: "user", text: promptText, timestamp: "" }];
    setThreadMessages(threadId, threadMessages);
    try {
      if (activeProvider === "langgraph") {
        if (!connectedProviders(app.settings, app.providerKeys).includes("langgraph")) {
          throw new Error("Enable LangGraph in Settings → Providers.");
        }
        const systemPrompt = chatSystemPrompt(app.settings.systemPrompt, app.settings);
        const langgraphMessages = [
          ...(systemPrompt ? [{ role: "system", content: systemPrompt }] : []),
          ...providerMessages.map((m) => ({ role: m.sender === "user" ? "user" : "assistant", content: m.text })),
        ];
        const result = await langgraphChat({ messages: langgraphMessages, threadId });
        if (!streamingThreads.delete(threadId)) {
          const currentMessages = app.threads.find((thread) => thread.id === threadId)?.messages || threadMessages;
          setThreadMessages(threadId, [...currentMessages, { sender: "assistant", text: result.content || "", timestamp: "" }]);
        }
        const thread = app.threads.find((thread) => thread.id === threadId);
        if (thread?.title === "New chat") {
          const title = displayText.slice(0, 48);
          try {
            await createChatThread(threadId, title);
            app.threads = app.threads.map((current) => current.id === threadId ? { ...current, title } : current);
          } catch {}
        }
        const [nodes, edges] = await getMemoryGraph(app.settings.authToken);
        app.nodes = nodes;
        app.edges = edges;
        return;
      }
      const { provider, key, endpoint, model } = getProviderConfig();
      if (!connectedProviders(app.settings, app.providerKeys).includes(provider)) {
        throw new Error("Connect an AI provider in Settings → Providers.");
      }
      if (!key && provider !== "grok") {
        throw new Error("This provider needs an API key for chat.");
      }
      if (!model) throw new Error("Choose a model after connecting this provider.");
      const systemPrompt = chatSystemPrompt(app.settings.systemPrompt, app.settings);
      const result = await chatCompletion({
        threadId,
        messages: [{ role: "system", content: systemPrompt }, ...providerMessages.map((m) => ({ role: m.sender === "user" ? "user" : "assistant", content: m.text }))],
        model,
        apiKey: key,
        endpoint,
        stream: true,
        engine: app.settings.engine ?? "direct",
        computerUse: app.settings.computerUseEnabled ?? false,
        systemPrompt,
        projectId: app.chatMode === "project" ? app.activeProjectId || undefined : undefined,
      });
      if (!streamingThreads.delete(threadId)) {
        const currentMessages = app.threads.find((thread) => thread.id === threadId)?.messages || threadMessages;
        setThreadMessages(threadId, [...currentMessages, { sender: "assistant", text: result.content, timestamp: "" }]);
      }
      const thread = app.threads.find((thread) => thread.id === threadId);
      if (thread?.title === "New chat") {
        const title = displayText.slice(0, 48);
        try {
          await createChatThread(threadId, title);
          app.threads = app.threads.map((current) => current.id === threadId ? { ...current, title } : current);
        } catch {}
      }
      const [nodes, edges] = await getMemoryGraph(app.settings.authToken);
      app.nodes = nodes;
      app.edges = edges;
    } catch (err) {
      setThreadMessages(threadId, threadMessages.slice(0, -1));
      app.omnibarDraft = content;
      app.omnibarAttachments = pendingAttachments;
      showToast(err instanceof Error ? err.message : "Chat failed");
    } finally {
      app.busy = false;
    }
  }

  async function toggleRecord() {
    if (!recording) {
      let captureStarted = false;
      try {
        const deepgramKey = app.providerKeys.deepgram?.key || app.settings.providerKeys?.deepgram?.key || "";
        if (!deepgramKey) throw new Error("Add a Deepgram key in Settings → Providers.");
        await startCapture();
        captureStarted = true;
        await sttStart(deepgramKey, app.settings.vadGate);
        recording = true;
        recordingStartedAt = Date.now();
        recordingSeconds = 0;
        recordingTimer = window.setInterval(() => {
          recordingSeconds = (Date.now() - recordingStartedAt) / 1000;
        }, 1000);
        showToast("Recording — speak now");
        levelTimer = window.setInterval(async () => {
          try { audioLevel = await getAudioLevel(); } catch { audioLevel = 0; }
          const level = Math.min(1, audioLevel);
          waveformBars = waveformBars.map((_, i) => {
            const noise = (Math.sin(Date.now() / 80 + i * 1.3) + 1) / 2;
            return Math.max(0.05, level * 0.7 + noise * level * 0.3 + (i === 2 ? level * 0.15 : 0));
          });
        }, 80);
      } catch (e) {
        if (captureStarted) await stopCapture();
        if (recordingTimer) clearInterval(recordingTimer);
        recordingTimer = undefined;
        recording = false;
        showToast(e instanceof Error ? e.message : "Recording failed");
      }
    } else {
      try { await sttStop(); await stopCapture(); } catch {}
      if (levelTimer) { clearInterval(levelTimer); levelTimer = undefined; }
      if (recordingTimer) { clearInterval(recordingTimer); recordingTimer = undefined; }
      audioLevel = 0;
      waveformBars = [0, 0, 0, 0, 0];
      liveTranscript = "";
      recording = false;
      showToast("Recording stopped");
    }
  }

  onMount(() => () => {
    if (levelTimer) clearInterval(levelTimer);
    if (recordingTimer) clearInterval(recordingTimer);
  });

  const BOTTOM_THRESHOLD = 50;

  function isNearBottom() {
    if (!scroller) return true;
    return scroller.scrollHeight - scroller.clientHeight - scroller.scrollTop <= BOTTOM_THRESHOLD;
  }

  function anchorScroll() {
    if (!scroller || !isNearBottom()) return;
    scroller.scrollTo({ top: scroller.scrollHeight, behavior: "auto" });
  }

  $effect(() => {
    const provider = activeProvider;
    if (provider) void refreshModels(provider);
  });

  $effect(() => {
    const threadId = app.activeThreadId;
    if (!threadId || threadId === loadedDraftThreadId) return;
    loadedDraftThreadId = threadId;
    draftReady = false;
    void loadChatDraft(threadId)
      .then((savedDraft) => {
        if (app.activeThreadId === threadId) app.omnibarDraft = savedDraft || "";
      })
      .catch(() => {})
      .finally(() => {
        if (app.activeThreadId === threadId) draftReady = true;
      });
  });

  $effect(() => {
    const threadId = app.activeThreadId;
    app.omnibarDraft;
    if (draftTimer) clearTimeout(draftTimer);
    if (!draftReady || !threadId) return;
    draftTimer = window.setTimeout(() => void saveChatDraft(threadId, app.omnibarDraft), 350);
  });

  $effect(() => {
    const last = app.chat.at(-1);
    void last?.text;
    queueMicrotask(() => requestAnimationFrame(anchorScroll));
  });

  $effect(() => {
    const pending = app.omnibarPendingMessage;
    if (!pending) return;
    app.omnibarPendingMessage = "";
    app.omnibarDraft = pending;
    void send();
  });

  $effect(() => {
    localStorage.setItem("omi_companions", JSON.stringify(app.companionThreads));
  });

  $effect(() => {
    if (renameInput) {
      renameInput.focus();
      renameInput.select();
    }
  });

  $effect(() => {
    const chat = app.chat;
    const last = chat.at(-1);
    const busy = app.busy;
    void last?.text;
    if (predictTimer) {
      clearTimeout(predictTimer);
      predictTimer = undefined;
    }
    if (chat.length > 1 && last?.sender === "assistant" && !busy && !app.predictedNextQuestion) {
      predictTimer = window.setTimeout(() => {
        predictTimer = undefined;
        void predictNextQuestion();
      }, 400);
    }
    return () => {
      if (predictTimer) {
        clearTimeout(predictTimer);
        predictTimer = undefined;
      }
    };
  });
</script>

<div class="chat-layout" class:mobile={app.mobile} class:in-chat={app.chat.length > 0}>
  {#if app.chat.length > 0}
    <div class="rail-trigger left" role="button" tabindex="-1" aria-label="Show chat list" onmouseenter={showLeft} onmouseleave={hideLeft}></div>
    <div class="rail-trigger right" role="button" tabindex="-1" aria-label="Show mode switcher" onmouseenter={showRight} onmouseleave={hideRight}></div>
  {/if}
  <aside class="thread-rail" class:visible={leftHover || app.chat.length === 0 || contextMenu?.type === "thread" || contextMenu?.type === "companion" || (editingId !== null && editingType !== "project")} onmouseenter={showLeft} onmouseleave={hideLeft}>
    <div class="rail-list">
      {#if app.chatMode === "chat" || app.chatMode === "project"}
        {#if app.chatMode === "project"}
          <button type="button" class="rail-btn action" onclick={() => void newProjectChat()}>New chat</button>
        {/if}
        {#each railThreads as thread (thread.id)}
          {#if editingId === thread.id && editingType === "thread"}
            <input
              type="text"
              class="rail-input"
              bind:this={renameInput}
              bind:value={editTitle}
              onkeydown={handleRenameKeydown}
              onblur={cancelRename}
            />
          {:else}
            <button
              type="button"
              class="rail-btn thread"
              class:active={app.activeThreadId === thread.id}
              title={thread.title}
              onclick={() => openThread(thread.id)}
              oncontextmenu={(event) => openContextMenu(event, "thread", thread.id)}
            >
              <span class="truncate">{thread.title}</span>
            </button>
          {/if}
        {/each}
      {:else if app.chatMode === "companion"}
        {#each app.companionThreads as companion (companion.id)}
          {#if editingId === companion.id && editingType === "companion"}
            <input
              type="text"
              class="rail-input"
              bind:this={renameInput}
              bind:value={editTitle}
              onkeydown={handleRenameKeydown}
              onblur={cancelRename}
            />
          {:else}
            <button
              type="button"
              class="rail-btn companion"
              class:active={app.activeThreadId === companion.id}
              title={companion.title}
              onclick={() => void openCompanion(companion.id)}
              oncontextmenu={(event) => openContextMenu(event, "companion", companion.id)}
            >
              <span class="truncate">{companion.title}</span>
            </button>
          {/if}
        {/each}
        <button type="button" class="rail-btn action" onclick={() => (companionFormOpen = true)}>New companion</button>
        {#if companionFormOpen}
          <div class="companion-form" transition:slide={{ duration: 200 }}>
            <input type="text" placeholder="Name" bind:value={newCompanionName} />
            <textarea placeholder="Personality" bind:value={newCompanionPersonality}></textarea>
            <div class="form-actions">
              <button type="button" class="rail-btn" onclick={() => void createCompanion()}>Create</button>
              <button type="button" class="rail-btn" onclick={cancelCompanionForm}>Cancel</button>
            </div>
          </div>
        {/if}
      {/if}
    </div>
  </aside>

  <aside class="mode-rail" class:visible={rightHover || app.chat.length === 0 || contextMenu?.type === "project" || (editingId !== null && editingType === "project")} onmouseenter={showRight} onmouseleave={hideRight}>
    <div class="mode-tabs">
      <button
        type="button"
        class="rail-btn"
        class:active={app.chatMode === "chat"}
        onclick={() => void selectChatMode("chat")}
      >chat</button>
      <button
        type="button"
        class="rail-btn"
        class:active={app.chatMode === "project"}
        onclick={() => void selectChatMode("project")}
      >project</button>
      <button
        type="button"
        class="rail-btn"
        class:active={app.chatMode === "companion"}
        onclick={() => void selectChatMode("companion")}
      >companion</button>
    </div>

    {#if app.chatMode === "project"}
      <div class="rail-section" transition:slide={{ duration: 200 }}>
        <button
          type="button"
          class="rail-btn action"
          onclick={() => { app.screen = "workspace"; app.workspaceView = "projects"; }}
        >Configure projects</button>
        <div class="rail-scroll">
          {#each app.projects as project (project.id)}
            {#if editingId === project.id && editingType === "project"}
              <input
                type="text"
                class="rail-input"
                bind:this={renameInput}
                bind:value={editTitle}
                onkeydown={handleRenameKeydown}
                onblur={cancelRename}
              />
            {:else}
              <button
                type="button"
                class="rail-btn project"
                class:active={app.activeProjectId === project.id}
                title={project.name}
                onclick={() => selectProject(project.id)}
                oncontextmenu={(event) => openContextMenu(event, "project", project.id)}
              >
                <span class="truncate">{project.name}</span>
              </button>
            {/if}
          {/each}
        </div>
        {#if projectFormOpen}
          <input
            type="text"
            class="rail-input"
            placeholder="Project name…"
            bind:value={newProjectName}
            onkeydown={handleProjectKeydown}
          />
        {:else}
          <button type="button" class="rail-btn action" onclick={() => (projectFormOpen = true)}>Create project</button>
        {/if}
      </div>
    {/if}
  </aside>

  <div class="chat">
    <div class="messages" bind:this={scroller}>
      {#if app.chat.length === 0}
        <div class="empty-chat">
          {#if currents.length > 0}
            <div class="currents-shell">
              <div class="currents-grid" style="--cols: {currentsCols}">
                {#each currents.slice(0, 6) as card (card.id)}
                  <button type="button" class="current-card" onclick={() => openCurrent(card)}>
                    <div class="current-icon">
                      <MaterialIcon name={currentIcon(card.kind)} size={16} />
                    </div>
                    <div class="current-text">
                      <div class="current-title">{card.title}</div>
                      {#if card.body}<div class="current-body">{card.body}</div>{/if}
                    </div>
                    {#if card.when}<div class="current-when">{card.when}</div>{/if}
                  </button>
                {/each}
              </div>
            </div>
          {/if}
          {@render children?.()}
        </div>
      {:else}
        {#each app.chat as msg, i (i + msg.sender + msg.text)}
          {@const isStreaming = msg.sender === "assistant" && app.busy && i === app.chat.length - 1}
          {@const isSkeleton = isStreaming && !msg.text.trim()}
          <div
            class="bubble"
            class:user={msg.sender === "user"}
            class:agent={msg.sender !== "user"}
            class:streaming={isStreaming && !isSkeleton}
            class:skeleton={isSkeleton}
          >
            <div class="bubble-meta">
              <div class="who">{msg.sender === "user" ? "You" : "Omi"}</div>
              {#if isStreaming && !isSkeleton}
                <div class="stream-marquee" aria-live="polite"><span>{streamingLine}</span></div>
              {/if}
            </div>
            {#if isSkeleton}
              <div class="skeleton-loader" role="status" aria-live="polite">
                <span class="skeleton-line" aria-hidden="true"></span>
                <span class="skeleton-line" aria-hidden="true"></span>
                <span class="skeleton-line" aria-hidden="true"></span>
                <span class="sr-only">Omi is thinking</span>
              </div>
            {:else}
              <div class="text">{#if msg.sender === "assistant"}{@html renderMarkdown(msg.text)}{:else}{msg.text}{/if}</div>
            {/if}
          </div>
        {/each}
      {/if}
    </div>

    {#if app.busy}
      <div class="thinking-bar">
        <MaterialIcon name="progress_activity" size={14} />
        <span>Omi is thinking…</span>
      </div>
    {/if}
  </div>
</div>

{#if contextMenu}
  <button
    type="button"
    class="context-backdrop"
    aria-label="Close menu"
    onclick={closeContextMenu}
  ></button>
  <div
    class="context-menu"
    style="left: {contextMenu.x}px; top: {contextMenu.y}px;"
    role="menu"
  >
    {#if contextMenu.type === "thread"}
      {@const thread = app.threads.find((t) => t.id === contextMenu!.target)}
      <button type="button" class="context-item" role="menuitem" onclick={() => { renameThread(contextMenu!.target); closeContextMenu(); }}>Rename</button>
      <button type="button" class="context-item" role="menuitem" onclick={() => { togglePinThread(contextMenu!.target); closeContextMenu(); }}>{thread?.pinned ? "Unpin" : "Pin"}</button>
      <button type="button" class="context-item danger" role="menuitem" onclick={() => { deleteThread(contextMenu!.target); closeContextMenu(); }}>Delete</button>
    {:else if contextMenu.type === "project"}
      <button type="button" class="context-item" role="menuitem" onclick={() => { renameProject(contextMenu!.target); closeContextMenu(); }}>Rename</button>
      <button type="button" class="context-item" role="menuitem" onclick={() => { selectProject(contextMenu!.target); void newProjectChat(); closeContextMenu(); }}>Create chat</button>
      <button type="button" class="context-item danger" role="menuitem" onclick={() => { void deleteProject(contextMenu!.target); closeContextMenu(); }}>Delete</button>
    {:else if contextMenu.type === "companion"}
      <button type="button" class="context-item" role="menuitem" onclick={() => { renameCompanion(contextMenu!.target); closeContextMenu(); }}>Rename</button>
      <button type="button" class="context-item" role="menuitem" onclick={() => { editCompanionPersonality(contextMenu!.target); closeContextMenu(); }}>Edit personality</button>
      <button type="button" class="context-item danger" role="menuitem" onclick={() => { void deleteCompanion(contextMenu!.target); closeContextMenu(); }}>Delete</button>
    {/if}
  </div>
{/if}

{#if currentsModalOpen}
  <div class="modal-backdrop" role="presentation" tabindex="-1" onclick={(event) => { if (event.target === event.currentTarget) currentsModalOpen = false; }} onkeydown={(event) => { if (event.key === "Escape") currentsModalOpen = false; }}>
    <div class="review-modal" role="dialog" aria-modal="true" aria-labelledby="currents-title" tabindex="-1" onkeydown={(event) => { if (event.key === "Escape") currentsModalOpen = false; }}>
      <header>
        <div>
          <h2 id="currents-title">These are Currents</h2>
          <p>Essential notifications, tasks, and memories that matter right now.</p>
        </div>
        <button type="button" aria-label="Close" onclick={() => (currentsModalOpen = false)}><MaterialIcon name="close" size={18} /></button>
      </header>
      <div class="currents-modal-body">
        <p>Currents surface the most relevant things happening around you — upcoming tasks, appointments, memories, and timely updates — so you can act on them without digging through your history.</p>
        <p>They update automatically as Omi learns what matters to you.</p>
      </div>
      <footer>
        <button type="button" class="apply" onclick={() => (currentsModalOpen = false)}>Got it</button>
      </footer>
    </div>
  </div>
{/if}

<style>
  .chat-layout {
    position: relative;
    display: flex;
    height: 100%;
    min-height: 0;
  }
  .thread-rail {
    position: absolute;
    left: 12px;
    top: 50%;
    transform: translateY(-50%);
    z-index: 20;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 0;
    background: transparent;
    border: 0;
    border-radius: 0;
    box-shadow: none;
    width: 150px;
    max-height: min(70vh, 420px);
    overflow-y: auto;
    opacity: 1;
    pointer-events: auto;
    transition: opacity 200ms ease;
  }
  .rail-list {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 4px;
    width: 100%;
  }
  .rail-btn {
    display: flex;
    align-items: center;
    justify-content: flex-start;
    gap: 8px;
    width: 100%;
    min-height: 32px;
    padding: 6px 8px;
    border: 0;
    border-radius: 0;
    background: transparent;
    color: var(--text-muted);
    font-size: 12px;
    text-align: left;
    cursor: pointer;
    transition: color 120ms ease, opacity 120ms ease, transform 120ms ease;
  }
  .rail-btn:hover {
    color: var(--text);
  }
  .rail-btn.active {
    color: var(--text);
  }
  .rail-btn.companion.active {
    color: var(--danger);
  }
  .rail-btn span {
    display: block;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .mode-rail .rail-btn {
    justify-content: flex-end;
    text-align: right;
  }
  .mode-rail {
    position: absolute;
    right: 12px;
    top: 50%;
    transform: translateY(-50%);
    z-index: 20;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px 0;
    background: transparent;
    border: 0;
    border-radius: 0;
    box-shadow: none;
    width: 150px;
    max-height: min(70vh, 420px);
    overflow-y: auto;
    text-align: right;
    opacity: 1;
    pointer-events: auto;
    transition: opacity 200ms ease;
  }
  .chat-layout.in-chat .thread-rail,
  .chat-layout.in-chat .mode-rail {
    opacity: 0;
    pointer-events: none;
  }
  .chat-layout .thread-rail.visible,
  .chat-layout .mode-rail.visible {
    opacity: 1;
    pointer-events: auto;
    z-index: 30;
  }
  .rail-trigger {
    position: absolute;
    top: 0;
    width: 24px;
    height: 100%;
    z-index: 25;
    pointer-events: auto;
  }
  .rail-trigger.left { left: 0; }
  .rail-trigger.right { right: 0; left: auto; }
  .rail-input {
    width: 100%;
    padding: 6px 8px;
    border: 1px solid var(--border-subtle);
    border-radius: 8px;
    background: var(--bg-elevated);
    color: var(--text);
    font-size: 12px;
    outline: none;
  }
  .rail-input::placeholder {
    color: var(--text-muted);
  }
  .context-backdrop {
    position: fixed;
    inset: 0;
    z-index: 90;
    background: transparent;
    border: 0;
    padding: 0;
    margin: 0;
    cursor: default;
  }
  .context-menu {
    position: fixed;
    z-index: 100;
    min-width: 120px;
    padding: 4px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    border-radius: 8px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.35);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .context-item {
    padding: 6px 8px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text);
    font-size: 12px;
    text-align: left;
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease;
  }
  .context-item:hover {
    background: var(--bg-element);
  }
  .context-item.danger {
    color: var(--danger);
  }
  .context-item.danger:hover {
    background: rgba(239, 68, 68, 0.12);
  }
  .mode-tabs {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 4px;
  }
  .rail-section {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 6px;
    border-top: 1px solid #252525;
  }
  .rail-btn.action {
    color: var(--text-muted);
  }
  .rail-btn.action:hover {
    color: var(--text);
  }
  .companion-form {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding-top: 6px;
  }
  .companion-form input,
  .companion-form textarea {
    width: 100%;
    padding: 6px 8px;
    border: 1px solid #252525;
    border-radius: 8px;
    background: #111111;
    color: #ffffff;
    font-size: 12px;
    resize: none;
    outline: none;
  }
  .companion-form textarea {
    min-height: 60px;
  }
  .companion-form input::placeholder,
  .companion-form textarea::placeholder {
    color: rgba(255, 255, 255, 0.35);
  }
  .form-actions {
    display: flex;
    gap: 6px;
  }
  .chat {
    display: flex;
    flex-direction: column;
    flex: 1;
    min-height: 0;
  }
  .messages {
    flex: 1;
    min-height: 0;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 0 clamp(20px, 5vw, 80px) 80px;
    max-width: 880px;
    margin: 0 auto;
    width: 100%;
  }
  .empty-chat {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    padding: 24px 0;
    animation: fade-scale-in 260ms ease-out both;
  }
  .currents-shell {
    width: min(520px, 92%);
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
  }
  .currents-grid {
    display: grid;
    width: 100%;
    gap: 8px;
    grid-template-columns: repeat(var(--cols), 1fr);
  }
  .current-card {
    display: flex;
    align-items: flex-start;
    gap: 12px;
    text-align: left;
    border: 1px solid var(--border-subtle);
    border-radius: 12px;
    padding: 10px 12px;
    background: var(--bg-element);
    color: var(--text);
    cursor: pointer;
    opacity: 0;
    transform: translateY(4px) scale(0.98);
    animation: card-in 220ms ease-out forwards;
    transition: border-color 120ms ease, opacity 200ms ease, transform 200ms ease;
  }
  .current-card:hover {
    border-color: var(--border-focus);
    transform: translateY(-1px) scale(1.01);
  }
  .current-icon {
    width: 28px;
    height: 28px;
    border-radius: 8px;
    background: var(--bg-active);
    display: grid;
    place-items: center;
    color: var(--text-soft);
    flex-shrink: 0;
  }
  .current-text {
    flex: 1;
    min-width: 0;
  }
  .current-title {
    font-size: 13px;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .current-body {
    font-size: 12px;
    color: var(--text-muted);
    margin-top: 2px;
    line-height: 1.4;
    display: -webkit-box;
    line-clamp: 2;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .current-when {
    font-size: 10px;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
    flex-shrink: 0;
  }
  .bubble {
    max-width: 88%;
    padding: 12px 14px;
    border-radius: 10px;
    background: var(--bg-element);
  }
  .bubble.user {
    align-self: flex-end;
    background: var(--bg-active);
  }
  .bubble.agent {
    align-self: flex-start;
  }
  .who {
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-muted);
    margin-bottom: 4px;
  }
  .bubble-meta {
    display: flex;
    min-width: 0;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
  }
  .stream-marquee {
    min-width: 0;
    max-width: 52%;
    overflow: hidden;
    white-space: nowrap;
    color: var(--text-muted);
    font-size: 10px;
    letter-spacing: 0.03em;
  }
  .stream-marquee span {
    display: inline-block;
    min-width: 100%;
    animation: stream-marquee 7s linear infinite;
  }
  .text {
    font-size: 14px;
    line-height: 1.5;
    color: var(--text);
  }
  .streaming .text {
    background: linear-gradient(110deg, var(--text-muted) 25%, var(--text) 45%, var(--text-muted) 65%);
    background-size: 220% 100%;
    background-clip: text;
    color: transparent;
    animation: shimmer-text 1.5s linear infinite;
  }
  .text :global(p), .text :global(ul), .text :global(ol), .text :global(blockquote), .text :global(pre) {
    margin: 0 0 0.75em;
  }
  .text :global(p:last-child), .text :global(ul:last-child), .text :global(ol:last-child), .text :global(blockquote:last-child), .text :global(pre:last-child) {
    margin-bottom: 0;
  }
  .text :global(h1), .text :global(h2), .text :global(h3) {
    margin: 0 0 0.5em;
    font-size: 1em;
  }
  .text :global(ul), .text :global(ol) {
    padding-left: 1.25em;
  }
  .text :global(blockquote) {
    border-left: 2px solid var(--border-subtle);
    padding-left: 0.75em;
    color: var(--text-muted);
  }
  .text :global(pre) {
    overflow: auto;
    padding: 0.75em;
    border-radius: 6px;
    background: var(--bg-active);
  }
  .text :global(code) {
    font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
  }
  .text :global(a) {
    color: inherit;
    text-decoration: underline;
  }
  .chat-layout.mobile .thread-rail {
    left: 8px;
    width: 120px;
    max-height: 220px;
    padding: 6px;
  }
  .chat-layout.mobile .mode-rail {
    right: 8px;
    width: 120px;
    padding: 6px;
  }
  .chat-layout.mobile .rail-btn {
    font-size: 10px;
    min-height: 28px;
    padding: 5px 4px;
  }
  .chat-layout.mobile .messages {
    padding: 0 12px 72px;
  }
  .chat-layout.mobile .bubble {
    max-width: 94%;
    padding: 8px 10px;
  }
  .chat-layout.mobile .text {
    font-size: 13px;
  }
  .thinking-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    padding: 0 16px;
    font-size: 12px;
    color: var(--text-muted);
    border-top: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    flex-shrink: 0;
  }
  .skeleton-loader {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 4px 0;
  }
  .skeleton-line {
    height: 10px;
    border-radius: 5px;
    background: linear-gradient(90deg, rgba(255, 255, 255, 0.10), rgba(255, 255, 255, 0.20), rgba(255, 255, 255, 0.10));
    background-size: 200% 100%;
    animation: skeleton-shimmer 1.4s linear infinite;
  }
  .skeleton-line:nth-child(1) { width: 100%; }
  .skeleton-line:nth-child(2) { width: 76%; }
  .skeleton-line:nth-child(3) { width: 52%; }
  @keyframes shimmer-text { to { background-position: -220% 0; } }
  @keyframes stream-marquee { 0%, 18% { transform: translateX(0); } 82%, 100% { transform: translateX(-100%); } }
  @keyframes skeleton-shimmer { to { background-position: -200% 0; } }
  @keyframes fade-scale-in {
    from { opacity: 0; transform: scale(0.98); }
    to { opacity: 1; transform: scale(1); }
  }
  @keyframes card-in {
    from { opacity: 0; transform: translateY(4px) scale(0.98); }
    to { opacity: 1; transform: translateY(0) scale(1); }
  }
  .modal-backdrop { position: fixed; inset: 0; z-index: 100; display: grid; place-items: center; padding: 24px; background: rgba(0,0,0,.48); }
  .review-modal { width: min(520px, 100%); max-height: min(560px, calc(100vh - 48px)); display: flex; flex-direction: column; border: 1px solid var(--border-strong); background: var(--bg); box-shadow: 0 16px 48px rgba(0,0,0,.3); }
  .review-modal header { display: flex; align-items: center; justify-content: space-between; padding: 15px 18px; border-bottom: 1px solid var(--border-subtle); }
  .review-modal h2 { margin: 0; font-size: 16px; color: var(--text); }
  .review-modal header p { margin: 3px 0 0; color: var(--text-muted); font-size: 11px; }
  .review-modal button { display: grid; place-items: center; border: 0; background: transparent; color: var(--text-muted); cursor: pointer; }
  .review-modal header button { width: 27px; height: 27px; }
  .review-modal header button:hover { background: var(--bg-hover); color: var(--text); }
  .review-modal footer { display: flex; align-items: center; justify-content: flex-end; padding: 15px 18px; border-top: 1px solid var(--border-subtle); }
  .review-modal footer button { padding: 7px 10px; border: 0; background: var(--bg-element); color: var(--text); border-radius: 6px; cursor: pointer; }
  .review-modal footer button.apply { background: var(--accent); color: #fff; }
  .currents-modal-body { padding: 18px; color: var(--text); font-size: 13px; line-height: 1.6; overflow: auto; }
  .currents-modal-body p { margin: 0 0 12px; }
  .currents-modal-body p:last-child { margin-bottom: 0; }
  @media (prefers-reduced-motion: reduce) {
    .stream-marquee span, .streaming .text, .skeleton-line, .empty-chat, .current-card { animation: none; }
    .thread-rail, .mode-rail, .rail-section, .rail-btn, .current-card { transition: none; }
    .current-card { opacity: 1; transform: none; }
  }
</style>
