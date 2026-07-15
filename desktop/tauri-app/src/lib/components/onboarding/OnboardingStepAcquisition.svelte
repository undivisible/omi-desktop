<script lang="ts">
  import { onboardingAcquisitionSource, onboardingAcquisitionSources } from "$lib/onboarding-flow";

  let { submit }: { submit: (source: string) => Promise<void> } = $props();
  let selected = $state("");
  let other = $state("");
  let saving = $state(false);
  let error = $state("");
  const source = $derived(onboardingAcquisitionSource(selected, other));

  async function save() {
    if (!source) {
      error = selected === "Other" ? "Tell us where you found Omi" : "Choose how you found Omi";
      return;
    }
    saving = true;
    error = "";
    try {
      await submit(source);
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not save your answer";
    } finally {
      saving = false;
    }
  }
</script>

<form class="flex flex-1 flex-col justify-center gap-4 px-10 pb-24" onsubmit={(event) => { event.preventDefault(); void save(); }}>
  <div class="text-[clamp(32px,3.2vw,40px)] font-normal">How did you find Omi?</div>
  <p class="m-0 text-[var(--text-muted)] text-sm max-w-[560px]">This helps us understand which introductions are useful.</p>
  <div class="max-w-[560px] flex flex-wrap gap-2">
    {#each onboardingAcquisitionSources as option (option)}
      <button class="rounded-full border px-3 py-2 text-sm cursor-pointer {selected === option ? 'border-[var(--border-focus)] bg-[var(--accent-dim)] text-[var(--accent)]' : 'border-[var(--border-subtle)] bg-[var(--bg-element)] text-[var(--text)]'}" type="button" onclick={() => { selected = option; if (option !== "Other") other = ""; }}>{option}</button>
    {/each}
  </div>
  {#if selected === "Other"}<input class="max-w-[560px] rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-element)] px-3 py-3 text-[var(--text)]" bind:value={other} placeholder="Please specify" aria-label="Where you found Omi" />{/if}
  {#if error}<p class="m-0 text-sm text-[var(--danger)]">{error}</p>{/if}
  <button class="self-start border-0 rounded-lg px-[18px] py-3 bg-[var(--text)] text-[var(--bg)] font-semibold cursor-pointer disabled:opacity-55" type="submit" disabled={saving}>Continue</button>
</form>
