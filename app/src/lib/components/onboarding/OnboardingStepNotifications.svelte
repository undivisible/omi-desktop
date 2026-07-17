<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { app } from "$lib/app.svelte";
  import { saveSettings } from "$lib/tauri";

  let { next }: { next: () => void } = $props();
  let enabled = $state(app.settings.notificationsEnabled ?? true);
  let dailySummary = $state(app.settings.dailySummary ?? false);
  let saving = $state(false);
  let error = $state("");

  async function save() {
    saving = true;
    error = "";
    app.settings.notificationsEnabled = enabled;
    app.settings.dailySummary = enabled && dailySummary;
    try {
      await saveSettings(app.settings);
      next();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : "Could not save notification preferences";
    } finally {
      saving = false;
    }
  }
</script>

<form class="flex flex-1 flex-col justify-center gap-4 px-10 pb-24" onsubmit={(event) => { event.preventDefault(); void save(); }}>
  <div class="text-[clamp(32px,3.2vw,40px)] font-normal">How should Omi keep you in the loop?</div>
  <p class="m-0 text-[var(--text-muted)] text-sm max-w-[560px]">You can change this later in Settings.</p>
  <div class="max-w-[560px] p-7 rounded-[28px] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] flex flex-col gap-3">
    <label class="flex items-center justify-between gap-4 cursor-pointer"><span class="inline-flex items-center gap-2"><MaterialIcon name="notifications" size={18} />Notifications</span><input type="checkbox" bind:checked={enabled} /></label>
    <label class="flex items-center justify-between gap-4 cursor-pointer" class:opacity-50={!enabled}><span class="inline-flex items-center gap-2"><MaterialIcon name="wb_sunny" size={18} />Daily summary</span><input type="checkbox" bind:checked={dailySummary} disabled={!enabled} /></label>
    {#if error}<p class="m-0 text-sm text-[var(--danger)]">{error}</p>{/if}
    <button class="self-start inline-flex items-center gap-2 border-0 rounded-lg px-[18px] py-3 bg-[var(--text)] text-[var(--bg)] font-semibold cursor-pointer disabled:opacity-55" type="submit" disabled={saving} aria-label={saving ? "Saving notification preferences" : undefined}>{#if saving}<span class="h-4 w-16 animate-pulse rounded bg-black/20" aria-busy="true"></span>{:else}Continue<MaterialIcon name="chevron_right" size={14} />{/if}</button>
  </div>
</form>
