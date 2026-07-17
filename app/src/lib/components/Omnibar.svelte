<script lang="ts">
  import { app, showToast, type AppScreen } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { searchSettings } from "$lib/settings-index";
  import {
    getChatThreads,
    searchConversations,
    searchMemories,
    searchNotes,
    searchWorkspaceFiles,
  } from "$lib/tauri";

  type SearchItem = {
    id: string;
    title: string;
    subtitle?: string;
    icon: string;
    category: string;
    action: () => void;
  };

  let query = $state("");
  let results = $state<SearchItem[]>([]);
  let selected = $state(-1);
  let loading = $state(false);
  let inputEl = $state<HTMLInputElement | null>(null);
  let searchTimer: ReturnType<typeof setTimeout> | null = null;
  let mentionMode = $state(false);
  let mentionStart = $state(-1);

  const commands: SearchItem[] = [
    { id: "cmd-new-chat", title: "New chat", icon: "chat", category: "Command", action: () => { app.screen = "chat"; app.activeThreadId = ""; app.chatMode = "chat"; close(); } },
    { id: "cmd-new-note", title: "New note", icon: "note_add", category: "Command", action: () => { app.screen = "workspace"; app.workspaceView = "notes"; app.openNotePath = ""; close(); } },
    { id: "cmd-settings", title: "Settings", icon: "settings", category: "Command", action: () => { app.screen = "settings"; close(); } },
    { id: "cmd-tasks", title: "Tasks", icon: "task_alt", category: "Command", action: () => { app.screen = "workspace"; app.workspaceView = "tasks"; close(); } },
    { id: "cmd-memories", title: "Memories", icon: "psychology", category: "Command", action: () => { app.screen = "timeline"; app.timelineView = "memories"; close(); } },
    { id: "cmd-conversations", title: "Conversations", icon: "forum", category: "Command", action: () => { app.screen = "timeline"; app.timelineView = "conversations"; close(); } },
  ];

  function close() {
    query = "";
    results = [];
    selected = -1;
    mentionMode = false;
    mentionStart = -1;
  }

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

  async function runSearch(q: string) {
    if (!q.trim()) {
      results = [];
      selected = -1;
      return;
    }

    loading = true;
    const items: SearchItem[] = [];

    for (const cmd of commands) {
      if (fuzzyMatch(cmd.title, q) || fuzzyMatch(cmd.category, q)) {
        items.push(cmd);
      }
    }

    try {
      const settingsHits = searchSettings(q);
      for (const hit of settingsHits.slice(0, 5)) {
        items.push({
          id: `setting-${hit.sectionId}-${hit.settingLabel}`,
          title: hit.settingLabel,
          subtitle: hit.sectionLabel,
          icon: "settings",
          category: "Settings",
          action: () => {
            app.settingsSection = hit.sectionId as typeof app.settingsSection;
            app.screen = "settings";
            close();
          },
        });
      }
    } catch { /* settings index not ready */ }

    try {
      const memoryHits = await searchMemories(q, 8);
      for (const hit of memoryHits) {
        items.push({
          id: `memory-${hit.id}`,
          title: hit.title,
          subtitle: `Memory · ${hit.score}%`,
          icon: "psychology",
          category: "Memories",
          action: () => { app.screen = "timeline"; app.timelineView = "memories"; close(); },
        });
      }
    } catch { /* memory search unavailable */ }

    try {
      const noteHits = await searchNotes(q, 6);
      for (const hit of noteHits) {
        const note = hit.note;
        items.push({
          id: `note-${note.path}`,
          title: note.title || note.path.split("/").pop() || note.path,
          subtitle: note.summary || note.path,
          icon: "description",
          category: "Notes",
          action: () => { app.openNotePath = note.path; app.screen = "workspace"; app.workspaceView = "notes"; close(); },
        });
      }
    } catch { /* notes search unavailable */ }

    try {
      const convs = await searchConversations(q, undefined, 6);
      for (const conv of convs) {
        items.push({
          id: `conv-${conv.id}`,
          title: conv.title || "Conversation",
          subtitle: conv.snippet,
          icon: "mic",
          category: "Conversations",
          action: () => { app.openConversationId = String(conv.id); app.screen = "timeline"; app.timelineView = "conversations"; close(); },
        });
      }
    } catch { /* conversation search unavailable */ }

    try {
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
            action: () => { app.activeThreadId = thread.id; app.chatMode = "chat"; app.screen = "chat"; close(); },
          });
        }
      }
    } catch { /* chat threads unavailable */ }

    try {
      const files = await searchWorkspaceFiles(q, 6);
      for (const file of files) {
        const filePath = file.source || file.id;
        items.push({
          id: `file-${file.id}`,
          title: file.title || filePath.split("/").pop() || filePath,
          subtitle: filePath,
          icon: "folder_open",
          category: "Files",
          action: () => { void openFile(filePath); },
        });
      }
    } catch { /* workspace file search unavailable */ }

    results = items;
    selected = -1;
    loading = false;
  }

  async function openFile(filePath: string) {
    try {
      const { openPath } = await import("@tauri-apps/plugin-opener");
      await openPath(filePath);
      close();
    } catch {
      showToast(`Cannot open ${filePath.split("/").pop()}`);
    }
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
    app.omnibarDraft = query;
    detectMention(query, target.selectionStart ?? query.length);

    if (searchTimer) clearTimeout(searchTimer);
    if (!query.trim()) {
      results = [];
      selected = -1;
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
      if (results.length > 0) {
        results = [];
        selected = -1;
      } else {
        inputEl?.blur();
      }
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
        sendChat();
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
    mentionMode = false;
    mentionStart = -1;
    results = [];
    selected = -1;
    queueMicrotask(() => {
      inputEl?.focus();
      const pos = query.length;
      inputEl?.setSelectionRange(pos, pos);
    });
  }

  function sendChat() {
    const content = query.trim();
    if (!content || app.busy) return;
    app.omnibarPendingMessage = content;
    app.screen = "chat";
    app.chatMode = "chat";
    close();
  }

  function onFocus() {
    app.omnibarFocused = true;
  }

  function onBlur() {
    app.omnibarFocused = false;
    setTimeout(() => {
      if (!app.omnibarFocused) {
        results = [];
        selected = -1;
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

<div class="omnibar-container" class:mobile={app.mobile}>
  {#if results.length > 0 && app.omnibarFocused}
    <div class="omnibar-results" class:above={!app.mobile} class:below={app.mobile}>
      {#if loading}
        <div class="omnibar-results-loading">
          <MaterialIcon name="progress_activity" size={14} />
          Searching…
        </div>
      {/if}
      {#each results as item, index (item.id)}
        <button
          type="button"
          class="omnibar-result"
          class:selected={index === selected}
          onclick={() => clickResult(item)}
          onmouseenter={() => (selected = index)}
        >
          <MaterialIcon name={item.icon} size={16} />
          <div class="omnibar-result-text">
            <div class="omnibar-result-title">{item.title}</div>
            {#if item.subtitle}<div class="omnibar-result-subtitle">{item.subtitle}</div>{/if}
          </div>
          <span class="omnibar-result-category">{item.category}</span>
        </button>
      {/each}
    </div>
  {/if}

  <div class="omnibar-bar">
    <MaterialIcon name={mentionMode ? "alternate_email" : "auto_awesome"} size={18} />
    <input
      bind:this={inputEl}
      bind:value={query}
      oninput={onInput}
      onkeydown={onKeydown}
      onfocus={onFocus}
      onblur={onBlur}
      placeholder={mentionMode ? "Search to mention…" : "Search or ask anything…"}
      aria-label="Omnibar — search or send a message"
    />
    {#if query.trim()}
      <button type="button" class="omnibar-send" onclick={sendChat} disabled={app.busy} aria-label={app.busy ? "Omi is thinking" : "Send message"}>
        <MaterialIcon name={app.busy ? "progress_activity" : "arrow_upward"} size={18} />
      </button>
    {/if}
  </div>
</div>

<style>
  .omnibar-container {
    position: relative;
    width: 100%;
  }
  .omnibar-container.mobile {
    padding: 0;
  }
  .omnibar-bar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 14px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    border-radius: 12px;
    transition: border-color 150ms ease;
  }
  .omnibar-bar:focus-within {
    border-color: var(--border-focus, var(--text-muted));
  }
  .omnibar-bar input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    color: var(--text);
    font-size: 14px;
    outline: none;
  }
  .omnibar-bar input::placeholder {
    color: var(--text-muted);
  }
  .omnibar-send {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 32px;
    height: 32px;
    border: 0;
    border-radius: 8px;
    background: var(--text);
    color: var(--bg);
    cursor: pointer;
    flex-shrink: 0;
    transition: opacity 100ms ease;
  }
  .omnibar-send:hover {
    opacity: 0.85;
  }
  .omnibar-send:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .omnibar-results {
    position: absolute;
    left: 0;
    right: 0;
    max-height: 320px;
    overflow-y: auto;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    border-radius: 12px;
    box-shadow: 0 16px 48px rgba(0, 0, 0, 0.35);
    padding: 6px;
    z-index: 100;
  }
  .omnibar-results.above {
    bottom: calc(100% + 6px);
  }
  .omnibar-results.below {
    top: calc(100% + 6px);
  }
  .omnibar-results-loading {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 12px;
    color: var(--text-muted);
    font-size: 13px;
  }
  .omnibar-result {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border-radius: 8px;
    border: 0;
    background: transparent;
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition: background 100ms ease;
  }
  .omnibar-result:hover,
  .omnibar-result.selected {
    background: var(--bg-active);
  }
  .omnibar-result-text {
    flex: 1;
    min-width: 0;
  }
  .omnibar-result-title {
    font-size: 13px;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .omnibar-result-subtitle {
    font-size: 11px;
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .omnibar-result-category {
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-muted);
    padding: 2px 6px;
    border-radius: 4px;
    background: var(--bg-active);
    flex-shrink: 0;
  }
</style>
