<script lang="ts">
  import { canPersistAiConsent, onboardingSaveError } from "$lib/onboarding-flow";

  let { agree }: { agree: () => Promise<void> } = $props();
  let accepted = $state(false);
  let saving = $state(false);
  let error = $state("");

  async function submit() {
    if (!canPersistAiConsent(accepted)) return;
    saving = true;
    error = "";
    try {
      await agree();
    } catch (cause) {
      error = onboardingSaveError(cause, "Could not save your consent");
    } finally {
      saving = false;
    }
  }
</script>

<form class="flex flex-1 flex-col justify-center gap-4 px-10 pb-24" onsubmit={(event) => { event.preventDefault(); void submit(); }}>
  <div class="text-[clamp(32px,3.2vw,40px)] font-normal">Your data and AI</div>
  <p class="m-0 text-[var(--text-muted)] text-sm max-w-[560px]">Omi processes the notes you choose to capture so it can create transcripts, tasks, and memories. Your data stays in your configured storage and is only sent to an AI provider when you connect one.</p>
  <label class="max-w-[560px] p-5 rounded-[24px] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] flex items-start gap-3 cursor-pointer">
    <input class="mt-1" type="checkbox" bind:checked={accepted} />
    <span class="text-sm leading-6">I understand how Omi uses my captured data for AI features.</span>
  </label>
  {#if error}<p class="m-0 text-sm text-[var(--danger)]">{error}</p>{/if}
  <button class="self-start border-0 rounded-lg px-[18px] py-3 bg-[var(--text)] text-[var(--bg)] font-semibold cursor-pointer disabled:opacity-55" type="submit" disabled={!accepted || saving} aria-label={saving ? "Saving consent" : undefined}>{#if saving}<span class="block h-4 w-24 animate-pulse rounded bg-black/20" aria-busy="true"></span>{:else}Agree and continue{/if}</button>
</form>
