<script lang="ts">
  import { app } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { hasVisibleBriefing, shouldShowIdleBriefing, type ProactiveBriefing as ProactiveBriefingData } from "$lib/proactive-briefing";

  let { briefing }: { briefing: ProactiveBriefingData | null } = $props();
  const hasBriefing = $derived(hasVisibleBriefing(briefing));
  const showIdleBriefing = $derived(shouldShowIdleBriefing(app.threads.some((thread) => thread.messages.length > 0)));
</script>

{#if hasBriefing && briefing}
  <button type="button" class="briefing-card" onclick={() => { app.screen = "workspace"; app.workspaceView = "calendar"; app.calendarMode = "tasks"; }}>
    <div class="briefing-label"><MaterialIcon name="wb_sunny" size={16} />Morning briefing</div>
    <div class="briefing-summary">{briefing.summary}</div>
    {#each briefing.highlights as highlight (highlight.kind + highlight.title)}
      <div class="briefing-highlight"><span>{highlight.title}</span><span>{highlight.detail}</span></div>
    {/each}
  </button>
{:else if showIdleBriefing}
  <section class="briefing-card idle" aria-label="Proactive assistant status">
    <div class="briefing-label"><MaterialIcon name="auto_awesome" size={16} />Omi is ready</div>
    <div class="briefing-summary">Tasks, calendar events, and high-confidence insights will appear here when they need attention.</div>
  </section>
{/if}

<style>
  .briefing-card { display: flex; flex-direction: column; gap: 5px; width: 100%; margin: 0 0 10px; padding: 12px; border: 1px solid var(--border); border-radius: 8px; background: var(--surface); color: var(--text); text-align: left; cursor: pointer; }
  .briefing-card:hover { background: var(--bg-elevated); }
  .briefing-card.idle { cursor: default; }
  .briefing-card.idle:hover { background: var(--surface); }
  .briefing-label { display: flex; align-items: center; gap: 6px; color: var(--text-muted); font-size: 12px; font-weight: 600; }
  .briefing-summary { font-size: 13px; }
  .briefing-highlight { display: flex; justify-content: space-between; gap: 8px; color: var(--text-muted); font-size: 12px; }
  .briefing-highlight span:first-child { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--text-soft); }
  .briefing-highlight span:last-child { flex-shrink: 0; }
</style>
