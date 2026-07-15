<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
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
  const openSession = $derived(sessions.find((session) => session.id === focusId));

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
    } catch {
      sessions = [];
    }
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
    try {
      activity = await pollFocusActivity(focusId);
    } catch {
      activity = null;
    }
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
      sessions = [s, ...sessions.filter((x) => x.id !== s.id)];
      active = false;
      activity = null;
      stopActivityTracking();
      stats = await getFocusStats();
    } else {
      const name = focusName.trim() || `Focus ${new Date().toLocaleTimeString()}`;
      const s = await startFocusSession(name);
      focusId = s.id;
      focusName = name;
      active = true;
      startActivityTracking();
    }
  }

  function fmtDate(iso: string) {
    try {
      return new Date(iso).toLocaleString();
    } catch {
      return iso;
    }
  }

  function elapsed(startedAt: string) {
    return Math.max(0, Math.floor((now - Date.parse(startedAt)) / 1000 / 60));
  }
</script>

<div class="mx-auto flex h-full min-h-0 w-full max-w-[760px] flex-col">
  <div class="min-h-0 flex-1 overflow-auto px-1 pb-4 pt-2">
    {#if showGuide}
      <div class="mx-auto flex min-h-[48vh] max-w-[480px] flex-col items-center justify-center gap-3 text-center">
        <div class="grid h-12 w-12 place-items-center rounded-[14px] bg-[var(--bg-element)] text-[var(--text)]">
          <MaterialIcon name="target" size={22} />
        </div>
        <div class="text-[22px] font-semibold tracking-[-0.02em] text-[var(--text)]">Start a focus session</div>
        <p class="m-0 text-[14px] leading-relaxed text-[var(--text-muted)]">
          Name one task below, start the session, then stop it when you’re done. Your history will show up here like a chat.
        </p>
      </div>
    {:else}
      <div class="flex flex-col gap-3">
        {#if active && openSession}
          <div class="max-w-[88%] self-end rounded-[14px] bg-[var(--bg-active)] px-3.5 py-3 text-[var(--text)]">
            <div class="mb-1 text-[10px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">You</div>
            <div class="text-[14px] leading-snug">{openSession.name || focusName || "Focus"}</div>
          </div>
          <div class="max-w-[88%] self-start rounded-[14px] bg-[var(--bg-element)] px-3.5 py-3 text-[var(--text)]">
            <div class="mb-1 text-[10px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">Focus</div>
            <div class="text-[14px] leading-snug">
              In progress · {elapsed(openSession.started_at)}m
              {#if activity}
                <span class="text-[var(--text-muted)]"> · tracking {activity.name}{#if activity.window_title} · {activity.window_title}{/if}</span>
              {/if}
            </div>
          </div>
        {/if}

        {#each sessions as session (session.id)}
          {#if !(active && session.id === focusId)}
            <div class="max-w-[88%] self-end rounded-[14px] bg-[var(--bg-active)] px-3.5 py-3 text-[var(--text)]">
              <div class="mb-1 text-[10px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">You</div>
              <div class="text-[14px] leading-snug">{session.name || "Focus"}</div>
            </div>
            <div class="max-w-[88%] self-start rounded-[14px] bg-[var(--bg-element)] px-3.5 py-3 text-[var(--text)]">
              <div class="mb-1 text-[10px] font-semibold uppercase tracking-[0.08em] text-[var(--text-muted)]">Focus</div>
              <div class="text-[14px] leading-snug">
                {fmtDate(session.started_at)}
                {#if session.duration_secs}
                  · {Math.round(session.duration_secs / 60)}m
                {/if}
              </div>
              {#if focusAppsLabel(session.app_tracked)}
                <div class="mt-1 text-[12px] text-[var(--text-muted)]">Apps · {focusAppsLabel(session.app_tracked)}</div>
              {/if}
            </div>
          {/if}
        {/each}
      </div>
    {/if}
  </div>

  <form
    class="mt-auto shrink-0 overflow-hidden rounded-[10px] bg-[var(--bg-active)]"
    onsubmit={(event) => {
      event.preventDefault();
      void toggle();
    }}
  >
    <div class="rounded-[10px] bg-[var(--bg-elevated)] px-3.5 pt-3.5 pb-2">
      <input
        id="focus-name"
        class="w-full border-0 bg-transparent text-[15px] leading-6 text-[var(--text)] outline-none placeholder:text-[var(--text-muted)] disabled:opacity-60"
        bind:value={focusName}
        placeholder="What are you working on?"
        disabled={active}
        aria-label="What are you working on?"
      />
    </div>
    <div class="flex h-[34px] items-center justify-between gap-2 px-2.5">
      <div class="text-[11px] text-[var(--text-muted)]">
        {stats[0]} sessions · {Math.round(stats[1])}m total
      </div>
      <button
        type="submit"
        class="inline-flex items-center gap-1 border-0 bg-transparent p-0 text-[12px] text-[var(--text)] cursor-pointer disabled:opacity-40"
        aria-label={active ? "Stop focus" : "Start focus"}
      >
        <MaterialIcon name={active ? "stop" : "arrow_upward"} size={15} />
        {active ? "Stop" : "Start"}
      </button>
    </div>
  </form>
</div>
