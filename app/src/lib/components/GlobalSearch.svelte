<script lang="ts">
  import { app, showToast } from "$lib/app.svelte";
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
  let selected = $state(0);
  let loading = $state(false);
  let inputEl = $state<HTMLInputElement | null>(null);
  let searchTimer: ReturnType<typeof setTimeout> | null = null;

  const commands: SearchItem[] = [
    { id: "cmd-new-chat", title: "New chat", icon: "chat", category: "Command", action: () => { app.screen = "chat"; app.activeThreadId = ""; app.chatMode = "chat"; close(); } },
    { id: "cmd-new-note", title: "New note", icon: "note_add", category: "Command", action: () => { app.screen = "workspace"; app.workspaceView = "notes"; app.openNotePath = ""; close(); } },
    { id: "cmd-settings", title: "Settings", icon: "settings", category: "Command", action: () => { app.screen = "settings"; close(); } },
    { id: "cmd-tasks", title: "Tasks", icon: "task_alt", category: "Command", action: () => { app.screen = "workspace"; app.workspaceView = "tasks"; close(); } },
    { id: "cmd-memories", title: "Memories", icon: "psychology", category: "Command", action: () => { app.screen = "timeline"; app.timelineView = "memories"; close(); } },
    { id: "cmd-conversations", title: "Conversations", icon: "forum", category: "Command", action: () => { app.screen = "timeline"; app.timelineView = "conversations"; close(); } },
    { id: "cmd-devices", title: "Devices", icon: "bluetooth", category: "Command", action: () => { app.screen = "settings"; app.settingsSection = "devices"; close(); } },
  ];

  function close() {
    app.globalSearchOpen = false;
    query = "";
    selected = 0;
    results = [];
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
      selected = 0;
      return;
    }

    loading = true;
    const items: SearchItem[] = [];

    // Commands (fuzzy match locally)
    for (const cmd of commands) {
      if (fuzzyMatch(cmd.title, q) || fuzzyMatch(cmd.category, q)) {
        items.push(cmd);
      }
    }

    // Settings (local index)
    try {
      const settingsHits = searchSettings(q);
      for (const hit of settingsHits.slice(0, 8)) {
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

    // Memory graph nodes
    try {
      const memoryHits = await searchMemories(q, 12);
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

    // Notes
    try {
      const noteHits = await searchNotes(q, 10);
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

    // Conversations
    try {
      const convs = await searchConversations(q, undefined, 10);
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

    // Chat threads (local filter)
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

    // Workspace files
    try {
      const files = await searchWorkspaceFiles(q, 10);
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
    selected = 0;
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

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      close();
      return;
    }
    if (results.length === 0) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      selected = (selected + 1) % results.length;
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      selected = (selected - 1 + results.length) % results.length;
    } else if (event.key === "Enter") {
      event.preventDefault();
      results[selected]?.action();
    }
  }

  function onInput() {
    if (searchTimer) clearTimeout(searchTimer);
    const q = query;
    if (!q.trim()) {
      results = [];
      selected = 0;
      loading = false;
      return;
    }
    loading = true;
    searchTimer = setTimeout(() => void runSearch(q), 200);
  }

  $effect(() => {
    if (app.globalSearchOpen) {
      const handler = (e: KeyboardEvent) => {
        if (e.key === "Escape") {
          e.preventDefault();
          e.stopPropagation();
          close();
        }
      };
      window.addEventListener("keydown", handler, true);
      return () => window.removeEventListener("keydown", handler, true);
    }
  });

  $effect(() => {
    if (app.globalSearchOpen && inputEl) {
      query = app.globalSearchQuery || query;
      queueMicrotask(() => inputEl?.focus());
      if (query.trim()) void runSearch(query);
    }
  });
</script>

{#if app.globalSearchOpen}
  <div class="search-root">
    <button type="button" class="search-backdrop" aria-label="Close search" onclick={close}></button>
    <div class="search-modal" role="dialog" aria-label="Global search" tabindex="-1">
      <div class="search-header">
        <MaterialIcon name="search" size={18} />
        <input
          bind:this={inputEl}
          bind:value={query}
          oninput={onInput}
          onkeydown={onKeydown}
          placeholder="Search settings, notes, chats, files, memories, conversations…"
          aria-label="Global search query"
        />
        <span class="shortcut">ESC</span>
      </div>
      {#if loading}
        <div class="search-empty">
          <MaterialIcon name="progress_activity" size={16} />
          Searching…
        </div>
      {:else if results.length === 0}
        <div class="search-empty">{query ? "No results found" : "Type to search everything"}</div>
      {:else}
        <ul class="search-results" role="listbox" aria-label="Search results">
          {#each results as item, index (item.id)}
            <li role="option" aria-selected={index === selected}>
              <button
                type="button"
                class="search-result"
                class:selected={index === selected}
                onclick={() => item.action()}
                onmouseenter={() => (selected = index)}
              >
                <MaterialIcon name={item.icon} size={18} />
                <div class="result-text">
                  <div class="result-title">{item.title}</div>
                  {#if item.subtitle}<div class="result-subtitle">{item.subtitle}</div>{/if}
                </div>
                <span class="result-category">{item.category}</span>
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>
  </div>
{/if}

<style>
  .search-root {
    position: fixed;
    inset: 0;
    z-index: 1000;
    display: flex;
    align-items: flex-start;
    justify-content: center;
    padding-top: 12vh;
  }
  .search-backdrop {
    position: absolute;
    inset: 0;
    border: 0;
    padding: 0;
    background: rgba(0, 0, 0, 0.45);
    cursor: default;
  }
  .search-modal {
    position: relative;
    z-index: 1001;
    width: min(640px, 92vw);
    max-height: 70vh;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    border-radius: 14px;
    box-shadow: 0 24px 80px rgba(0, 0, 0, 0.45);
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .search-header {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px 16px;
    border-bottom: 1px solid var(--border-subtle);
    color: var(--text-muted);
  }
  .search-header input {
    flex: 1;
    min-width: 0;
    border: 0;
    background: transparent;
    color: var(--text);
    font-size: 15px;
    outline: none;
  }
  .search-header input::placeholder {
    color: var(--text-muted);
  }
  .shortcut {
    font-size: 11px;
    padding: 3px 7px;
    border-radius: 6px;
    background: var(--bg-active);
    color: var(--text-muted);
    font-family: var(--font-mono, monospace);
  }
  .search-empty {
    padding: 28px 16px;
    text-align: center;
    color: var(--text-muted);
    font-size: 14px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
  }
  .search-results {
    list-style: none;
    margin: 0;
    padding: 8px;
    overflow-y: auto;
    flex: 1;
  }
  .search-result {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 12px;
    border-radius: 8px;
    border: 0;
    background: transparent;
    color: var(--text);
    text-align: left;
    cursor: pointer;
    transition: background 120ms ease;
  }
  .search-result:hover,
  .search-result.selected {
    background: var(--bg-active);
  }
  .result-text {
    flex: 1;
    min-width: 0;
  }
  .result-title {
    font-size: 14px;
    font-weight: 500;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .result-subtitle {
    font-size: 12px;
    color: var(--text-muted);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .result-category {
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-muted);
    padding: 2px 6px;
    border-radius: 4px;
    background: var(--bg-active);
    flex-shrink: 0;
  }
</style>
