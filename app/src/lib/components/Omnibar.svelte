<script lang="ts">
  import { app, showToast, type OmnibarAttachment } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import ProviderModelPicker from "$lib/components/ProviderModelPicker.svelte";
  import { searchSettings } from "$lib/settings-index";
  import { availableProviderModels, connectedProviders } from "$lib/provider-models";
  import { selectedChatModel } from "$lib/chat-provider";
  import { refreshProviderModels } from "$lib/provider-model-refresh";
  import { readChatAttachment } from "$lib/tauri";
  import { open } from "@tauri-apps/plugin-dialog";
  import {
    getChatThreads,
    saveSettings,
    searchConversations,
    searchMemories,
    searchMemorySources,
    searchNotes,
    searchTimeline,
    searchWorkspaceFiles,
    createTask,
    extractKnowledge,
    recordLocation,
  } from "$lib/tauri";
  import { fade } from "svelte/transition";

  type ContextKey = "chat" | "settings" | "conversations" | "rewind" | "memories" | "location" | "projects" | "notes" | "calendar" | "companions";

  type SearchItem = {
    id: string;
    title: string;
    subtitle?: string;
    icon: string;
    category: string;
    action: () => void;
  };

  const contexts: Record<ContextKey, { label: string; placeholder: string; accent: string; plus: string; send: string; showModel: boolean; hints?: string[] }> = {
    chat: { label: "Chat", placeholder: "Message Omi…", accent: "#3b82f6", plus: "Attach files", send: "Send", showModel: true, hints: ["Ask anything", "Summarize", "Plan my day"] },
    settings: { label: "Settings", placeholder: "Search settings…", accent: "#a1a1aa", plus: "Search settings", send: "Search", showModel: false, hints: ["API keys", "Transcription", "Notch mode", "Deepgram key", "Storage", "Shortcuts"] },
    conversations: { label: "Conversations", placeholder: "Search conversations…", accent: "#06b6d4", plus: "New chat", send: "Search", showModel: false, hints: ["Recent calls", "Yesterday's meeting", "Voice memos", "Search transcripts", "Meetings", "Recordings"] },
    rewind: { label: "Timeline", placeholder: "Search timeline…", accent: "#2563eb", plus: "Search timeline", send: "Search", showModel: false, hints: ["Chrome", "VS Code", "Slack", "Email", "App switches", "Search context"] },
    memories: { label: "Memories", placeholder: "Search memories…", accent: "#10b981", plus: "New memory", send: "Search", showModel: false, hints: ["People", "Projects", "Companies", "Tasks", "Search graph", "Recent memories"] },
    location: { label: "Location", placeholder: "Search location…", accent: "#84cc16", plus: "Add location", send: "Search", showModel: false, hints: ["Home", "Work", "Trips", "Places", "Recent locations"] },
    projects: { label: "Projects", placeholder: "Search projects…", accent: "#f97316", plus: "New project", send: "Search", showModel: false, hints: ["README", "Codebase", "Project files", "Search workspace", "Documents"] },
    notes: { label: "Notes", placeholder: "Search, revise, or draft with Omi…", accent: "#f59e0b", plus: "New note", send: "Send", showModel: false, hints: ["Search this note", "Ask Omi to revise a selection", "Draft from an idea"] },
    calendar: { label: "Calendar", placeholder: "Search, plan, or edit events and tasks…", accent: "#0ea5e9", plus: "New event", send: "Search", showModel: false, hints: ["Today", "Next meeting", "Events", "Tasks", "Schedule"] },
    companions: { label: "Companions", placeholder: "Search companions…", accent: "#ec4899", plus: "New companion", send: "Search", showModel: false, hints: ["Omi", "New companion", "Edit companion", "Companion mode", "Personality"] },
  };

  let query = $state("");
  let results = $state<SearchItem[]>([]);
  let selected = $state(-1);
  let loading = $state(false);
  let inputEl = $state<HTMLInputElement | null>(null);
  let searchTimer: ReturnType<typeof setTimeout> | null = null;
  let mentionMode = $state(false);
  let mentionStart = $state(-1);
  let attaching = $state(false);
  let modelQuery = $state("");
  let highlightedModel = $state<{ provider: string; model: string } | null>(null);
  let modelsLoading = $state(false);

  const contextKey = $derived<ContextKey>(
    app.screen === "chat" ? "chat" :
    app.screen === "settings" ? "settings" :
    app.screen === "timeline" ? app.timelineView :
    app.screen === "workspace" ? app.workspaceView :
    "chat"
  );

  const context = $derived(contexts[contextKey]);
  const activeCompanion = $derived(app.threads.find((thread) => thread.id === app.activeThreadId && thread.isCompanion));
  const chatPlaceholder = $derived(activeCompanion ? `Message ${activeCompanion.title}…` : app.predictedNextQuestion || context.placeholder);

  const hasLeftButton = $derived(contextKey === "chat" || contextKey === "conversations");

  const activeProvider = $derived(app.settings.provider);
  const activeModel = $derived(selectedChatModel(activeProvider, app.settings.chatModel, app.providerKeys[activeProvider], app.providerModels));
  const chatProviders = $derived(connectedProviders(app.settings, app.providerKeys));

  const fallbackHint = $derived(context.placeholder);
  const hints = $derived(
    contextKey === "conversations"
      ? (app.conversationSearchHints.length ? app.conversationSearchHints : context.hints || [])
      : (context.hints || [])
  );
  const hintList = $derived(
    hints.length >= 3
      ? hints.slice(0, 3)
      : hints.length > 0
        ? Array.from({ length: 3 }, (_, i) => hints[i % hints.length])
        : [fallbackHint, fallbackHint, fallbackHint]
  );

  const commands: SearchItem[] = [
    { id: "cmd-new-chat", title: "New chat", icon: "chat", category: "Command", action: () => { clearAll(); app.screen = "chat"; app.activeThreadId = ""; app.chatMode = "chat"; } },
    { id: "cmd-new-note", title: "New note", icon: "note_add", category: "Command", action: () => { clearAll(); app.screen = "workspace"; app.workspaceView = "notes"; app.openNotePath = ""; } },
    { id: "cmd-settings", title: "Settings", icon: "settings", category: "Command", action: () => { clearAll(); app.screen = "settings"; } },
    { id: "cmd-tasks", title: "Tasks", icon: "task_alt", category: "Command", action: () => { clearAll(); app.screen = "workspace"; app.workspaceView = "calendar"; app.calendarMode = "tasks"; } },
    { id: "cmd-memories", title: "Memories", icon: "psychology", category: "Command", action: () => { clearAll(); app.screen = "timeline"; app.timelineView = "memories"; } },
    { id: "cmd-conversations", title: "Conversations", icon: "forum", category: "Command", action: () => { clearAll(); app.screen = "timeline"; app.timelineView = "conversations"; } },
  ];

  function clearResults() {
    results = [];
    selected = -1;
    mentionMode = false;
    mentionStart = -1;
  }

  function clearAll() {
    query = "";
    app.omnibarDraft = "";
    app.noteAssistantPrompt = "";
    app.globalSearchQuery = "";
    clearResults();
  }

  $effect(() => {
    if (contextKey === "chat") {
      query = app.omnibarDraft;
    } else {
      query = app.globalSearchQuery;
    }
  });

  function fuzzyMatch(text: string, q: string): boolean {
    const t = text.toLowerCase();
    const needle = q.toLowerCase().trim();
    if (!needle) return true;
    if (t.includes(needle)) return true;
    let index = 0;
    for (const char of t) {
      if (char === needle[index]) index++;
      if (index === needle.length) return true;
    }
    return false;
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
      modelsLoading = false;
    }
  }

  async function runSearch(q: string) {
    if (!q.trim()) {
      clearResults();
      return;
    }

    loading = true;
    const items: SearchItem[] = [];

    if (contextKey !== "chat") {
      for (const cmd of commands) {
        if (fuzzyMatch(cmd.title, q) || fuzzyMatch(cmd.category, q)) {
          items.push(cmd);
        }
      }
    }

    try {
      if (contextKey === "settings") {
        const settingsHits = searchSettings(q);
        for (const hit of settingsHits.slice(0, 8)) {
          items.push({
            id: `setting-${hit.sectionId}-${hit.settingLabel}`,
            title: hit.settingLabel,
            subtitle: hit.sectionLabel,
            icon: "settings",
            category: "Settings",
            action: () => { app.settingsSection = hit.sectionId as typeof app.settingsSection; app.screen = "settings"; clearResults(); },
          });
        }
      } else if (contextKey === "conversations") {
        const convs = await searchConversations(q, undefined, 8);
        for (const conv of convs) {
          items.push({
            id: `conv-${conv.id}`,
            title: conv.title || "Conversation",
            subtitle: conv.snippet,
            icon: "mic",
            category: "Conversations",
            action: () => { app.openConversationId = String(conv.id); app.screen = "timeline"; app.timelineView = "conversations"; clearResults(); },
          });
        }
      } else if (contextKey === "rewind") {
        const timeline = await searchTimeline(q);
        for (const item of timeline.slice(0, 8)) {
          items.push({
            id: `rewind-${item.id}`,
            title: item.app_name || item.segment_type,
            subtitle: item.preview_text,
            icon: "history",
            category: "Rewind",
            action: () => { app.screen = "timeline"; app.timelineView = "rewind"; clearResults(); },
          });
        }
      } else if (contextKey === "memories") {
        const [sources, memoryHits] = await Promise.all([
          searchMemorySources(q, 8).catch(() => [] as import("$lib/tauri").MemorySource[]),
          searchMemories(q, 8).catch(() => [] as import("$lib/tauri").MemorySearchHit[]),
        ]);
        for (const hit of memoryHits) {
          items.push({
            id: `memory-${hit.id}`,
            title: hit.title,
            subtitle: `Memory · ${hit.score}%`,
            icon: "psychology",
            category: "Memories",
            action: () => { app.screen = "timeline"; app.timelineView = "memories"; clearResults(); },
          });
        }
        for (const src of sources) {
          items.push({
            id: `source-${src.id}`,
            title: src.title,
            subtitle: src.source,
            icon: "folder_open",
            category: src.source_type || "Source",
            action: () => { app.screen = "timeline"; app.timelineView = "memories"; clearResults(); },
          });
        }
      } else if (contextKey === "notes") {
        const noteHits = await searchNotes(q, 8);
        for (const hit of noteHits) {
          const note = hit.note;
          items.push({
            id: `note-${note.path}`,
            title: note.title || note.path.split("/").pop() || note.path,
            subtitle: note.summary || note.path,
            icon: "description",
            category: "Notes",
            action: () => { app.openNotePath = note.path; app.screen = "workspace"; app.workspaceView = "notes"; clearResults(); },
          });
        }
      } else if (contextKey === "projects") {
        const files = await searchWorkspaceFiles(q, 8);
        for (const file of files) {
          const filePath = file.source || file.id;
          items.push({
            id: `file-${file.id}`,
            title: file.title || filePath.split("/").pop() || filePath,
            subtitle: filePath,
            icon: "folder_open",
            category: "Files",
            action: () => { void openFile(filePath); clearResults(); },
          });
        }
      } else if (contextKey === "chat") {
        const threads = await getChatThreads();
        const lowerQ = q.toLowerCase();
        for (const thread of threads) {
          const titleMatch = (thread.title || "").toLowerCase().includes(lowerQ);
          const msgMatch = thread.messages.some((m) => m.text.toLowerCase().includes(lowerQ));
          if (titleMatch || msgMatch) {
            const matchMsg = thread.messages.find((m) => m.text.toLowerCase().includes(lowerQ));
            items.push({
              id: `thread-${thread.id}`,
              title: thread.title || "Untitled chat",
              subtitle: matchMsg ? matchMsg.text.slice(0, 80) : thread.messages.at(-1)?.text.slice(0, 80) || "",
              icon: "chat",
              category: "Chats",
              action: () => { app.activeThreadId = thread.id; app.chatMode = "chat"; app.screen = "chat"; clearResults(); },
            });
          }
        }
        const memoryHits = await searchMemories(q, 4).catch(() => [] as import("$lib/tauri").MemorySearchHit[]);
        for (const hit of memoryHits) {
          items.push({
            id: `memory-${hit.id}`,
            title: hit.title,
            subtitle: `Memory · ${hit.score}%`,
            icon: "psychology",
            category: "Memories",
            action: () => { app.screen = "timeline"; app.timelineView = "memories"; clearResults(); },
          });
        }
        const noteHits = await searchNotes(q, 4).catch(() => [] as import("$lib/tauri").NoteSearchHit[]);
        for (const hit of noteHits) {
          const note = hit.note;
          items.push({
            id: `note-${note.path}`,
            title: note.title || note.path.split("/").pop() || note.path,
            subtitle: note.summary || note.path,
            icon: "description",
            category: "Notes",
            action: () => { app.openNotePath = note.path; app.screen = "workspace"; app.workspaceView = "notes"; clearResults(); },
          });
        }
      }
    } catch {}

    results = items;
    selected = -1;
    loading = false;
  }

  async function openFile(filePath: string) {
    try {
      const { openPath } = await import("@tauri-apps/plugin-opener");
      await openPath(filePath);
      clearResults();
    } catch {
      showToast(`Cannot open ${filePath.split("/").pop()}`);
    }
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
      const next: OmnibarAttachment[] = [];
      for (const path of paths) {
        if (app.omnibarAttachments.some((item) => item.path === path) || next.some((item) => item.path === path)) continue;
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
      app.omnibarAttachments = [...app.omnibarAttachments, ...next].slice(0, 8);
      showToast(next.length === 1 ? `Attached ${next[0].name}` : `Attached ${next.length} files`);
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not attach files");
    } finally {
      attaching = false;
    }
  }

  function removeAttachment(id: string) {
    app.omnibarAttachments = app.omnibarAttachments.filter((item) => item.id !== id);
  }

  function plusAction() {
    if (contextKey === "chat") {
      void addAttachments();
      return;
    }
    if (contextKey === "notes") {
      app.openNotePath = "";
      app.screen = "workspace";
      app.workspaceView = "notes";
      return;
    }
    if (contextKey === "conversations") {
      app.activeThreadId = "";
      app.screen = "chat";
      app.chatMode = "chat";
      return;
    }
    if (contextKey === "memories") {
      const text = query.trim();
      if (!text) { showToast("Type a memory to extract"); return; }
      void extractKnowledge(text).then((r) => showToast(`Extracted ${r.entities_added} entities`)).catch((error) => showToast(error instanceof Error ? error.message : "Could not extract memory"));
      return;
    }
    if (contextKey === "projects") {
      app.activeProjectId = "";
      app.screen = "workspace";
      app.workspaceView = "projects";
      return;
    }
    if (contextKey === "calendar") {
      if (app.calendarMode === "tasks") {
        const title = query.trim() || "New task";
        void createTask(title).then(() => showToast(`Task created: ${title}`)).catch((error) => showToast(error instanceof Error ? error.message : "Could not create task"));
        return;
      }
      showToast("Create events in your calendar app");
      return;
    }
    if (contextKey === "settings") {
      app.screen = "settings";
      return;
    }
    if (contextKey === "rewind") {
      void runSearch(query);
      return;
    }
    if (contextKey === "location") {
      if (!("geolocation" in navigator)) {
        showToast("Location capture coming soon");
        return;
      }
      navigator.geolocation.getCurrentPosition(
        (position) => {
          void recordLocation(position.coords.latitude, position.coords.longitude).catch(() => {
            showToast("Location capture coming soon");
          });
        },
        () => showToast("Location capture coming soon"),
      );
      return;
    }
    app.activeThreadId = "";
    app.screen = "chat";
    app.chatMode = "chat";
  }

  function startMeetingAction() {
    app.startMeetingRequested = true;
    app.screen = "timeline";
    app.timelineView = "conversations";
    clearResults();
  }

  function detectMention(text: string, cursor: number) {
    const before = text.slice(0, cursor);
    const atIdx = before.lastIndexOf("@");
    if (atIdx === -1) {
      mentionMode = false;
      mentionStart = -1;
      return;
    }
    const afterAt = text.slice(atIdx + 1, cursor);
    if (afterAt.includes(" ") && afterAt.trim().length > 0) {
      mentionMode = false;
      return;
    }
    mentionMode = true;
    mentionStart = atIdx;
  }

  function onInput(e: Event) {
    const target = e.target as HTMLInputElement;
    query = target.value;
    if (contextKey === "chat") {
      app.omnibarDraft = query;
      detectMention(query, target.selectionStart ?? query.length);
    } else {
      app.globalSearchQuery = query;
    }

    if (searchTimer) clearTimeout(searchTimer);
    if (!query.trim()) {
      clearResults();
      return;
    }
    if (contextKey === "chat" && !mentionMode) {
      loading = false;
      return;
    }
    loading = true;
    const q = query;
    searchTimer = setTimeout(() => void runSearch(q), 200);
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      if (app.omnibarModelPickerOpen) {
        app.omnibarModelPickerOpen = false;
        return;
      }
      if (results.length > 0) {
        clearResults();
      } else {
        inputEl?.blur();
      }
      return;
    }

    if (app.omnibarModelPickerOpen) {
      if (e.key === "ArrowDown") { e.preventDefault(); moveHighlightedModel(1); return; }
      if (e.key === "ArrowUp") { e.preventDefault(); moveHighlightedModel(-1); return; }
      if (e.key === "Enter") { e.preventDefault(); confirmHighlightedModel(); return; }
      return;
    }

    if (e.key === "ArrowDown" && results.length > 0) {
      e.preventDefault();
      selected = Math.min(selected + 1, results.length - 1);
      return;
    }

    if (e.key === "ArrowUp" && results.length > 0) {
      e.preventDefault();
      selected = Math.max(selected - 1, 0);
      return;
    }

    if (e.key === "Tab" && selected >= 0 && results[selected]) {
      e.preventDefault();
      insertMention(results[selected]);
      return;
    }

    if (e.key === "Enter") {
      e.preventDefault();
      if (mentionMode && selected >= 0 && results[selected]) {
        insertMention(results[selected]);
      } else {
        submit();
      }
      return;
    }
  }

  function insertMention(item: SearchItem) {
    const mention = `@[${item.category}: ${item.title}] `;
    if (mentionStart >= 0) {
      query = query.slice(0, mentionStart) + mention + query.slice(inputEl?.selectionStart ?? query.length);
    } else {
      query += mention;
    }
    app.omnibarDraft = query;
    clearResults();
    queueMicrotask(() => {
      inputEl?.focus();
      const pos = query.length;
      inputEl?.setSelectionRange(pos, pos);
    });
  }

  function submit() {
    const content = query.trim();
    if (app.busy) return;
    if (contextKey === "chat") {
      if (!content && !app.omnibarAttachments.length) return;
      app.omnibarPendingMessage = content;
      app.screen = "chat";
      app.chatMode = "chat";
      query = "";
      app.omnibarDraft = "";
      clearResults();
      return;
    }
    if (!content) return;
    if (contextKey === "notes") {
      app.noteAssistantPrompt = content;
      query = "";
      app.globalSearchQuery = "";
      clearResults();
      return;
    }
    app.globalSearchQuery = content;
    void runSearch(content).then(() => {
      if (results.length > 0) {
        selected = 0;
        clickResult(results[0]);
      }
    });
    app.omnibarSubmittedAt = Date.now();
  }

  function openModelPicker() {
    if (!chatProviders.length) {
      showToast("Connect a provider in Settings → Providers.");
      return;
    }
    app.omnibarModelPickerOpen = true;
    modelQuery = "";
    if (activeProvider) void refreshModels(activeProvider);
    queueMicrotask(() => inputEl?.focus());
  }

  function closeModelPicker() {
    app.omnibarModelPickerOpen = false;
    modelQuery = "";
    highlightedModel = null;
  }

  function selectModel(provider: string, model: string) {
    app.settings.provider = provider;
    app.settings.chatModel = model;
    app.providerKeys = { ...app.providerKeys, [provider]: { ...app.providerKeys[provider], key: app.providerKeys[provider]?.key || "", model } };
    app.settings.providerKeys = app.providerKeys;
    app.omnibarModelPickerOpen = false;
    modelQuery = "";
    highlightedModel = null;
    void saveSettings(app.settings);
    showToast(`${provider} · ${model}`);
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

  function onFocus() {
    app.omnibarFocused = true;
  }

  function onBlur() {
    app.omnibarFocused = false;
    setTimeout(() => {
      if (!app.omnibarFocused && !app.omnibarModelPickerOpen) {
        clearResults();
      }
    }, 150);
  }

  function clickResult(item: SearchItem) {
    item.action();
  }

  $effect(() => {
    if (app.omnibarPendingMessage === "" && app.screen === "chat" && inputEl) {
      queueMicrotask(() => inputEl?.focus());
    }
  });
</script>

<div class="relative w-full max-w-[560px] mx-auto" style="--omni-accent: {context.accent}">
  {#if app.omnibarAttachments.length > 0}
    <div class="flex flex-wrap gap-2 px-3 pb-2">
      {#each app.omnibarAttachments as file (file.id)}
        <div class="flex items-center gap-1.5 px-2 py-1 rounded-md bg-bg-element text-xs text-text-soft border border-border-subtle">
          <span class="truncate max-w-[140px]">{file.name}</span>
          <span class="text-text-muted">{file.sizeLabel}</span>
          <button type="button" class="text-text-muted hover:text-text" aria-label="Remove attachment" onclick={() => removeAttachment(file.id)}>
            <MaterialIcon name="close" size={14} />
          </button>
        </div>
      {/each}
    </div>
  {/if}

  {#if app.omnibarModelPickerOpen && contextKey === "chat"}
    <div class="absolute left-0 right-0 bottom-full mb-2 max-h-72 overflow-y-auto rounded-2xl border border-border-subtle bg-bg-elevated shadow-lg p-2 z-50">
      <ProviderModelPicker
        providers={chatProviders}
        credentials={app.providerKeys}
        discovered={app.providerModels}
        provider={activeProvider}
        model={activeModel}
        loading={modelsLoading}
        bind:query={modelQuery}
        bind:open={app.omnibarModelPickerOpen}
        bind:highlighted={highlightedModel}
        onValueChange={selectModel}
        onProviderChange={(provider) => void refreshModels(provider)}
      />
    </div>
  {/if}

  {#if results.length > 0 && app.omnibarFocused}
    <div class="absolute left-0 right-0 bottom-full mb-2 max-h-80 overflow-y-auto rounded-2xl border border-border-subtle bg-bg-elevated shadow-lg p-1.5 z-40">
      {#if loading}
        <div class="flex items-center gap-2 px-3 py-2 text-text-muted text-sm">
          <MaterialIcon name="progress_activity" size={14} />
          Searching…
        </div>
      {/if}
      {#each results as item, index (item.id)}
        <button
          type="button"
          class="w-full flex items-center gap-2.5 px-2.5 py-2 rounded-xl border-0 bg-transparent text-text text-left cursor-pointer transition-colors hover:bg-bg-active"
          class:bg-bg-active={index === selected}
          onclick={() => clickResult(item)}
          onmouseenter={() => (selected = index)}
        >
          <MaterialIcon name={item.icon} size={16} class="text-text-muted" />
          <div class="flex-1 min-w-0">
            <div class="text-sm font-medium truncate">{item.title}</div>
            {#if item.subtitle}<div class="text-xs text-text-muted truncate">{item.subtitle}</div>{/if}
          </div>
          <span class="text-[10px] uppercase tracking-wide text-text-muted px-1.5 py-0.5 rounded bg-bg-active flex-shrink-0">{item.category}</span>
        </button>
      {/each}
    </div>
  {/if}

  {#key contextKey}
  <div in:fade={{ duration: 140 }} out:fade={{ duration: 100 }} class="flex items-center gap-1 px-2 py-2 rounded-full bg-[#191919] border border-[#252525] shadow-lg transition-all duration-200 focus-within:border-[var(--omni-accent)]" role="search">
    {#if contextKey === "chat"}
      <button
        type="button"
        class="group flex items-center justify-center w-10 h-10 rounded-full border-0 bg-transparent text-text-muted cursor-pointer transition-all duration-200 hover:bg-bg-element hover:text-text"
        class:opacity-50={attaching}
        aria-label={context.plus}
        onclick={plusAction}
        disabled={attaching}
      >
        <MaterialIcon
          name="add"
          size={20}
          class="transition-opacity duration-200 {query ? 'text-[var(--omni-accent)] opacity-100' : 'text-text-muted opacity-60 group-hover:opacity-100'}"
        />
      </button>
    {:else if contextKey === "conversations"}
      <button
        type="button"
        class="group flex items-center justify-center w-10 h-10 rounded-full border-0 bg-transparent text-text-muted cursor-pointer transition-all duration-200 hover:bg-bg-element hover:text-text"
        aria-label="Start meeting"
        onclick={startMeetingAction}
      >
        <MaterialIcon name="mic" size={20} class="opacity-70 group-hover:opacity-100 transition-opacity duration-200" />
      </button>
    {/if}

    <input
      bind:this={inputEl}
      bind:value={query}
      oninput={onInput}
      onkeydown={onKeydown}
      onfocus={onFocus}
      onblur={onBlur}
      placeholder={contextKey === "chat" ? chatPlaceholder : ""}
      aria-label="{context.label} — type to search or chat"
      class="flex-1 min-w-0 bg-transparent border-0 text-text text-sm outline-none placeholder:text-text-muted {hasLeftButton ? '' : 'pl-3'}"
    />

    {#if !query && !app.omnibarFocused && contextKey !== "chat"}
      <div class="omnibar-hint-track pointer-events-none text-sm text-text-muted" aria-hidden="true" transition:fade={{ duration: 200 }} style:left={contextKey === "conversations" ? "3rem" : hasLeftButton ? "0.5rem" : "0.75rem"}>
        <div class="omnibar-hints">
          {#each hintList as hint, index (index)}
            <span>{hint}</span>
          {/each}
        </div>
      </div>
    {/if}

    {#if context.showModel}
      <button
        type="button"
        class="hidden sm:flex items-center gap-1 px-3 h-9 rounded-full border-0 bg-[#252525] text-text-muted text-xs cursor-pointer transition-colors hover:bg-[#333333] hover:text-text"
        aria-label="Select model"
        onclick={openModelPicker}
      >
        <MaterialIcon name="psychology" size={16} class="text-[var(--omni-accent)]" />
        <span class="truncate max-w-[132px]">{activeProvider ? `${activeProvider} · ${activeModel || "Model"}` : "Model"}</span>
      </button>
    {/if}

    <button
      type="button"
      class="flex items-center justify-center w-10 h-10 rounded-full border-0 cursor-pointer transition-all duration-200 flex-shrink-0"
      class:bg-[var(--omni-accent)]={query.trim() || app.omnibarAttachments.length > 0}
      class:text-bg={query.trim() || app.omnibarAttachments.length > 0}
      class:bg-[#252525]={!query.trim() && app.omnibarAttachments.length === 0}
      class:text-text-muted={!query.trim() && app.omnibarAttachments.length === 0}
      class:opacity-50={app.busy}
      aria-label={context.send}
      onclick={submit}
      disabled={app.busy}
    >
      <MaterialIcon name="arrow_upward" size={20} />
    </button>
  </div>
  {/key}
</div>

<style>
  .omnibar-hint-track {
    position: absolute;
    top: 50%;
    left: 3rem;
    right: 6rem;
    height: 1.25em;
    overflow: hidden;
    transform: translateY(-50%);
  }
  .omnibar-hints {
    position: absolute;
    top: 0;
    left: 0;
    display: flex;
    flex-direction: column;
    animation: omnibar-hint-scroll 9s linear infinite;
  }
  .omnibar-hints span {
    display: block;
    height: 1.25em;
    line-height: 1.25em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  @keyframes omnibar-hint-scroll {
    0%, 30% { transform: translateY(0); }
    33.33%, 63.33% { transform: translateY(-1.25em); }
    66.66%, 96.66% { transform: translateY(-2.5em); }
    100% { transform: translateY(0); }
  }
</style>
