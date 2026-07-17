<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { onboardingGoalName } from "$lib/onboarding-flow";
  import { createRewindGoal } from "$lib/tauri";

  let { next }: { next: () => void } = $props();
  let goal = $state("");
  let saving = $state(false);
  let error = $state("");

  async function save() {
    const name = onboardingGoalName(goal);
    if (!name) return next();
    saving = true;
    error = "";
    try {
      await createRewindGoal({
        name,
        target: 1,
        current: 0,
        unit: "complete",
        completed: false,
        created_at: new Date().toISOString(),
      });
      next();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not save your goal";
    } finally {
      saving = false;
    }
  }
</script>

<form class="flex flex-1 flex-col justify-center gap-4 px-10 pb-24" onsubmit={(event) => { event.preventDefault(); void save(); }}>
  <div class="text-[clamp(32px,3.2vw,40px)] font-normal">What do you want to make progress on?</div>
  <p class="m-0 text-[var(--text-muted)] text-sm max-w-[560px]">Add one goal now. Omi keeps it in your private local Rewind timeline.</p>
  <div class="max-w-[560px] p-7 rounded-[28px] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] flex flex-col gap-3">
    <input class="w-full rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-element)] px-3 py-3 text-[var(--text)]" bind:value={goal} placeholder="Finish my portfolio" aria-label="First goal" />
    {#if error}<p class="m-0 text-sm text-[var(--danger)]">{error}</p>{/if}
    <div class="flex gap-3 flex-wrap">
      <button class="inline-flex items-center gap-2 border-0 rounded-lg px-[18px] py-3 bg-[var(--text)] text-[var(--bg)] font-semibold cursor-pointer disabled:opacity-55" type="submit" disabled={saving} aria-label={saving ? "Saving goal" : undefined}>{#if saving}<span class="h-4 w-16 animate-pulse rounded bg-black/20" aria-busy="true"></span>{:else}Save goal<MaterialIcon name="chevron_right" size={14} />{/if}</button>
      <button class="border-0 bg-transparent text-[var(--text-muted)] cursor-pointer px-2" type="button" onclick={next} disabled={saving}>Skip for now</button>
    </div>
  </div>
</form>
