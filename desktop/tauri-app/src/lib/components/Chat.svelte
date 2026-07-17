<script lang="ts">
  import { app, setThreadMessages, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { Textarea } from "kumo-svelte";
  import { chatCompletion, createChatThread, deleteChatDraft, getAudioLevel, getMemoryGraph, langgraphChat, loadChatDraft, readChatAttachment, saveChatDraft, saveSettings, startCapture, stopCapture, sttStart, sttStop } from "$lib/tauri";
  import { availableProviderModels, connectedProviders } from "$lib/provider-models";
  import ProviderModelPicker from "$lib/components/ProviderModelPicker.svelte";
  import { chatProviderConfig, selectedChatModel } from "$lib/chat-provider";
  import { chatCommandHelp, parseChatCommand, resolveModelSelection } from "$lib/chat-commands";
  import { chatSystemPrompt } from "$lib/chat-system-prompt";
  import { renderMarkdown } from "$lib/markdown";
  import { refreshProviderModels } from "$lib/provider-model-refresh";
  import { formatRecordingDuration } from "$lib/recording-duration";
  import { listen } from "@tauri-apps/api/event";
  import { open } from "@tauri-apps/plugin-dialog";
  import { onMount, type Snippet } from "svelte";

  type ChatAttachment = {
    id: string;
    name: string;
    path: string;
    sizeLabel: string;
    content?: string;
  };

  let { children }: { children?: Snippet } = $props();

  let draft = $state("");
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
  let modelPickerOpen = $state(false);
  let modelQuery = $state("");
  let highlightedModel = $state<{ provider: string; model: string } | null>(null);
  let attachments = $state<ChatAttachment[]>([]);
  let attaching = $state(false);
  const streamingThreads = new Set<string>();

  onMount(() => {
    let unlistenTranscript: (() => void) | undefined;
    let unlistenError: (() => void) | undefined;
    let unlistenChatStream: (() => void) | undefined;
    let unlistenAgent: (() => void) | undefined;
    void listen<{ transcript: string; is_final: boolean }>("stt-transcript", (event) => {
      if (event.payload.is_final) {
        draft = [draft, event.payload.transcript].filter(Boolean).join(" ");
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
      draft = event.payload;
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

  function selectModel(provider: string, model: string) {
    app.settings.provider = provider;
    app.settings.chatModel = model;
    app.providerKeys = { ...app.providerKeys, [provider]: { ...app.providerKeys[provider], key: app.providerKeys[provider]?.key || "", model } };
    app.settings.providerKeys = app.providerKeys;
    modelPickerOpen = false;
    modelQuery = "";
    highlightedModel = null;
    void saveSettings(app.settings);
    showToast(`${provider} · ${model}`);
  }

  function basename(path: string) {
    const parts = path.split(/[/\\]/).filter(Boolean);
    return parts.at(-1) || path;
  }

  function formatBytes(size: number) {
    if (size < 1024) return `${size} B`;
    if (size < 1024 * 1024) return `${Math.round(size / 102.4) / 10} KB`;
    return `${Math.round(size / (1024 * 102.4)) / 10} MB`;
  }

  async function addAttachments() {
    if (attaching || app.busy) return;
    attaching = true;
    try {
      const selected = await open({
        multiple: true,
        title: "Attach files",
        filters: [
          { name: "Documents", extensions: ["txt", "md", "markdown", "json", "csv", "tsv", "log", "yml", "yaml", "toml", "rs", "ts", "tsx", "js", "jsx", "py", "go", "swift", "java", "kt", "c", "h", "cpp", "hpp", "css", "html", "xml", "sql"] },
          { name: "All files", extensions: ["*"] },
        ],
      });
      if (!selected) return;
      const paths = Array.isArray(selected) ? selected : [selected];
      const next: ChatAttachment[] = [];
      for (const path of paths) {
        if (attachments.some((item) => item.path === path) || next.some((item) => item.path === path)) continue;
        const content = await readChatAttachment(path);
        next.push({
          id: `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
          name: basename(path),
          path,
          sizeLabel: formatBytes(new TextEncoder().encode(content).length),
          content,
        });
      }
      if (!next.length) {
        showToast("No new attachments selected");
        return;
      }
      attachments = [...attachments, ...next].slice(0, 8);
      showToast(next.length === 1 ? `Attached ${next[0].name}` : `Attached ${next.length} files`);
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not attach files");
    } finally {
      attaching = false;
    }
  }

  function removeAttachment(id: string) {
    attachments = attachments.filter((item) => item.id !== id);
  }

  function buildAttachmentPrompt(content: string, files: ChatAttachment[]) {
    if (!files.length) return content;
    const blocks = files.map((file) => {
      const body = (file.content || "").trim();
      const clipped = body.length > 12000 ? `${body.slice(0, 12000)}\n…[truncated]` : body;
      return `Attachment: ${file.name}\n\`\`\`\n${clipped}\n\`\`\``;
    });
    return [content.trim(), blocks.join("\n\n")].filter(Boolean).join("\n\n");
  }

  function openModelPicker(query = "") {
    if (!chatProviders.length) {
      showToast("Connect a provider in Settings → Providers.");
      return;
    }
    modelPickerOpen = true;
    modelQuery = query;
    if (activeProvider) void refreshModels(activeProvider);
    queueMicrotask(() => document.getElementById("chat-composer")?.focus());
  }

  function closeModelPicker() {
    modelPickerOpen = false;
    modelQuery = "";
    highlightedModel = null;
  }

  function confirmHighlightedModel() {
    if (!highlightedModel) return;
    selectModel(highlightedModel.provider, highlightedModel.model);
  }

  function moveHighlightedModel(delta: number) {
    const provider = highlightedModel?.provider || activeProvider || chatProviders[0];
    if (!provider) return;
    const models = availableProviderModels(provider, app.providerKeys[provider], app.providerModels[provider]).filter((name) => {
      const term = modelQuery.trim().toLowerCase();
      return !term || name.toLowerCase().includes(term) || provider.toLowerCase().includes(term);
    });
    if (!models.length) return;
    const current = highlightedModel?.provider === provider ? models.indexOf(highlightedModel.model) : -1;
    const next = (current < 0 ? 0 : current + delta + models.length) % models.length;
    highlightedModel = { provider, model: models[next] };
  }

  function handleSlashCommand(content: string): boolean {
    const command = parseChatCommand(content);
    if (!command) return false;
    if (command.kind === "help") {
      showToast(chatCommandHelp());
      draft = "";
      resize();
      return true;
    }
    if (command.query) {
      const match = resolveModelSelection(command.query, chatProviders, app.providerKeys, app.providerModels);
      if (match) {
        selectModel(match.provider, match.model);
        draft = "";
        resize();
        return true;
      }
    }
    openModelPicker(command.query);
    draft = "";
    resize();
    return true;
  }

  async function send() {
    if (modelPickerOpen) return;
    const content = draft.trim();
    const pendingAttachments = attachments;
    if ((!content && !pendingAttachments.length) || app.busy) return;
    if (content && handleSlashCommand(content)) return;
    const threadId = app.activeThreadId || `t-${Date.now()}`;
    app.busy = true;
    draft = "";
    attachments = [];
    try { await deleteChatDraft(threadId); } catch {}
    resize();
    const displayText = content || pendingAttachments.map((file) => file.name).join(", ");
    const promptText = buildAttachmentPrompt(content, pendingAttachments);
    const userMessage = { sender: "user", text: displayText, timestamp: "" };
    if (!app.activeThreadId) {
      const thread = { id: threadId, title: "New chat", preview: displayText.slice(0, 80), updatedAt: Date.now(), messages: [] };
      await createChatThread(thread.id, thread.title);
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
        projectId: app.chatMode === "general" ? app.activeProjectId || undefined : undefined,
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
      draft = content;
      attachments = pendingAttachments;
      showToast(err instanceof Error ? err.message : "Chat failed");
    } finally {
      app.busy = false;
      queueMicrotask(() => document.getElementById("chat-composer")?.focus());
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
        // Poll audio level and drive waveform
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

  function onKey(e: KeyboardEvent) {
    if (modelPickerOpen) {
      if (e.key === "Escape") {
        e.preventDefault();
        closeModelPicker();
        return;
      }
      if (e.key === "ArrowRight" || e.key === "ArrowDown") {
        e.preventDefault();
        moveHighlightedModel(1);
        return;
      }
      if (e.key === "ArrowLeft" || e.key === "ArrowUp") {
        e.preventDefault();
        moveHighlightedModel(-1);
        return;
      }
      if (e.key === "Enter" && !e.shiftKey) {
        e.preventDefault();
        confirmHighlightedModel();
        return;
      }
    }
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      void send();
    }
  }

  function toggleModelPicker() {
    if (modelPickerOpen) closeModelPicker();
    else openModelPicker();
  }

  async function onAddButton() {
    if (modelPickerOpen) {
      closeModelPicker();
      return;
    }
    await addAttachments();
  }

  function resize() {
    if (modelPickerOpen) return;
    const textarea = document.getElementById("chat-composer") as HTMLTextAreaElement | null;
    if (!textarea) return;
    textarea.style.height = "auto";
    textarea.style.height = `${Math.min(textarea.scrollHeight, 160)}px`;
  }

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
        if (app.activeThreadId === threadId) draft = savedDraft || "";
      })
      .catch(() => {})
      .finally(() => {
        if (app.activeThreadId === threadId) draftReady = true;
      });
  });

  $effect(() => {
    const threadId = app.activeThreadId;
    draft;
    queueMicrotask(resize);
    if (draftTimer) clearTimeout(draftTimer);
    if (!draftReady || !threadId) return;
    draftTimer = window.setTimeout(() => void saveChatDraft(threadId, draft), 350);
  });

  $effect(() => {
    const last = app.chat.at(-1);
    void last?.text;
    queueMicrotask(() => requestAnimationFrame(anchorScroll));
  });
</script>

<div class="chat" class:mobile={app.mobile}>
  <div class="messages" bind:this={scroller}>
    {#if app.chat.length === 0}
      {@render children?.()}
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

  <div class="mt-auto shrink-0 overflow-hidden rounded-[10px] bg-[var(--bg-active)] font-[system-ui,sans-serif] antialiased [font-synthesis:none]">
    {#if app.chatMode === "general" && activeProject}
      <div class="flex items-center gap-1.5 border-b border-[var(--border-subtle)] px-2.5 py-1.5 text-[11px] text-[var(--text-muted)]">
        <MaterialIcon name="folder" size={13} /> <span>{activeProject.name}</span><span>· Omi context</span>
      </div>
    {:else if app.chatMode === "companion"}
      <div class="flex items-center gap-1.5 border-b border-[var(--border-subtle)] px-2.5 py-1.5 text-[11px] text-[var(--text-muted)]"><MaterialIcon name="favorite" size={13} /> Companion</div>
    {/if}
    {#if modelPickerOpen}
      <ProviderModelPicker
        providers={chatProviders}
        credentials={app.providerKeys}
        discovered={app.providerModels}
        provider={activeProvider}
        model={activeModel}
        loading={modelsLoading}
        bind:query={modelQuery}
        bind:open={modelPickerOpen}
        bind:highlighted={highlightedModel}
        onValueChange={selectModel}
      />
    {:else if attachments.length}
      <div class="flex flex-wrap gap-1.5 border-b border-[var(--border-subtle)] px-2.5 pt-2.5 pb-2">
        {#each attachments as file (file.id)}
          <div class="inline-flex max-w-full items-center gap-1.5 rounded-[10px] bg-black/30 px-2 py-1 text-[11px] text-[var(--text)]">
            <MaterialIcon name="attach_file" size={13} />
            <span class="min-w-0 max-w-[180px] overflow-hidden text-ellipsis whitespace-nowrap">{file.name}</span>
            <span class="text-[var(--text-muted)]">{file.sizeLabel}</span>
            <button
              type="button"
              class="m-0 inline-flex items-center border-0 bg-transparent p-0 text-[var(--text-muted)] cursor-pointer hover:text-[var(--text)]"
              onclick={() => removeAttachment(file.id)}
              aria-label={`Remove ${file.name}`}
            >
              <MaterialIcon name="close" size={13} />
            </button>
          </div>
        {/each}
      </div>
    {/if}

    <div class="relative min-h-[60px] overflow-hidden rounded-[10px] bg-[var(--bg-elevated)]">
      <Textarea
        id="chat-composer"
        value={modelPickerOpen ? modelQuery : draft}
        onValueChange={(value) => {
          const next = String(value ?? "");
          if (modelPickerOpen) {
            modelQuery = next;
            return;
          }
          draft = next;
          resize();
        }}
        onkeydown={onKey}
        class="chat-composer !min-h-[60px] !max-h-40 !resize-none !rounded-[10px] !border-0 !bg-transparent !px-3.5 !py-3.5 !text-base !leading-6 !text-[var(--text)] !ring-0 focus:!ring-0 placeholder:!text-[var(--text-muted)]"
        placeholder={modelPickerOpen ? "Search for models..." : app.busy ? "" : attachments.length ? "Add a note about these files..." : "Talk to omi..."}
        disabled={app.busy && !modelPickerOpen}
        aria-label={modelPickerOpen ? "Search for models" : app.busy ? "Omi is thinking" : "Talk to omi"}
      />
      {#if app.busy && !modelPickerOpen}
        <div class="thinking-shimmer pointer-events-none" aria-hidden="true">
          <MaterialIcon name="progress_activity" size={14} />
          <span class="thinking-text">Omi is thinking…</span>
        </div>
      {/if}
    </div>

    <div class="flex h-[30px] items-center gap-2.5 px-2.5">
      <div class="flex min-w-0 flex-1 items-center justify-between gap-2.5">
        <div class="flex min-w-0 items-center gap-2.5">
          <button
            type="button"
            class="m-0 inline-flex shrink-0 items-center border-0 bg-transparent p-0 text-xs leading-4 text-[var(--text)] cursor-pointer opacity-90 hover:opacity-100 disabled:opacity-50"
            onclick={() => void onAddButton()}
            disabled={attaching || app.busy}
            aria-label="Attach files"
            title="Attach files"
          >
            <MaterialIcon name={attaching ? "progress_activity" : "add"} size={14} />
          </button>
          <button
            type="button"
            class="m-0 inline-flex min-w-0 items-center gap-1.5 border-0 bg-transparent p-0 text-xs leading-4 text-[var(--text)] cursor-pointer disabled:opacity-50"
            onclick={toggleModelPicker}
            disabled={!chatProviders.length && !modelsLoading}
            aria-expanded={modelPickerOpen}
            aria-label="Chat model"
          >
            {#if app.mobile}
              <MaterialIcon name="tune" size={14} />
            {:else}
              <span class="min-w-0 max-w-[180px] overflow-hidden text-ellipsis whitespace-nowrap">
                {modelsLoading && !activeModel ? "Loading models…" : activeModel || "Choose model"}
              </span>
            {/if}
          </button>
          {#if recording}<span class="text-xs leading-4 text-[var(--danger)] tabular-nums">{formatRecordingDuration(recordingSeconds)}</span>{/if}
          {#if liveTranscript}<span class="min-w-0 max-w-[180px] overflow-hidden text-ellipsis whitespace-nowrap text-xs leading-4 text-[var(--text-muted)]">{liveTranscript}</span>{/if}
        </div>
        <div class="flex shrink-0 items-center gap-2.5">
          <button
            type="button"
            class="mic-btn {recording ? 'recording' : ''}"
            onclick={toggleRecord}
            aria-label={recording ? "Stop recording" : "Record audio"}
            title={recording ? "Stop recording" : "Record audio"}
          >
            {#if recording}
              <span class="waveform" aria-hidden="true">
                {#each waveformBars as bar, i (i)}
                  <span class="wave-bar" style="height: {Math.max(3, Math.min(20, 3 + bar * 17))}px; transition-delay: {i * 20}ms;"></span>
                {/each}
              </span>
            {:else}
              <MaterialIcon name="mic" size={14} />
            {/if}
          </button>
          <button
            type="button"
            class="m-0 inline-flex items-center border-0 bg-transparent p-0 text-xs leading-4 text-[var(--text)] cursor-pointer disabled:opacity-40"
            onclick={() => {
              if (modelPickerOpen) confirmHighlightedModel();
              else void send();
            }}
            disabled={modelPickerOpen ? !highlightedModel : app.busy || (!draft.trim() && !attachments.length)}
            aria-label={modelPickerOpen ? "Select model" : "Send"}
          >
            <MaterialIcon name="arrow_upward" size={14} />
          </button>
        </div>
      </div>
    </div>
  </div>
</div>

<style>
  .chat {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    gap: 0;
  }
  .messages {
    flex: 1;
    min-height: 0;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 10px;
    padding: 0 0 16px;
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
  :global(.chat-composer) {
    width: 100%;
    border: 0;
    outline: none;
    resize: none;
    background: transparent;
    color: var(--text);
    font: inherit;
    field-sizing: content;
  }
  :global(.chat-composer):disabled {
    opacity: 0.6;
  }
  .chat.mobile .messages {
    padding: 0 0 8px;
  }
  .chat.mobile .bubble {
    max-width: 94%;
    padding: 8px 10px;
  }
  .chat.mobile .text {
    font-size: 13px;
  }
  .thinking-shimmer {
    position: absolute;
    top: 14px;
    left: 14px;
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 16px;
    line-height: 24px;
    color: var(--text-muted);
    pointer-events: none;
    z-index: 1;
  }
  .thinking-shimmer :global(.material-symbols-outlined) {
    animation: spin 1s linear infinite;
  }
  .thinking-shimmer .thinking-text {
    background: linear-gradient(110deg, var(--text-muted) 25%, var(--text) 45%, var(--text-muted) 65%);
    background-size: 220% 100%;
    -webkit-background-clip: text;
    background-clip: text;
    color: transparent;
    animation: shimmer-text 1.5s linear infinite;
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
  @keyframes spin { to { transform: rotate(360deg); } }
  .mic-btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 0;
    background: transparent;
    padding: 0;
    color: var(--text);
    cursor: pointer;
    transition: color 160ms ease;
  }
  .mic-btn.recording {
    color: var(--danger);
  }
  .waveform {
    display: flex;
    align-items: center;
    gap: 2px;
    height: 20px;
  }
  .wave-bar {
    width: 2.5px;
    min-height: 3px;
    border-radius: 2px;
    background: currentColor;
    transition: height 80ms ease;
    will-change: height;
  }
  @media (prefers-reduced-motion: reduce) {
    .stream-marquee span, .streaming .text, .thinking-shimmer .thinking-text, .thinking-shimmer :global(.material-symbols-outlined), .skeleton-line { animation: none; }
    .wave-bar { transition: none; }
  }
</style>
