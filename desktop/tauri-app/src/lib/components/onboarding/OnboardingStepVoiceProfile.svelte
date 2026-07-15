<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { app } from "$lib/app.svelte";

  let { next }: { next: () => void } = $props();
  let status = $state("idle");
  let errorMsg = $state("");
  let progress = $state(0);
  let recordedPath = $state("");

  const DURATION_SECS = 12;
  const sample = $derived.by(() => {
    const name = app.settings.name || "I";
    const projects = app.scan?.project_names?.slice(0, 2).join(" and ");
    const technologies = app.scan?.technologies?.slice(0, 2).join(" and ");
    if (projects && technologies) return `Hi, I'm ${name}. I'm working on ${projects} with ${technologies}, and I want Omi to help me stay focused and remember what matters.`;
    if (projects) return `Hi, I'm ${name}. I'm working on ${projects}, and I want Omi to help me stay focused and remember what matters.`;
    return `Hi, I'm ${name}. I want Omi to help me stay focused and remember what matters.`;
  });

  async function startRecording() {
    status = "recording";
    errorMsg = "";
    progress = 0;
    const interval = setInterval(() => {
      progress = Math.min(100, progress + 100 / (DURATION_SECS * 10));
    }, 100);

    try {
      recordedPath = (await invoke("record_speech_profile", {
        durationSecs: DURATION_SECS,
      })) as string;
      clearInterval(interval);
      progress = 100;
      await uploadRecording(recordedPath);
    } catch (e) {
      clearInterval(interval);
      status = "error";
      errorMsg = String(e);
    }
  }

  async function uploadRecording(path: string) {
    status = "uploading";
    try {
      await invoke("upload_speech_profile", { path });
      status = "done";
    } catch (e) {
      status = "error";
      errorMsg = String(e);
    }
  }

  function skip() {
    next();
  }
</script>

<div class="flex h-full flex-1 flex-col items-center justify-center gap-4 px-10 pb-24 text-center">
  <div class="text-[clamp(32px,3.2vw,40px)] font-normal">Voice Profile</div>
  <p class="m-0 text-[var(--text-muted)] text-sm max-w-[560px]">Record a short sample so Omi can recognize you in conversations. Speak naturally — about 12 seconds.</p>

  <div class="w-full max-w-[560px] p-7 rounded-[28px] bg-[var(--bg-elevated)] border border-[var(--border-subtle)] flex flex-col gap-4 items-start text-left">
    {#if status === "idle"}
      <div class="sample"><span>Try reading this:</span><p>{sample}</p></div>
      <button class="inline-flex items-center gap-2 border-0 rounded-lg px-[18px] py-3 bg-[var(--text)] text-[var(--bg)] font-semibold cursor-pointer" onclick={startRecording}><MaterialIcon name="mic" size={18} /> Start Recording</button>
      <button class="self-start text-sm text-[var(--text-muted)] bg-transparent border-0 cursor-pointer px-0" onclick={skip}>Skip for now</button>
    {:else if status === "recording"}
      <div class="w-full flex flex-col items-center gap-3">
        <MaterialIcon name="mic" size={32} class="pulse" />
        <div class="w-full h-2 rounded-full bg-[var(--bg-element)] overflow-hidden"><div class="h-full bg-[var(--accent)] transition-[width] duration-100" style="width: {progress}%"></div></div>
        <p class="m-0 text-sm text-[var(--text-muted)]">Recording…</p>
      </div>
    {:else if status === "uploading"}
      <div class="w-full flex flex-col items-center gap-3">
        <div class="voice-profile-skeleton" aria-label="Uploading voice profile" aria-busy="true"><span></span><span></span></div>
      </div>
    {:else if status === "done"}
      <div class="w-full flex flex-col items-center gap-3">
        <div class="icon-green"><MaterialIcon name="check_circle" size={32} /></div>
        <p class="m-0 text-sm">Voice profile saved.</p>
        <button class="inline-flex items-center gap-2 border-0 rounded-lg px-[18px] py-3 bg-[var(--text)] text-[var(--bg)] font-semibold cursor-pointer" onclick={() => void next()}>Continue <MaterialIcon name="chevron_right" size={15} /></button>
      </div>
    {:else if status === "error"}
      <div class="w-full flex flex-col items-center gap-3">
        <div class="icon-red"><MaterialIcon name="error" size={32} /></div>
        <p class="m-0 text-sm text-red">{errorMsg}</p>
      </div>
      <button class="self-start text-sm text-[var(--text-muted)] bg-transparent border-0 cursor-pointer px-0" onclick={() => { status = "idle"; progress = 0; }}>Try again</button>
      <button class="self-start text-sm text-[var(--text-muted)] bg-transparent border-0 cursor-pointer px-0" onclick={next}>Skip</button>
    {/if}
  </div>
</div>

<style>
  .icon-green :global(svg) { color: #4caf50; }
  .icon-red :global(svg) { color: #ff8c8c; }
  .text-red { color: #ff8c8c; }
  .voice-profile-skeleton { display:grid; width:100%; gap:10px; }
  .voice-profile-skeleton span { height:16px; border-radius:4px; background:var(--bg-element); animation:pulse 1.2s ease-in-out infinite alternate; }
  .voice-profile-skeleton span:first-child { height:32px; width:32px; justify-self:center; border-radius:50%; }
  .voice-profile-skeleton span:last-child { width:40%; justify-self:center; }
  .sample { display:grid; gap:6px; padding:12px; border:1px solid var(--border-subtle); border-radius:10px; background:var(--bg-element); }
  .sample span { color:var(--text-muted); font-size:12px; }
  .sample p { margin:0; color:var(--text-soft); font-size:14px; line-height:1.5; }
  :global(.pulse) { color: #f44; animation: pulse 1s ease-in-out infinite; }
  @keyframes pulse {
    0%, 100% { opacity: 0.5; transform: scale(0.95); }
    50% { opacity: 1; transform: scale(1.05); }
  }
</style>
