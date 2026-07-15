<script lang="ts">
  import { showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { listTasks, createTask, toggleTask, updateTask, deleteTask, getTaskStats } from "$lib/tauri";
  import type { Task } from "$lib/tauri";
  import { Select } from "kumo-svelte";

  let tasks = $state<Task[]>([]);
  let total = $state(0);
  let incomplete = $state(0);
  let loaded = $state(false);
  let filter = $state<"incomplete" | "complete" | undefined>();
  let priorityFilter = $state<"all" | "high" | "medium" | "low">("all");
  let sourceFilter = $state<string>("all");
  let newTitle = $state("");
  let newCategory = $state("no_deadline");
  let newPriority = $state("medium");
  let selectedId = $state<string | null>(null);
  let editingId = $state<string | null>(null);
  let editDraft = $state("");
  let inputEl = $state<HTMLInputElement | null>(null);
  let editEl = $state<HTMLInputElement | null>(null);

  const sources = $derived(
    [...new Set(tasks.map((t) => t.source).filter((s): s is string => !!s && s !== "manual"))],
  );

  const filteredTasks = $derived(
    tasks.filter((t) => {
      if (priorityFilter !== "all" && t.priority !== priorityFilter) return false;
      if (sourceFilter !== "all" && (t.source ?? "manual") !== sourceFilter) return false;
      return true;
    }),
  );

  const selectedIndex = $derived(filteredTasks.findIndex((t) => t.id === selectedId));

  async function load() {
    loaded = false;
    try {
      const nextTasks = await listTasks(filter);
      tasks = nextTasks;
      const stats = await getTaskStats().catch(() => [
        nextTasks.length,
        nextTasks.filter((task) => task.status !== "complete").length,
        0,
      ]);
      total = stats[0];
      incomplete = stats[1];
    } catch {
      tasks = [];
      total = 0;
      incomplete = 0;
    } finally {
      loaded = true;
    }
  }

  async function add() {
    const t = newTitle.trim();
    if (!t) return;
    try {
      await createTask(t, newCategory, newPriority);
      newTitle = "";
      await load();
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Failed to create task");
    }
  }

  async function toggle(id: string) {
    try {
      await toggleTask(id);
      await load();
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Failed");
    }
  }

  async function remove(id: string) {
    try {
      await deleteTask(id);
      if (selectedId === id) selectedId = null;
      await load();
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Failed");
    }
  }

  async function saveRename(id: string) {
    const t = editDraft.trim();
    if (!t) {
      editingId = null;
      return;
    }
    try {
      await updateTask(id, t);
      editingId = null;
      await load();
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Failed to rename");
    }
  }

  function startEdit(task: Task) {
    editingId = task.id;
    editDraft = task.title;
  }

  function moveSelection(delta: number) {
    if (!filteredTasks.length) return;
    let i = selectedIndex;
    if (i === -1) i = delta > 0 ? 0 : filteredTasks.length - 1;
    else i = Math.min(filteredTasks.length - 1, Math.max(0, i + delta));
    selectedId = filteredTasks[i]?.id ?? null;
  }

  function onKey(e: KeyboardEvent) {
    if (editingId) return;
    const target = e.target as HTMLElement | null;
    const typing =
      !!target &&
      (target.tagName === "INPUT" ||
        target.tagName === "TEXTAREA" ||
        target.isContentEditable ||
        !!target.closest('[data-kumo-component="Select"]'));
    if (typing) {
      if (e.key === "Escape") target?.blur();
      return;
    }
    if (e.key === "c" && !e.metaKey && !e.ctrlKey) {
      e.preventDefault();
      inputEl?.focus();
    } else if (e.key === "x" || e.key === " ") {
      if (selectedId) {
        e.preventDefault();
        void toggle(selectedId);
      }
    } else if (e.key === "Delete" || e.key === "Backspace") {
      if (selectedId) {
        e.preventDefault();
        void remove(selectedId);
      }
    } else if (e.key === "ArrowDown") {
      e.preventDefault();
      moveSelection(1);
    } else if (e.key === "ArrowUp") {
      e.preventDefault();
      moveSelection(-1);
    }
  }

  function priorityClasses(p: string): string {
    const base =
      "inline-flex items-center rounded-full border px-1.5 py-0.5 text-[10px] font-medium leading-none capitalize whitespace-nowrap";
    if (p === "high")
      return `${base} bg-[rgba(239,68,68,0.14)] text-[var(--danger)] border-[rgba(239,68,68,0.3)]`;
    if (p === "medium")
      return `${base} bg-[rgba(245,158,11,0.14)] text-[var(--warn)] border-[rgba(245,158,11,0.3)]`;
    return `${base} bg-[var(--bg-element)] text-[var(--text-muted)] border-[var(--border-subtle)]`;
  }

  function dueOf(task: Task): { label: string; cls: string } {
    const base =
      "inline-flex items-center rounded-full border px-1.5 py-0.5 text-[10px] font-medium leading-none whitespace-nowrap";
    const raw =
      task.due_date ||
      (["today", "tomorrow", "later", "no_deadline"].includes(task.category) ? task.category : null);
    if (!raw || raw === "no_deadline")
      return { label: "No due", cls: `${base} bg-transparent text-[var(--text-muted)] border-[var(--border-subtle)]` };
    if (raw === "today")
      return { label: "Today", cls: `${base} bg-[rgba(239,68,68,0.14)] text-[var(--danger)] border-[rgba(239,68,68,0.3)]` };
    if (raw === "tomorrow")
      return { label: "Tomorrow", cls: `${base} bg-[rgba(245,158,11,0.14)] text-[var(--warn)] border-[rgba(245,158,11,0.3)]` };
    if (raw === "later")
      return { label: "Later", cls: `${base} bg-[var(--bg-element)] text-[var(--text-soft)] border-[var(--border-subtle)]` };
    try {
      const d = new Date(raw);
      const today = new Date();
      today.setHours(0, 0, 0, 0);
      const due = new Date(d);
      due.setHours(0, 0, 0, 0);
      const diff = Math.round((due.getTime() - today.getTime()) / 86400000);
      const label = d.toLocaleDateString([], { month: "short", day: "numeric" });
      if (diff < 0)
        return { label, cls: `${base} bg-[rgba(239,68,68,0.14)] text-[var(--danger)] border-[rgba(239,68,68,0.3)]` };
      if (diff === 0)
        return { label: "Today", cls: `${base} bg-[rgba(239,68,68,0.14)] text-[var(--danger)] border-[rgba(239,68,68,0.3)]` };
      if (diff === 1)
        return { label: "Tomorrow", cls: `${base} bg-[rgba(245,158,11,0.14)] text-[var(--warn)] border-[rgba(245,158,11,0.3)]` };
      if (diff <= 7)
        return { label, cls: `${base} bg-[var(--bg-element)] text-[var(--text-soft)] border-[var(--border-subtle)]` };
      return { label, cls: `${base} bg-transparent text-[var(--text-muted)] border-[var(--border-subtle)]` };
    } catch {
      return { label: raw, cls: `${base} bg-transparent text-[var(--text-muted)] border-[var(--border-subtle)]` };
    }
  }

  function sourceClasses(): string {
    return "inline-flex items-center gap-1 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-1.5 py-0.5 text-[10px] font-medium leading-none text-[var(--text-soft)] capitalize whitespace-nowrap";
  }

  $effect(() => {
    void load();
  });

  $effect(() => {
    if (editingId && editEl) editEl.focus();
  });
</script>

<svelte:window onkeydown={onKey} />

<div class="flex h-full min-h-0 flex-col gap-2">
  <div class="flex flex-wrap items-center justify-between gap-2 text-[12px] text-[var(--text-muted)]">
    <span>{incomplete} open / {total} total</span>
    <div class="flex flex-wrap items-center gap-1.5">
      <div class="flex items-center gap-0.5">
        <button type="button" class="ghost xs" class:on={!filter} onclick={() => { filter = undefined; }}>All</button>
        <button type="button" class="ghost xs" class:on={filter === "incomplete"} onclick={() => { filter = "incomplete"; }}>Open</button>
        <button type="button" class="ghost xs" class:on={filter === "complete"} onclick={() => { filter = "complete"; }}>Done</button>
      </div>
      <div class="flex items-center gap-0.5">
        <button type="button" class="ghost xs" class:on={priorityFilter === "all"} onclick={() => { priorityFilter = "all"; }}>All P</button>
        <button type="button" class="ghost xs" class:on={priorityFilter === "high"} onclick={() => { priorityFilter = "high"; }}>High</button>
        <button type="button" class="ghost xs" class:on={priorityFilter === "medium"} onclick={() => { priorityFilter = "medium"; }}>Med</button>
        <button type="button" class="ghost xs" class:on={priorityFilter === "low"} onclick={() => { priorityFilter = "low"; }}>Low</button>
      </div>
      <Select
        size="sm"
        bind:value={sourceFilter}
        options={[{ value: "all", label: "All sources" }, ...sources.map((s) => ({ value: s, label: s[0].toUpperCase() + s.slice(1) }))]}
        aria-label="Filter by source"
      />
    </div>
  </div>

  <form
    class="flex items-center gap-1.5"
    onsubmit={(e) => {
      e.preventDefault();
      void add();
    }}
  >
    <input
      type="text"
      bind:this={inputEl}
      bind:value={newTitle}
      placeholder="New task…"
      aria-label="New task"
      class="min-w-0 flex-1 rounded-[8px] border border-[var(--border-subtle)] bg-[var(--bg-element)] px-2.5 py-1.5 text-[13px] text-[var(--text)] outline-none placeholder:text-[var(--text-muted)] focus:border-[var(--border-focus)]"
    />
    <Select
      size="sm"
      bind:value={newPriority}
      options={[{ value: "low", label: "Low" }, { value: "medium", label: "Medium" }, { value: "high", label: "High" }]}
      aria-label="Task priority"
    />
    <Select
      size="sm"
      bind:value={newCategory}
      options={[{ value: "no_deadline", label: "No deadline" }, { value: "today", label: "Today" }, { value: "tomorrow", label: "Tomorrow" }, { value: "later", label: "Later" }]}
      aria-label="Task due date"
    />
    <button type="submit" class="ghost sm" aria-label="Add task">
      <MaterialIcon name="add" size={16} />
    </button>
  </form>

  {#if !loaded}
    <div class="flex flex-col gap-1" aria-label="Loading tasks" aria-busy="true">
      <div class="h-9 animate-pulse rounded-[8px] bg-[var(--bg-element)]"></div>
      <div class="h-9 animate-pulse rounded-[8px] bg-[var(--bg-element)]"></div>
      <div class="h-9 animate-pulse rounded-[8px] bg-[var(--bg-element)]"></div>
    </div>
  {:else if filteredTasks.length === 0}
    <div class="flex min-h-[220px] flex-1 flex-col items-center justify-center gap-1.5 text-center text-[12px] text-[var(--text-muted)]">
      <MaterialIcon name="task_alt" size={20} />
      <strong class="text-[14px] text-[var(--text-soft)]">No tasks yet</strong>
      <span>Add one above to keep it in Omi's local task list.</span>
    </div>
  {:else}
    <div class="flex min-h-0 flex-1 flex-col gap-0.5 overflow-auto">
      {#each filteredTasks as task (task.id)}
        <div
          class="group flex items-center gap-2 rounded-[8px] border border-transparent px-2 py-1.5 {task.status === "complete" ? "opacity-50" : ""} {selectedId === task.id ? "border-[var(--border-subtle)] bg-[var(--bg-element)]" : "hover:bg-[var(--bg-elevated)]"}"
          role="button"
          tabindex="0"
          aria-label={`Task: ${task.title}`}
          onclick={() => { selectedId = task.id; }}
          onkeydown={(e) => {
            if (e.key === "Enter" || e.key === " ") { e.preventDefault(); selectedId = task.id; }
          }}
        >
          <button
            type="button"
            class="flex shrink-0 cursor-pointer items-center border-0 bg-transparent text-[var(--accent)]"
            onclick={(e) => { e.stopPropagation(); void toggle(task.id); }}
            aria-label={task.status === "complete" ? "Mark incomplete" : "Mark complete"}
          >
            <MaterialIcon name={task.status === "complete" ? "check_circle" : "radio_button_unchecked"} size={18} />
          </button>

          {#if editingId === task.id}
            <input
              type="text"
              bind:this={editEl}
              bind:value={editDraft}
              class="min-w-0 flex-1 rounded-[6px] border border-[var(--border-focus)] bg-[var(--bg)] px-1.5 py-0.5 text-[13px] text-[var(--text)] outline-none"
              onkeydown={(e) => {
                e.stopPropagation();
                if (e.key === "Enter") { e.preventDefault(); void saveRename(task.id); }
                else if (e.key === "Escape") { e.preventDefault(); editingId = null; }
              }}
              onblur={() => { if (editingId === task.id) void saveRename(task.id); }}
              aria-label="Edit task title"
            />
          {:else}
            <button
              type="button"
              class="min-w-0 flex-1 truncate border-0 bg-transparent text-left text-[13px] text-[var(--text)] cursor-text"
              ondblclick={(e) => { e.stopPropagation(); startEdit(task); }}
              aria-label="Task title"
            >
              {task.title}
            </button>
          {/if}

          <span class={priorityClasses(task.priority)}>{task.priority}</span>

          <span class={dueOf(task).cls}>{dueOf(task).label}</span>

          {#if task.source && task.source !== "manual"}
            <span class={sourceClasses()}>
              <MaterialIcon name="bolt" size={10} />
              {task.source}
            </span>
          {/if}

          <button
            type="button"
            class="ghost xs shrink-0 opacity-0 transition-opacity group-hover:opacity-100"
            onclick={(e) => { e.stopPropagation(); void remove(task.id); }}
            aria-label="Delete task"
          >
            <MaterialIcon name="close" size={14} />
          </button>
        </div>
      {/each}
    </div>
  {/if}

  <div class="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 border-t border-[var(--border-subtle)] pt-1.5 text-[10px] text-[var(--text-muted)]">
    <span class="inline-flex items-center gap-1"><kbd class="rounded border border-[var(--border-subtle)] bg-[var(--bg-element)] px-1 font-sans">c</kbd> new</span>
    <span class="inline-flex items-center gap-1"><kbd class="rounded border border-[var(--border-subtle)] bg-[var(--bg-element)] px-1 font-sans">x</kbd> / <kbd class="rounded border border-[var(--border-subtle)] bg-[var(--bg-element)] px-1 font-sans">space</kbd> toggle</span>
    <span class="inline-flex items-center gap-1"><kbd class="rounded border border-[var(--border-subtle)] bg-[var(--bg-element)] px-1 font-sans">⌫</kbd> delete</span>
    <span class="inline-flex items-center gap-1"><kbd class="rounded border border-[var(--border-subtle)] bg-[var(--bg-element)] px-1 font-sans">↑↓</kbd> select</span>
    <span class="inline-flex items-center gap-1">double-click title to rename</span>
  </div>
</div>
