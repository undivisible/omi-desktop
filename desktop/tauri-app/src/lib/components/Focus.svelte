<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { Button, Input } from "kumo-svelte";
  import { focusAppsLabel, isFocusGuideVisible } from "$lib/focus-guide";
  import { endFocusSession, getFocusStats, listFocusSessions, openFocusSession, pollFocusActivity, startFocusSession, type FocusActivity, type FocusSession } from "$lib/tauri";
  import { onMount } from "svelte";

  let sessions = $state<FocusSession[]>([]);
  let loading = $state(true);
  let focusName = $state("");
  let active = $state(false);
  let focusId = $state(0);
  let stats = $state<[number, number]>([0, 0]);
  let now = $state(Date.now());
  let elapsedTimer: number | undefined;
  let activityTimer: number | undefined;
  let activity = $state<FocusActivity | null>(null);
  const showGuide = $derived(isFocusGuideVisible(sessions, loading, active));

  async function loadFocus() {
    try {
      [sessions, stats] = await Promise.all([listFocusSessions(), getFocusStats()]);
      const open = openFocusSession(sessions);
      if (open) {
        focusId = open.id;
        focusName = open.name;
        active = true;
        startActivityTracking();
      }
    } catch { sessions = []; }
    loading = false;
  }

  onMount(() => {
    void loadFocus();
    elapsedTimer = window.setInterval(() => (now = Date.now()), 1000);
    return () => {
      if (elapsedTimer) clearInterval(elapsedTimer);
      stopActivityTracking();
    };
  });

  async function refreshActivity() {
    if (!active || !focusId) return;
    try { activity = await pollFocusActivity(focusId); } catch { activity = null; }
  }

  function startActivityTracking() {
    stopActivityTracking();
    void refreshActivity();
    activityTimer = window.setInterval(() => void refreshActivity(), 5_000);
  }

  function stopActivityTracking() {
    if (activityTimer) clearInterval(activityTimer);
    activityTimer = undefined;
  }

  async function toggle() {
    if (active) {
      const s = await endFocusSession(focusId);
      sessions = [s, ...sessions.filter(x => x.id !== s.id)];
      active = false;
      activity = null;
      stopActivityTracking();
      stats = await getFocusStats();
    } else {
      const name = focusName.trim() || `Focus ${new Date().toLocaleTimeString()}`;
      const s = await startFocusSession(name);
      focusId = s.id;
      active = true;
      startActivityTracking();
    }
  }

  function fmtDate(iso: string) { try { return new Date(iso).toLocaleString(); } catch { return iso; } }
  function elapsed(startedAt: string) { return Math.max(0, Math.floor((now - Date.parse(startedAt)) / 1000 / 60)); }
</script>

<div class="focus">
  <header>
    <h1>Focus</h1>
    <p class="intro">Choose one task, start a local session, and keep an honest record of the time you spend.</p>
  </header>
  <div class="status" class:active>
    <MaterialIcon name={active ? "play_circle" : "pause_circle"} size={16} />
    {active ? `In progress · ${elapsed(sessions.find((session) => session.id === focusId)?.started_at || new Date(now).toISOString())}m` : "Ready when you are"}
    <span>{stats[0]} sessions · {Math.round(stats[1])}m total</span>
  </div>
  {#if active && activity}
    <p class="activity">Tracking {activity.name}{#if activity.window_title} · {activity.window_title}{/if}</p>
  {/if}
  {#if showGuide}
    <section class="guide" aria-label="How Focus works">
      <strong>Start with one task</strong>
      <p>Name what you want to do, start the session, then stop it when you are done.</p>
    </section>
  {/if}
  <form class="controls" onsubmit={(event) => { event.preventDefault(); void toggle(); }}>
    <label for="focus-name">What are you working on?</label>
    <Input id="focus-name" size="sm" bind:value={focusName} placeholder="Optional — e.g. finish the project brief" disabled={active} />
    <Button type="submit" size="sm" variant={active ? "destructive" : "primary"}>
      <MaterialIcon name={active ? "stop" : "play_arrow"} size={14} />
      {active ? "Stop focus" : "Start focus"}
    </Button>
  </form>
  <div class="session-list">
    {#each sessions as s (s.id)}
      <div class="session-card">
        <div class="info">
          <strong>{s.name || "Focus"}</strong>
          <span class="meta">{fmtDate(s.started_at)}{#if s.duration_secs} · {Math.round(s.duration_secs / 60)}m{/if}</span>
          {#if focusAppsLabel(s.app_tracked)}
            <span class="meta">Apps · {focusAppsLabel(s.app_tracked)}</span>
          {/if}
        </div>
      </div>
    {/each}
  </div>
</div>
<style>
  .focus { display: flex; flex-direction: column; gap: 12px; max-width: 900px; margin: 0 auto; padding-top: 12px; }
  header { display: grid; gap: 4px; }
  h1 { margin: 0; color: var(--text); font-size: 28px; line-height: 1.15; }
  .controls { display: flex; gap: 8px; align-items: center; }
  .controls label { font-size: 12px; color: var(--text-soft); white-space: nowrap; }
  .controls :global(input) { flex: 1; }
  .intro, .guide p { margin: 0; color: var(--text-muted); font-size: 13px; line-height: 1.45; }
  .guide { display: grid; gap: 4px; padding: 12px; border: 1px solid var(--border-subtle); border-radius: 8px; background: var(--bg-element); }
  .status { display: flex; align-items: center; gap: 7px; padding: 10px 12px; border: 1px solid var(--border-subtle); border-radius: 8px; color: var(--text-soft); font-size: 13px; background: var(--bg-element); }
  .status.active { color: var(--text); }
  .status span { margin-left: auto; color: var(--text-muted); font-size: 12px; }
  .activity { margin: -4px 0 0; color: var(--text-muted); font-size: 12px; }
  .session-list { display: flex; flex-direction: column; gap: 4px; }
  .session-card { padding: 8px 12px; background: var(--bg-secondary); border-radius: 8px; }
  .info { display: flex; flex-direction: column; gap: 2px; }
  .meta { font-size: 11px; color: var(--text-muted); }
</style>
