<script lang="ts">
  import { showToast } from "$lib/app.svelte";
  import { app } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { listTasks, toggleTask, updateTask, deleteTask, getTaskStats } from "$lib/tauri";
  import type { Task } from "$lib/tauri";
  import { Select } from "kumo-svelte";

  let { view = "list" }: { view?: "list" | "calendar" } = $props();

  let tasks = $state<Task[]>([]);
  let total = $state(0);
  let incomplete = $state(0);
  let loaded = $state(false);
  let filter = $state<"incomplete" | "complete" | undefined>();
  let priorityFilter = $state<"all" | "high" | "medium" | "low">("all");
  let sourceFilter = $state<string>("all");
  let selectedId = $state<string | null>(null);
  let editingId = $state<string | null>(null);
  let editDraft = $state("");
  let editEl = $state<HTMLInputElement | null>(null);

  const sources = $derived(
    [...new Set(tasks.map((t) => t.source).filter((s): s is string => !!s && s !== "manual"))],
  );

  const filteredTasks = $derived(
    tasks.filter((t) => {
      if (priorityFilter !== "all" && t.priority !== priorityFilter) return false;
      if (sourceFilter !== "all" && (t.source ?? "manual") !== sourceFilter) return false;
      const q = app.globalSearchQuery.trim().toLowerCase();
      if (q) {
        const hay = `${t.title} ${t.description ?? ""} ${t.source ?? ""} ${t.priority}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      return true;
    }),
  );

  const selectedIndex = $derived(filteredTasks.findIndex((t) => t.id === selectedId));

  const highCount = $derived(tasks.filter((t) => t.priority === "high" && t.status !== "complete").length);
  const todayCount = $derived(tasks.filter((t) => {
    const raw = t.due_date || t.category;
    return raw === "today" && t.status !== "complete";
  }).length);

  type TaskGroup = { label: string; tasks: Task[] };

  const taskGroups = $derived.by((): TaskGroup[] => {
    const groups = new Map<string, Task[]>();
    for (const task of filteredTasks) {
      const group = task.status === "complete" ? "Completed" : taskGroup(task);
      groups.set(group, [...(groups.get(group) ?? []), task]);
    }
    return ["Overdue", "Today", "Upcoming", "No date", "Completed"]
      .flatMap((label) => {
        const grouped = groups.get(label);
        return grouped?.length ? [{ label, tasks: grouped }] : [];
      });
  });

  const taskCalendarDays = $derived.by(() => {
    const today = new Date();
    today.setHours(0, 0, 0, 0);
    return Array.from({ length: 14 }, (_, index) => {
      const date = new Date(today);
      date.setDate(date.getDate() + index);
      return { date, tasks: filteredTasks.filter((task) => taskCalendarDate(task)?.toDateString() === date.toDateString()) };
    });
  });

  const unscheduledTasks = $derived(filteredTasks.filter((task) => {
    const date = taskCalendarDate(task);
    return !date || date < new Date(new Date().setHours(0, 0, 0, 0)) || date >= new Date(new Date().setHours(0, 0, 0, 0) + 14 * 86400000);
  }));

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
    if (e.key === "x" || e.key === " ") {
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
    const base = "inline-flex items-center rounded-full px-2 py-0.5 text-[10px] font-semibold leading-none capitalize whitespace-nowrap";
    if (p === "high") return `${base} bg-[rgba(239,68,68,0.16)] text-[#ff8585]`;
    if (p === "medium") return `${base} bg-[rgba(245,158,11,0.16)] text-[#fbbf24]`;
    return `${base} bg-[var(--bg-element)] text-[var(--text-muted)]`;
  }

  function taskGroup(task: Task): string {
    const raw = task.due_date || task.category;
    if (raw === "today") return "Today";
    if (raw === "tomorrow" || raw === "later") return "Upcoming";
    if (!task.due_date) return "No date";
    const due = new Date(task.due_date);
    const today = new Date();
    today.setHours(0, 0, 0, 0);
    due.setHours(0, 0, 0, 0);
    if (due < today) return "Overdue";
    if (due.getTime() === today.getTime()) return "Today";
    return "Upcoming";
  }

  function taskCalendarDate(task: Task): Date | null {
    const today = new Date();
    today.setHours(0, 0, 0, 0);
    const raw = task.due_date || task.category;
    if (raw === "today") return today;
    if (raw === "tomorrow") { const date = new Date(today); date.setDate(date.getDate() + 1); return date; }
    const date = raw ? new Date(raw) : null;
    return date && !Number.isNaN(date.getTime()) ? date : null;
  }

  function dueOf(task: Task): { label: string; cls: string } | null {
    const base = "inline-flex items-center rounded-full px-2 py-0.5 text-[10px] font-semibold leading-none whitespace-nowrap";
    const raw =
      task.due_date ||
      (["today", "tomorrow", "later", "no_deadline"].includes(task.category) ? task.category : null);
    if (!raw || raw === "no_deadline") return null;
    if (raw === "today") return { label: "Today", cls: `${base} bg-[rgba(239,68,68,0.16)] text-[#ff8585]` };
    if (raw === "tomorrow") return { label: "Tomorrow", cls: `${base} bg-[rgba(245,158,11,0.16)] text-[#fbbf24]` };
    if (raw === "later") return { label: "Later", cls: `${base} bg-[var(--bg-element)] text-[var(--text-soft)]` };
    try {
      const d = new Date(raw);
      const today = new Date();
      today.setHours(0, 0, 0, 0);
      const due = new Date(d);
      due.setHours(0, 0, 0, 0);
      const diff = Math.round((due.getTime() - today.getTime()) / 86400000);
      const label = d.toLocaleDateString([], { month: "short", day: "numeric" });
      if (diff < 0) return { label, cls: `${base} bg-[rgba(239,68,68,0.16)] text-[#ff8585]` };
      if (diff === 0) return { label: "Today", cls: `${base} bg-[rgba(239,68,68,0.16)] text-[#ff8585]` };
      if (diff === 1) return { label: "Tomorrow", cls: `${base} bg-[rgba(245,158,11,0.16)] text-[#fbbf24]` };
      if (diff <= 7) return { label, cls: `${base} bg-[var(--bg-element)] text-[var(--text-soft)]` };
      return { label, cls: `${base} bg-transparent text-[var(--text-muted)]` };
    } catch {
      return { label: raw, cls: `${base} bg-transparent text-[var(--text-muted)]` };
    }
  }

  $effect(() => {
    void load();
  });

  $effect(() => {
    if (editingId && editEl) editEl.focus();
  });
</script>

<svelte:window onkeydown={onKey} />

<div class="mx-auto flex h-full min-h-0 w-full max-w-[760px] flex-col px-1" class:mobile={app.mobile}>
  <div class="flex shrink-0 items-center gap-2 pb-2 pt-1">
    {#if highCount > 0}
      <div class="inline-flex items-center gap-1.5 rounded-full bg-[rgba(239,68,68,0.12)] px-2.5 py-1 text-[11px] font-medium text-[#ff8585]">
        <span class="h-1.5 w-1.5 rounded-full bg-[#ff5555]"></span>
        {highCount} high
      </div>
    {/if}
    {#if todayCount > 0}
      <div class="inline-flex items-center gap-1.5 rounded-full bg-[rgba(245,158,11,0.12)] px-2.5 py-1 text-[11px] font-medium text-[#fbbf24]">
        <MaterialIcon name="schedule" size={12} />
        {todayCount} today
      </div>
    {/if}
    <div class="ml-auto text-[11px] text-[var(--text-muted)]">
      {incomplete} open / {total} total
    </div>
  </div>

  <div class="flex shrink-0 flex-wrap items-center gap-1.5 pb-2">
    <div class="flex items-center gap-0.5 rounded-[8px] bg-[var(--bg-element)] p-0.5">
      <button type="button" class="rounded-[6px] px-2 py-1 text-[11px] font-medium transition-colors {!filter ? 'bg-[var(--bg-elevated)] text-[var(--text)]' : 'text-[var(--text-muted)] hover:text-[var(--text)]'}" onclick={() => { filter = undefined; }}>All</button>
      <button type="button" class="rounded-[6px] px-2 py-1 text-[11px] font-medium transition-colors {filter === "incomplete" ? 'bg-[var(--bg-elevated)] text-[var(--text)]' : 'text-[var(--text-muted)] hover:text-[var(--text)]'}" onclick={() => { filter = "incomplete"; }}>Open</button>
      <button type="button" class="rounded-[6px] px-2 py-1 text-[11px] font-medium transition-colors {filter === "complete" ? 'bg-[var(--bg-elevated)] text-[var(--text)]' : 'text-[var(--text-muted)] hover:text-[var(--text)]'}" onclick={() => { filter = "complete"; }}>Done</button>
    </div>
    <div class="flex items-center gap-0.5 rounded-[8px] bg-[var(--bg-element)] p-0.5">
      <button type="button" class="rounded-[6px] px-2 py-1 text-[11px] font-medium transition-colors {priorityFilter === "all" ? 'bg-[var(--bg-elevated)] text-[var(--text)]' : 'text-[var(--text-muted)] hover:text-[var(--text)]'}" onclick={() => { priorityFilter = "all"; }}>All P</button>
      <button type="button" class="rounded-[6px] px-2 py-1 text-[11px] font-medium transition-colors {priorityFilter === "high" ? 'bg-[var(--bg-elevated)] text-[#ff8585]' : 'text-[var(--text-muted)] hover:text-[var(--text)]'}" onclick={() => { priorityFilter = "high"; }}>High</button>
      <button type="button" class="rounded-[6px] px-2 py-1 text-[11px] font-medium transition-colors {priorityFilter === "medium" ? 'bg-[var(--bg-elevated)] text-[#fbbf24]' : 'text-[var(--text-muted)] hover:text-[var(--text)]'}" onclick={() => { priorityFilter = "medium"; }}>Med</button>
      <button type="button" class="rounded-[6px] px-2 py-1 text-[11px] font-medium transition-colors {priorityFilter === "low" ? 'bg-[var(--bg-elevated)] text-[var(--text)]' : 'text-[var(--text-muted)] hover:text-[var(--text)]'}" onclick={() => { priorityFilter = "low"; }}>Low</button>
    </div>
    {#if sources.length > 0}
      <Select
        size="sm"
        bind:value={sourceFilter}
        options={[{ value: "all", label: "All sources" }, ...sources.map((s) => ({ value: s, label: s[0].toUpperCase() + s.slice(1) }))]}
        aria-label="Filter by source"
      />
    {/if}
  </div>

  <div class="min-h-0 flex-1 overflow-auto">
    {#if !loaded}
      <div class="flex flex-col gap-1.5" aria-label="Loading tasks" aria-busy="true">
        <div class="h-11 animate-pulse rounded-[10px] bg-[var(--bg-element)]"></div>
        <div class="h-11 animate-pulse rounded-[10px] bg-[var(--bg-element)]"></div>
        <div class="h-11 animate-pulse rounded-[10px] bg-[var(--bg-element)]"></div>
      </div>
    {:else if filteredTasks.length === 0}
      <div class="flex min-h-[200px] flex-col items-center justify-center gap-2 text-center">
        <div class="grid h-10 w-10 place-items-center rounded-[12px] bg-[var(--bg-element)] text-[var(--text-muted)]">
          <MaterialIcon name="checklist" size={20} />
        </div>
        <div class="text-[14px] font-medium text-[var(--text-soft)]">No tasks</div>
        <div class="text-[12px] text-[var(--text-muted)]">Create one from the omnibar or add it in chat.</div>
      </div>
    {:else if view === "calendar"}
      <div class="grid grid-cols-7 gap-2 max-[720px]:grid-cols-2">
        {#each taskCalendarDays as day (day.date.toISOString())}
          <section class="min-h-32 rounded-[10px] border border-[var(--border-subtle)] bg-[var(--bg-elevated)] p-2">
            <div class="mb-2 text-[11px] font-semibold text-[var(--text-muted)]">{day.date.toLocaleDateString(undefined, { weekday: "short", month: "short", day: "numeric" })}</div>
            <div class="flex flex-col gap-1">
              {#each day.tasks as task (task.id)}
                <div class="group flex items-start gap-1.5 rounded-[7px] bg-[var(--bg-element)] p-1.5 {task.status === "complete" ? "opacity-45" : ""} {selectedId === task.id ? "ring-1 ring-[var(--border-focus)]" : ""}" role="button" tabindex="0" aria-label={`Task: ${task.title}`} onclick={() => { selectedId = task.id; }} onkeydown={(event) => { if (event.key === "Enter" || event.key === " ") { event.preventDefault(); selectedId = task.id; } }}>
                  <button type="button" class="mt-px flex shrink-0 border-0 bg-transparent p-0 {task.status === "complete" ? "text-[var(--accent)]" : "text-[var(--text-muted)] hover:text-[var(--accent)]"}" onclick={(event) => { event.stopPropagation(); void toggle(task.id); }} aria-label={task.status === "complete" ? "Mark incomplete" : "Mark complete"}><MaterialIcon name={task.status === "complete" ? "check_circle" : "radio_button_unchecked"} size={15} /></button>
                  {#if editingId === task.id}
                    <input type="text" bind:this={editEl} bind:value={editDraft} class="min-w-0 flex-1 rounded border border-[var(--border-focus)] bg-[var(--bg)] px-1 text-[11px] text-[var(--text)] outline-none" onkeydown={(event) => { event.stopPropagation(); if (event.key === "Enter") { event.preventDefault(); void saveRename(task.id); } else if (event.key === "Escape") editingId = null; }} onblur={() => { if (editingId === task.id) void saveRename(task.id); }} aria-label="Edit task title" />
                  {:else}
                    <button type="button" class="min-w-0 flex-1 truncate border-0 bg-transparent p-0 text-left text-[11px] leading-snug text-[var(--text)] {task.status === "complete" ? "line-through" : ""}" ondblclick={(event) => { event.stopPropagation(); startEdit(task); }} aria-label="Task title">{task.title}</button>
                  {/if}
                  <button type="button" class="flex shrink-0 border-0 bg-transparent p-0 text-[var(--text-muted)] hover:text-[var(--danger)]" onclick={(event) => { event.stopPropagation(); void remove(task.id); }} aria-label="Delete task"><MaterialIcon name="close" size={12} /></button>
                </div>
              {/each}
            </div>
          </section>
        {/each}
      </div>
      {#if unscheduledTasks.length}
        <section class="mt-3">
          <div class="mb-1.5 flex items-center gap-2 px-1 text-[10px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]"><span>Unscheduled</span><span class="text-[var(--text-muted)]/60">{unscheduledTasks.length}</span></div>
          <div class="flex flex-wrap gap-1.5">
            {#each unscheduledTasks as task (task.id)}
              <button type="button" class="rounded-[7px] border border-[var(--border-subtle)] bg-[var(--bg-elevated)] px-2 py-1 text-[11px] text-[var(--text)] {task.status === "complete" ? "line-through opacity-45" : ""}" onclick={() => { selectedId = task.id; }} ondblclick={() => startEdit(task)}>{task.title}</button>
            {/each}
          </div>
        </section>
      {/if}
    {:else}
      <div class="flex flex-col gap-4">
        {#each taskGroups as group (group.label)}
          <section>
            <div class="mb-1.5 flex items-center gap-2 px-1 text-[10px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">
              <span>{group.label}</span>
              <span class="text-[var(--text-muted)]/60">{group.tasks.length}</span>
            </div>
            <div class="flex flex-col gap-1">
              {#each group.tasks as task (task.id)}
                {@const due = dueOf(task)}
                <div
            class="group flex items-center gap-2.5 rounded-[10px] border border-transparent px-2.5 py-2 transition-colors {task.status === "complete" ? "opacity-40" : ""} {selectedId === task.id ? "border-[var(--border-subtle)] bg-[var(--bg-element)]" : "hover:bg-[var(--bg-elevated)]"} {app.mobile ? 'min-h-[44px]' : ''}"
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
              class="flex shrink-0 cursor-pointer items-center border-0 bg-transparent p-0 {task.status === "complete" ? "text-[var(--accent)]" : "text-[var(--text-muted)] hover:text-[var(--accent)]"}"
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
                class="min-w-0 flex-1 truncate border-0 bg-transparent p-0 text-left text-[13px] leading-snug text-[var(--text)] {task.status === "complete" ? "line-through" : ""} cursor-text"
                ondblclick={(e) => { e.stopPropagation(); startEdit(task); }}
                aria-label="Task title"
              >
                {task.title}
              </button>
            {/if}

            <div class="flex shrink-0 items-center gap-1.5">
              <span class={priorityClasses(task.priority)}>{task.priority}</span>
              {#if due}
                <span class={due.cls}>{due.label}</span>
              {/if}
              {#if task.source && task.source !== "manual"}
                <span class="inline-flex items-center gap-0.5 rounded-full bg-[var(--bg-element)] px-2 py-0.5 text-[10px] font-medium leading-none text-[var(--text-soft)] capitalize whitespace-nowrap">
                  <MaterialIcon name="bolt" size={9} />
                  {task.source}
                </span>
              {/if}
              <button
                type="button"
                class="flex shrink-0 cursor-pointer items-center border-0 bg-transparent p-0 text-[var(--text-muted)] opacity-0 transition-opacity hover:text-[var(--danger)] group-hover:opacity-100"
                onclick={(e) => { e.stopPropagation(); void remove(task.id); }}
                aria-label="Delete task"
              >
                <MaterialIcon name="close" size={14} />
              </button>
            </div>
                </div>
              {/each}
            </div>
          </section>
        {/each}
      </div>
    {/if}
  </div>

  <div class="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-1 pt-1.5 text-[10px] text-[var(--text-muted)]">
    <span class="inline-flex items-center gap-1"><kbd class="rounded border border-[var(--border-subtle)] bg-[var(--bg-element)] px-1 font-sans">x</kbd> toggle</span>
    <span class="inline-flex items-center gap-1"><kbd class="rounded border border-[var(--border-subtle)] bg-[var(--bg-element)] px-1 font-sans">⌫</kbd> delete</span>
    <span class="inline-flex items-center gap-1"><kbd class="rounded border border-[var(--border-subtle)] bg-[var(--bg-element)] px-1 font-sans">↑↓</kbd> select</span>
    <span class="opacity-60">double-click to rename</span>
  </div>
</div>

<style>
  .mobile {
    max-width: 100%;
  }
</style>
