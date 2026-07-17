<script lang="ts">
  import { onMount } from "svelte";
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import {
    getChatThreads,
    getMemoryGraph,
    listConversations,
    listNotesTree,
    listProjects,
    listTasks,
    type Conversation,
    type MemoryNode,
    type NoteTreeItem,
    type Project,
    type StoredChatThread,
    type Task,
  } from "$lib/tauri";

  type SearchItem = {
    id: string;
    title: string;
    subtitle?: string;
    icon: string;
    category: string;
    score: number;
    action: () => void;
  };

  let query = $state("");
  let items = $state<SearchItem[]>([]);
  let filtered = $state<SearchItem[]>([]);
  let selected = $state(0);
  let loading = $state(false);
  let inputEl = $state<HTMLInputElement>();

  const commands: SearchItem[] = [
    { id: "cmd-new-chat", title: "New chat", icon: "chat", category: "Command", score: 0, action: () => { app.screen = "dashboard"; close(); } },
    { id: "cmd-new-note", title: "New note", icon: "note_add", category: "Command", score: 0, action: () => { app.screen = "notes"; close(); } },
    { id: "cmd-settings", title: "Settings", icon: "settings", category: "Command", score: 0, action: () => { app.screen = "settings"; close(); } },
    { id: "cmd-tasks", title: "Tasks", icon: "task_alt", category: "Command", score: 0, action: () => { app.screen = "tasks"; close(); } },
    { id: "cmd-memories", title: "Memories", icon: "psychology", category: "Command", score: 0, action: () => { app.screen = "memories"; close(); } },
    { id: "cmd-conversations", title: "Conversations", icon: "forum", category: "Command", score: 0, action: () => { app.screen = "conversations"; close(); } },
    { id: "cmd-devices", title: "Devices", icon: "bluetooth", category: "Command", score: 0, action: () => { app.screen = "devices"; close(); } },
  ];

  function close() {
    app.globalSearchOpen = false;
    query = "";
    selected = 0;
  }

  function fuzzyScore(text: string, query: string): number {
    const t = text.toLowerCase();
    const q = query.toLowerCase().trim();
    if (!q) return 0;
    if (t === q) return 1000;
    if (t.startsWith(q)) return 500 + q.length * 10;
    let score = 0;
    let ti = 0;
    let consecutive = 0;
    for (const ch of q) {
      const idx = t.indexOf(ch, ti);
      if (idx === -1) return 0;
      if (idx === ti) {
        consecutive++;
      } else {
        consecutive = 0;
      }
      score += 10 + consecutive * 5 - (idx - ti) * 2;
      ti = idx + 1;
    }
    return Math.max(1, score);
  }

  function score(text: string | undefined, query: string): number {
    if (!text) return 0;
    return fuzzyScore(text, query);
  }

  async function load() {
    loading = true;
    try {
      const [notes, threads, projects, conversations, tasks, [nodes]] = await Promise.all([
        listNotesTree().catch(() => [] as NoteTreeItem[]),
        getChatThreads().catch(() => [] as StoredChatThread[]),
        listProjects().catch(() => [] as Project[]),
        listConversations(100).catch(() => [] as Conversation[]),
        listTasks().catch(() => [] as Task[]),
        getMemoryGraph(app.settings.authToken).catch(() => [[] as MemoryNode[], []] as [MemoryNode[], unknown[]]),
      ]);

      const next: SearchItem[] = [...commands];

      for (const note of notes) {
        next.push({
          id: `note-${note.path}`,
          title: note.title || note.path,
          subtitle: note.summary || note.path,
          icon: "description",
          category: "Notes",
          score: 0,
          action: () => { app.openNotePath = note.path; app.screen = "notes"; close(); },
        });
      }

      for (const thread of threads) {
        next.push({
          id: `thread-${thread.id}`,
          title: thread.title || "Untitled chat",
          subtitle: thread.messages.at(-1)?.text.slice(0, 80) || "",
          icon: "forum",
          category: "Chats",
          score: 0,
          action: () => { app.activeThreadId = thread.id; app.chatMode = "general"; app.screen = "dashboard"; close(); },
        });
      }

      for (const project of projects) {
        next.push({
          id: `project-${project.id}`,
          title: project.name,
          subtitle: `${project.files.length + project.sources.length} sources`,
          icon: "folder",
          category: "Projects",
          score: 0,
          action: () => { app.activeProjectId = project.id; app.screen = "projects"; close(); },
        });
      }

      for (const conv of conversations) {
        next.push({
          id: `conv-${conv.id}`,
          title: conv.title || "Conversation",
          subtitle: conv.snippet,
          icon: "mic",
          category: "Conversations",
          score: 0,
          action: () => { app.openConversationId = String(conv.id); app.screen = "conversations"; close(); },
        });
      }

      for (const task of tasks) {
        next.push({
          id: `task-${task.id}`,
          title: task.title,
          subtitle: task.description,
          icon: "check_circle",
          category: "Tasks",
          score: 0,
          action: () => { app.screen = "tasks"; close(); },
        });
      }

      for (const node of nodes) {
        next.push({
          id: `node-${node.id}`,
          title: node.label,
          subtitle: node.node_type,
          icon: "psychology",
          category: "Memories",
          score: 0,
          action: () => { app.screen = "memories"; close(); },
        });
      }

      items = next;
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not load search");
    } finally {
      loading = false;
    }
  }

  $effect(() => {
    const q = query.trim().toLowerCase();
    if (!q) {
      filtered = [];
      selected = 0;
      return;
    }
    const scored = items
      .map((item) => {
        const titleScore = score(item.title, q);
        const subtitleScore = score(item.subtitle, q);
        const categoryScore = score(item.category, q);
        return { ...item, score: Math.max(titleScore, subtitleScore, categoryScore) };
      })
      .filter((item) => item.score > 0)
      .sort((a, b) => b.score - a.score || a.title.localeCompare(b.title))
      .slice(0, 50);
    filtered = scored;
    selected = Math.min(selected, Math.max(0, filtered.length - 1));
  });

  function onKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      close();
      return;
    }
    if (filtered.length === 0) return;
    if (event.key === "ArrowDown") {
      event.preventDefault();
      selected = (selected + 1) % filtered.length;
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      selected = (selected - 1 + filtered.length) % filtered.length;
    } else if (event.key === "Enter") {
      event.preventDefault();
      filtered[selected]?.action();
    }
  }

  onMount(() => {
    void load();
  });

  $effect(() => {
    if (app.globalSearchOpen && inputEl) {
      queueMicrotask(() => inputEl?.focus());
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
          onkeydown={onKeydown}
          placeholder="Search notes, chats, projects, tasks, memories…"
          aria-label="Global search query"
        />
        <span class="shortcut">⌘K</span>
      </div>
      {#if loading && !query}
        <div class="search-empty">Loading…</div>
      {:else if filtered.length === 0}
        <div class="search-empty">{query ? "No results" : "Type to search everything"}</div>
      {:else}
        <ul class="search-results" role="listbox" aria-label="Search results">
          {#each filtered as item, index (item.id)}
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
    font-size: 12px;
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
  }
</style>
