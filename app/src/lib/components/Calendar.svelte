<script lang="ts">
  import { onMount } from "svelte";
  import { app, showToast } from "$lib/app.svelte";
  import { createNoteFromCalendarEvent, listCalendarEvents, type CalendarEvent } from "$lib/tauri";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";

  let events = $state<CalendarEvent[]>([]);
  let loading = $state(false);

  const visibleEvents = $derived(
    events.filter((event) => {
      const q = app.globalSearchQuery.trim().toLowerCase();
      if (!q) return true;
      return event.title.toLowerCase().includes(q) || formatTime(event.start).toLowerCase().includes(q);
    }),
  );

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

  onMount(() => { void load(); });
</script>

<div class="calendar-page">
  <header class="calendar-header">
    <div>
      <h1>Calendar</h1>
      <p>Upcoming events from your connected calendars.</p>
    </div>
    <button type="button" onclick={() => void load()} disabled={loading} aria-label="Refresh calendar">
      <MaterialIcon name="refresh" size={16} />
    </button>
  </header>

  {#if loading && !events.length}
    <div class="calendar-empty">Loading calendar…</div>
  {:else if !visibleEvents.length}
    <div class="calendar-empty">{app.globalSearchQuery ? "No matching events." : "No upcoming events."}</div>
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
</div>

<style>
  .calendar-page {
    height: 100%;
    overflow: auto;
    padding: 36px clamp(24px, 5vw, 72px);
  }
  .calendar-header {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 24px;
    max-width: 1120px;
    margin: 0 auto 28px;
  }
  .calendar-header h1 {
    margin: 0;
    font-size: 22px;
    letter-spacing: -0.02em;
  }
  .calendar-header p {
    margin: 6px 0 0;
    color: var(--text-muted);
    font-size: 13px;
  }
  .calendar-header button {
    border: 0;
    background: var(--bg-active);
    color: var(--text);
    width: 32px;
    height: 32px;
    border-radius: 8px;
    display: grid;
    place-items: center;
    cursor: pointer;
  }
  .calendar-header button:disabled { opacity: 0.5; }
  .calendar-list {
    list-style: none;
    margin: 0 auto;
    padding: 0;
    max-width: 1120px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .calendar-event {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 14px 16px;
    border-radius: 10px;
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
  }
  .calendar-meta {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }
  .calendar-title {
    font-weight: 500;
    font-size: 14px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .calendar-time {
    font-size: 12px;
    color: var(--text-muted);
  }
  .calendar-event button {
    border: 0;
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    padding: 4px;
    border-radius: 6px;
    transition: background 120ms ease, color 120ms ease;
  }
  .calendar-event button:hover {
    background: var(--bg-active);
    color: var(--text);
  }
  .calendar-empty {
    max-width: 1120px;
    margin: 0 auto;
    padding: 48px 0;
    text-align: center;
    color: var(--text-muted);
    font-size: 14px;
  }
</style>
