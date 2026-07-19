<script lang="ts">
  import { onMount } from "svelte";
  import { app, showToast } from "$lib/app.svelte";
  import { createNoteFromCalendarEvent, listCalendarEvents, type CalendarEvent } from "$lib/tauri";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import Tasks from "$lib/components/Tasks.svelte";

  let events = $state<CalendarEvent[]>([]);
  let loading = $state(false);

  const visibleEvents = $derived(
    events.filter((event) => {
      const q = app.globalSearchQuery.trim().toLowerCase();
      if (!q) return true;
      return event.title.toLowerCase().includes(q) || formatTime(event.start).toLowerCase().includes(q);
    }),
  );

  const eventDays = $derived.by(() => {
    const today = new Date();
    today.setHours(0, 0, 0, 0);
    return Array.from({ length: 14 }, (_, index) => {
      const date = new Date(today);
      date.setDate(date.getDate() + index);
      const key = date.toDateString();
      return { date, events: visibleEvents.filter((event) => new Date(event.start).toDateString() === key) };
    });
  });

  async function load() {
    if (loading) return;
    loading = true;
    try {
      events = await listCalendarEvents(0, 14);
    } catch (cause) {
      showToast(cause instanceof Error ? cause.message : "Could not load calendar");
    } finally {
      loading = false;
    }
  }

  async function noteFromEvent(slug: string) {
    try {
      const note = await createNoteFromCalendarEvent(slug);
      app.openNotePath = note.path;
      app.screen = "workspace"; app.workspaceView = "notes";
      showToast("Note created from event");
    } catch (cause) {
      showToast(cause instanceof Error ? cause.message : "Could not create note from event");
    }
  }

  function formatTime(iso: string) {
    return new Date(iso).toLocaleString(undefined, { month: "short", day: "numeric", hour: "numeric", minute: "2-digit" });
  }

  function formatDay(date: Date) {
    return date.toLocaleDateString(undefined, { weekday: "short", month: "short", day: "numeric" });
  }

  $effect(() => {
    if (app.calendarRefreshRequested) void load();
  });

  onMount(() => { void load(); });
</script>

<div class="calendar-page">
  {#if app.calendarMode === "tasks"}
    <Tasks view={app.calendarView} />
  {:else}
    {#if loading && !events.length}
      <div class="calendar-empty">Loading calendar…</div>
    {:else if !visibleEvents.length}
      <div class="calendar-empty">{app.globalSearchQuery ? "No matching events." : "No upcoming events."}</div>
    {:else if app.calendarView === "calendar"}
      <div class="calendar-grid" aria-label="Calendar events">
        {#each eventDays as day (day.date.toISOString())}
          <section class="calendar-day">
            <div class="calendar-day-label">{formatDay(day.date)}</div>
            {#each day.events as event (event.slug)}
              <button type="button" class="calendar-chip" onclick={() => void noteFromEvent(event.slug)} title={`Create note from ${event.title}`}>
                <span>{event.title}</span>
                <small>{new Date(event.start).toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" })}</small>
              </button>
            {/each}
          </section>
        {/each}
      </div>
    {:else}
      <ul class="calendar-list" aria-label="Upcoming calendar events">
        {#each visibleEvents as event (event.slug)}
          <li class="calendar-event">
            <div class="calendar-meta">
              <span class="calendar-title">{event.title}</span>
              <span class="calendar-time">{formatTime(event.start)}</span>
            </div>
            <button type="button" onclick={() => void noteFromEvent(event.slug)} aria-label="Create note from event">
              <MaterialIcon name="note_add" size={16} />
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>

<style>
  .calendar-page { height: 100%; overflow: auto; padding: 18px clamp(24px, 5vw, 72px) 36px; }
  .calendar-list { list-style: none; margin: 0 auto; padding: 0; max-width: 1120px; display: flex; flex-direction: column; gap: 8px; }
  .calendar-event { display: flex; align-items: center; justify-content: space-between; gap: 12px; padding: 14px 16px; border-radius: 10px; background: var(--bg-elevated); border: 1px solid var(--border-subtle); }
  .calendar-meta { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .calendar-title { font-weight: 500; font-size: 14px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .calendar-time { font-size: 12px; color: var(--text-muted); }
  .calendar-event button { border: 0; background: transparent; color: var(--text-muted); cursor: pointer; padding: 4px; border-radius: 6px; }
  .calendar-event button:hover { background: var(--bg-active); color: var(--text); }
  .calendar-grid { max-width: 1120px; margin: 0 auto; display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); gap: 8px; }
  .calendar-day { min-height: 126px; padding: 10px; border: 1px solid var(--border-subtle); border-radius: 10px; background: var(--bg-elevated); }
  .calendar-day-label { margin-bottom: 8px; color: var(--text-muted); font-size: 11px; font-weight: 600; }
  .calendar-chip { display: flex; width: 100%; flex-direction: column; gap: 2px; margin-bottom: 5px; padding: 6px; border: 0; border-radius: 6px; background: var(--bg-active); color: var(--text); cursor: pointer; text-align: left; overflow: hidden; }
  .calendar-chip:hover { background: var(--bg-element); }
  .calendar-chip span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 11px; }
  .calendar-chip small { color: var(--text-muted); font-size: 10px; }
  .calendar-empty { max-width: 1120px; margin: 0 auto; padding: 48px 0; text-align: center; color: var(--text-muted); font-size: 14px; }
  @media (max-width: 720px) { .calendar-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
</style>
