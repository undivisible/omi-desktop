<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { isFocusGuideVisible } from "$lib/focus-guide";
  import { endFocusSession, getFocusSummary, listFocusSessions, openFocusSession, startFocusSession, type FocusSession, type FocusSummary } from "$lib/tauri";
  import { onMount } from "svelte";

  let sessions = $state<FocusSession[]>([]);
  let loading = $state(true);
  let focusName = $state("");
  let active = $state(false);
  let focusId = $state(0);
  let summary = $state<FocusSummary | null>(null);
  const showGuide = $derived(isFocusGuideVisible(sessions, loading, active));

  onMount(async () => {
    try {
      [sessions, summary] = await Promise.all([listFocusSessions(), getFocusSummary()]);
      const open = openFocusSession(sessions);
      if (open) {
        focusId = open.id;
        focusName = open.name;
        active = true;
      }
    } catch { sessions = []; }
    loading = false;
  });

  async function toggle() {
    if (active) {
      const s = await endFocusSession(focusId);
      sessions = [s, ...sessions.filter(x => x.id !== s.id)];
      active = false;
      summary = await getFocusSummary();
    } else {
      const name = focusName.trim() || `Focus ${new Date().toLocaleTimeString()}`;
      const s = await startFocusSession(name);
      focusId = s.id;
      active = true;
    }
  }

  function fmtDate(iso: string) { try { return new Date(iso).toLocaleString(); } catch { return iso; } }
</script>

<div class="focus">
  <p class="intro">Focus records a local work session so you can see what you finished and how long it took.</p>
  {#if showGuide}
    <section class="guide" aria-label="How Focus works">
      <strong>Start with one task</strong>
      <p>Name what you want to do, start the session, then stop it when you are done.</p>
    </section>
  {/if}
  <form class="controls" onsubmit={(event) => { event.preventDefault(); void toggle(); }}>
    <label for="focus-name">What are you working on?</label>
    <input id="focus-name" type="text" class="setting-input" bind:value={focusName} placeholder="Optional — e.g. finish the project brief" disabled={active} />
    <button type="submit" class="ghost sm" class:on={active}>
      <MaterialIcon name={active ? "stop" : "play_arrow"} size={14} />
      {active ? "Stop focus" : "Start focus"}
    </button>
  </form>
  {#if summary}<p class="summary">{summary.total_sessions} assistant focus sessions · {Math.round(summary.total_focus_ms / 60000)}m total</p>{/if}
  <div class="session-list">
    {#each sessions as s (s.id)}
      <div class="session-card">
        <div class="info">
          <strong>{s.name || "Focus"}</strong>
          <span class="meta">{fmtDate(s.started_at)}{#if s.duration_secs} · {Math.round(s.duration_secs / 60)}m{/if}</span>
        </div>
      </div>
    {/each}
  </div>
</div>
<style>
  .focus { display: flex; flex-direction: column; gap: 12px; }
  .controls { display: flex; gap: 8px; align-items: center; }
  .controls label { font-size: 12px; color: var(--text-soft); white-space: nowrap; }
  .controls input { flex: 1; }
  .intro, .guide p { margin: 0; color: var(--text-muted); font-size: 13px; line-height: 1.45; }
  .guide { display: grid; gap: 4px; padding: 12px; border: 1px solid var(--border-subtle); border-radius: 8px; background: var(--bg-element); }
  .session-list { display: flex; flex-direction: column; gap: 4px; }
  .session-card { padding: 8px 12px; background: var(--bg-secondary); border-radius: 8px; }
  .info { display: flex; flex-direction: column; gap: 2px; }
  .meta { font-size: 11px; color: var(--text-muted); }
  .on { background: var(--accent) !important; color: #000; }
  .summary { margin:0; color:var(--text-muted); font-size:11px; }
</style>
