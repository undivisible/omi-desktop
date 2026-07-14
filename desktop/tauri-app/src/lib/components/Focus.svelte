<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { endFocusSession, getFocusSummary, listFocusSessions, openFocusSession, startFocusSession, type FocusSession, type FocusSummary } from "$lib/tauri";
  import { onMount } from "svelte";

  let sessions = $state<FocusSession[]>([]);
  let loading = $state(true);
  let focusName = $state("");
  let active = $state(false);
  let focusId = $state(0);
  let summary = $state<FocusSummary | null>(null);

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
  <h2>Focus</h2>
  <div class="controls">
    <input type="text" class="setting-input" bind:value={focusName} placeholder="Session name..." disabled={active} />
    <button type="button" class="ghost sm" class:on={active} onclick={toggle}>
      <MaterialIcon name={active ? "stop" : "play_arrow"} size={14} />
      {active ? "Stop" : "Start"}
    </button>
  </div>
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
  .focus { padding: 4px; display: flex; flex-direction: column; gap: 12px; }
  .controls { display: flex; gap: 8px; align-items: center; }
  .session-list { display: flex; flex-direction: column; gap: 4px; }
  .session-card { padding: 8px 12px; background: var(--bg-secondary); border-radius: 8px; }
  .info { display: flex; flex-direction: column; gap: 2px; }
  .meta { font-size: 11px; color: var(--text-muted); }
  .on { background: var(--accent) !important; color: #000; }
  .summary { margin:0; color:var(--text-muted); font-size:11px; }
</style>
