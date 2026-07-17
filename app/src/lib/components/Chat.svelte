<script lang="ts">
  import { app, setThreadMessages, showToast, type OmnibarAttachment } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { chatCompletion, createChatThread, deleteChatDraft, getAudioLevel, getMemoryGraph, langgraphChat, linkProjectChat, loadChatDraft, saveChatDraft, saveSettings, startCapture, stopCapture, sttStart, sttStop } from "$lib/tauri";
  import { connectedProviders } from "$lib/provider-models";
  import { chatProviderConfig, selectedChatModel } from "$lib/chat-provider";
  import { chatCommandHelp, parseChatCommand, resolveModelSelection } from "$lib/chat-commands";
  import { chatSystemPrompt } from "$lib/chat-system-prompt";
  import { renderMarkdown } from "$lib/markdown";
  import { refreshProviderModels } from "$lib/provider-model-refresh";
  import { listen } from "@tauri-apps/api/event";
  import { onMount, type Snippet } from "svelte";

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
  const activeModel = $derived(selectedChatModel(activeProvider, app.settings.chatModel, app.providerKeys[activeProvider], app.providerModels));
  const chatProviders = $derived(connectedProviders(app.settings, app.providerKeys));
  const activeProject = $derived(app.projects.find((project) => project.id === app.activeProjectId));
  const streamingText = $derived(app.busy && app.chat.at(-1)?.sender === "assistant" ? app.chat.at(-1)?.text || "" : "");
  const streamingLine = $derived(streamingText.trim().split(/\n+/).filter(Boolean).at(-1) || "Thinking through your context…");

  const normalThreads = $derived(
    [...app.threads]
      .filter((thread) => !thread.isCompanion && thread.id !== app.companionThreadId && !app.companionThreads.some((c) => c.id === thread.id))
      .sort((a, b) => b.updatedAt - a.updatedAt),
  );

  const currents = $derived(
    app.homeCards.filter((card) => ["task", "appointment", "current", "memory"].includes(card.kind)),
  );

  function openThread(id: string) {
    const t = app.threads.find((x) => x.id === id);
    if (!t) return;
    app.activeThreadId = id;
    app.chat = t.messages;
    app.activeProjectId = t.projectId || "";
    if (t.projectId) {
      app.chatMode = "project";
    } else if (t.isCompanion) {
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
    const thread = { id, title: "Companion", preview: "Empty", updatedAt: Date.now(), messages: [], embeds: [], pinned: false, projectId: null, isCompanion: true };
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
    if (mode === "chat" && !app.activeThreadId) {
      await newChat();
    }
  }

  async function openProject(projectId: string) {
    const project = app.projects.find((p) => p.id === projectId);
    if (!project) return;
    app.activeProjectId = projectId;
    const existing = [...app.threads]
      .filter((t) => t.projectId === projectId)
      .sort((a, b) => b.updatedAt - a.updatedAt)[0];
    if (existing) {
      openThread(existing.id);
      return;
    }
    const id = `t-${Date.now()}`;
    const thread = { id, title: project.name, preview: "Empty", updatedAt: Date.now(), messages: [], embeds: [], pinned: false, projectId: project.id };
    try {
      await createChatThread(id, thread.title);
      await linkProjectChat(project.id, id);
      app.threads = [thread, ...app.threads];
      openThread(id);
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Could not open project chat");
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
      app.chatMode = "chat";
      app.activeProjectId = "";
    } catch (err) {
      showToast(err instanceof Error ? err.message : "Could not create chat");
    }
  }

  function openCreateProject() {
    app.workspaceView = "projects";
    app.screen = "workspace";
  }

  async function createCompanion() {
    const name = newCompanionName.trim();
    const personality = newCompanionPersonality.trim();
    if (!name) return;
    const id = `t-${Date.now()}`;
    const thread = { id, title: name, preview: "Empty", updatedAt: Date.now(), messages: [], embeds: [], pinned: false, projectId: null, isCompanion: true, personality };
    try {
      await createChatThread(id, thread.title);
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

  async function send() {
    if (app.omnibarModelPickerOpen) return;
    const content = app.omnibarDraft.trim();
    const pendingAttachments = app.omnibarAttachments;
    if ((!content && !pendingAttachments.length) || app.busy) return;
    if (content && handleSlashCommand(content)) return;
    const threadId = app.activeThreadId || `t-${Date.now()}`;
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
        thread = { ...thread, title: "Companion", projectId: null, isCompanion: true };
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
        const systemPrompt = chatSystemPrompt(app.settings.systemPrompt);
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
      const systemPrompt = chatSystemPrompt(app.settings.systemPrompt);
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
</script>

<div class="chat-layout" class:mobile={app.mobile}>
  <aside class="thread-rail">
    <button
      type="button"
      class="rail-btn companion"
      class:active={app.chatMode === "companion"}
      title="Companion"
      aria-label="Open companion"
      onclick={() => void openCompanion()}
    >
      <span class="truncate">companion</span>
    </button>

    <div class="rail-list">
      {#each normalThreads as thread (thread.id)}
        <button
          type="button"
          class="rail-btn thread"
          class:active={app.activeThreadId === thread.id}
          title={thread.title}
          onclick={() => openThread(thread.id)}
        >
          <span class="truncate">{thread.title}</span>
        </button>
      {/each}
    </div>
  </aside>

  <aside class="mode-rail">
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
      <div class="rail-section">
        <div class="rail-scroll">
          {#each app.projects as project (project.id)}
            <button
              type="button"
              class="rail-btn"
              class:active={app.activeProjectId === project.id}
              onclick={() => void openProject(project.id)}
            >
              <span class="truncate">{project.name}</span>
            </button>
          {/each}
        </div>
        <button type="button" class="rail-btn action" onclick={openCreateProject}>Create project</button>
      </div>
    {:else if app.chatMode === "companion"}
      <div class="rail-section">
        <div class="rail-scroll">
          {#each app.companionThreads as companion (companion.id)}
            <button
              type="button"
              class="rail-btn"
              class:active={app.activeThreadId === companion.id}
              onclick={() => void openCompanion(companion.id)}
            >
              <span class="truncate">{companion.title}</span>
            </button>
          {/each}
        </div>
        {#if companionFormOpen}
          <div class="companion-form">
            <input type="text" placeholder="Name" bind:value={newCompanionName} />
            <textarea placeholder="Personality" bind:value={newCompanionPersonality}></textarea>
            <div class="form-actions">
              <button type="button" class="rail-btn" onclick={() => void createCompanion()}>Create</button>
              <button type="button" class="rail-btn" onclick={cancelCompanionForm}>Cancel</button>
            </div>
          </div>
        {:else}
          <button type="button" class="rail-btn action" onclick={() => (companionFormOpen = true)}>New companion</button>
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
              <div class="currents-grid">
                {#each currents.slice(0, 6) as card (card.id)}
                  <button type="button" class="current-card" onclick={() => { if (card.target === "workspace") { app.screen = "workspace"; if (card.kind === "task") app.workspaceView = "tasks"; } else if (card.target === "timeline") { app.screen = "timeline"; app.timelineView = "memories"; } else { app.screen = "chat"; } }}>
                    <div class="current-icon">
                      <MaterialIcon name={card.kind === "task" ? "task_alt" : card.kind === "appointment" ? "event" : card.kind === "memory" ? "psychology" : "notifications"} size={16} />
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
    top: 72px;
    z-index: 20;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px;
    background: #191919;
    border: 1px solid #252525;
    border-radius: 16px;
    box-shadow: 2px 4px 12px rgba(0, 0, 0, 0.35);
    width: 150px;
    max-height: 260px;
    overflow-y: auto;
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
    border-radius: 8px;
    background: transparent;
    color: rgba(255, 255, 255, 0.55);
    font-size: 12px;
    text-align: left;
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease;
  }
  .rail-btn:hover {
    background: #252525;
    color: #ffffff;
  }
  .rail-btn.active {
    background: #333333;
    color: #ffffff;
  }
  .rail-btn.companion.active {
    color: #f43f5e;
    background: rgba(244, 63, 94, 0.12);
  }
  .rail-btn span {
    display: block;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .mode-rail {
    position: absolute;
    right: 12px;
    top: 72px;
    z-index: 20;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px;
    background: #191919;
    border: 1px solid #252525;
    border-radius: 16px;
    box-shadow: -2px 4px 12px rgba(0, 0, 0, 0.35);
    width: 150px;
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
  .rail-scroll {
    display: flex;
    flex-direction: column;
    align-items: stretch;
    gap: 4px;
    max-height: 180px;
    overflow-y: auto;
  }
  .rail-btn.action {
    background: #252525;
    color: #ffffff;
  }
  .rail-btn.action:hover {
    background: #333333;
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
    transition: border-color 120ms ease, transform 120ms ease;
  }
  .current-card:hover {
    border-color: var(--border-focus);
    transform: translateY(-1px);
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
  @media (prefers-reduced-motion: reduce) {
    .stream-marquee span, .streaming .text, .skeleton-line { animation: none; }
  }
</style>
