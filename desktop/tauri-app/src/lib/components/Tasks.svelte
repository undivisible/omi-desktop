<script lang="ts">
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { listTasks, createTask, toggleTask, updateTask, deleteTask, getTaskStats } from "$lib/tauri";
  import type { Task } from "$lib/tauri";
  import { Select } from "kumo-svelte";

  let tasks = $state<Task[]>([]);
  let total = $state(0);
  let incomplete = $state(0);
  let loaded = $state(false);
  let filter = $state<"incomplete" | "complete" | undefined>();
  let newTitle = $state("");
  let newCategory = $state("no_deadline");
  let newPriority = $state("medium");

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
      await load();
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Failed");
    }
  }

  $effect(() => { void load(); });
</script>

<div class="tasks-page">
  <div class="tasks-stats">
    <span>{incomplete} open / {total} total</span>
    <div class="tasks-filters">
      <button type="button" class="ghost xs" class:on={!filter} onclick={() => { filter = undefined; load(); }}>All</button>
      <button type="button" class="ghost xs" class:on={filter === "incomplete"} onclick={() => { filter = "incomplete"; load(); }}>Open</button>
      <button type="button" class="ghost xs" class:on={filter === "complete"} onclick={() => { filter = "complete"; load(); }}>Done</button>
    </div>
  </div>

  <form class="tasks-add" onsubmit={(e) => { e.preventDefault(); add(); }}>
    <input type="text" bind:value={newTitle} placeholder="New task…" aria-label="New task" />
    <Select size="sm" bind:value={newCategory} options={[{ value: "no_deadline", label: "No deadline" }, { value: "today", label: "Today" }, { value: "tomorrow", label: "Tomorrow" }, { value: "later", label: "Later" }]} aria-label="Task due date" />
    <Select size="sm" bind:value={newPriority} options={[{ value: "low", label: "Low" }, { value: "medium", label: "Medium" }, { value: "high", label: "High" }]} aria-label="Task priority" />
    <button type="submit" class="ghost sm"><MaterialIcon name="add" size={16} /></button>
  </form>

  {#if !loaded}
    <div class="tasks-skeleton" aria-label="Loading tasks" aria-busy="true"><span></span><span></span><span></span></div>
  {:else if tasks.length === 0}
    <div class="tasks-empty"><MaterialIcon name="task_alt" size={20} /><strong>No tasks yet</strong><span>Add one above to keep it in Omi's local task list.</span></div>
  {:else}
    <div class="tasks-list">
      {#each tasks as task (task.id)}
        <div class="task-row" class:done={task.status === "complete"}>
          <button type="button" class="task-check" onclick={() => toggle(task.id)}>
            <MaterialIcon name={task.status === "complete" ? "check_circle" : "radio_button_unchecked"} size={18} />
          </button>
          <div class="task-body">
            <div class="task-title">{task.title}</div>
            <div class="task-meta">
              <span class="task-category">{task.category}</span>
              <span class="task-priority" class:high={task.priority === "high"}>{task.priority}</span>
              {#if task.due_date}<span>{task.due_date}</span>{/if}
            </div>
          </div>
          <button type="button" class="ghost xs" onclick={() => remove(task.id)}>
            <MaterialIcon name="close" size={14} />
          </button>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .tasks-page { display:flex; flex-direction:column; min-height:100%; gap:12px; }
  .tasks-stats { display:flex; align-items:center; justify-content:space-between; font-size:12px; color:var(--text-muted); }
  .tasks-filters { display:flex; gap:4px; }
  .tasks-add { display:grid; grid-template-columns:minmax(12rem, 1fr) minmax(8rem, 11rem) minmax(7rem, 9rem) auto; gap:6px; align-items:center; }
  .tasks-add input { flex:1; background:var(--surface); border:1px solid var(--border); border-radius:6px; padding:6px 10px; color:var(--text); }
  .tasks-list { display:flex; flex-direction:column; gap:4px; }
  .tasks-empty { flex:1; display:flex; flex-direction:column; align-items:center; justify-content:center; gap:6px; min-height:220px; color:var(--text-muted); text-align:center; font-size:12px; }
  .tasks-empty strong { color:var(--text-soft); font-size:14px; }
  .tasks-skeleton { display:grid; gap:4px; }
  .tasks-skeleton span { height:42px; border-radius:6px; background:var(--surface); animation:pulse 1.2s ease-in-out infinite alternate; }
  .task-row { display:flex; align-items:center; gap:8px; padding:8px 10px; border-radius:6px; background:var(--surface); }
  .task-row.done { opacity:0.5; }
  .task-check { background:none; border:none; color:var(--accent); cursor:pointer; display:flex; }
  .task-body { flex:1; min-width:0; }
  .task-title { font-size:13px; }
  .task-meta { display:flex; gap:8px; font-size:11px; color:var(--text-muted); }
  .task-category { text-transform:capitalize; }
  .task-priority { text-transform:capitalize; }
  .task-priority.high { color:var(--warn); }
  @media (max-width: 720px) { .tasks-add { grid-template-columns:minmax(0, 1fr) auto; } .tasks-add input { grid-column:1 / -1; min-width:0; } .tasks-add :global([data-kumo-component="select"]) { min-width:0; } }
  @keyframes pulse { from { opacity:.55; } to { opacity:1; } }
</style>
