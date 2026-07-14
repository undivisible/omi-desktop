<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { getRewindFrame, type TimelineSegment } from "$lib/tauri";

  let { frameId, frames, onClose }: {
    frameId: string | null;
    frames: TimelineSegment[];
    onClose: () => void;
  } = $props();

  let currentIndex = $state(0);
  let currentFrame = $state<string | null>(null);
  let loading = $state(false);
  let requestCounter = $state(0);

  $effect(() => {
    if (frameId == null) return;
    const idx = frames.findIndex((f) => String(f.id) === frameId);
    if (idx === -1) return;
    currentIndex = idx;
    loadFrame(idx);
  });

  async function loadFrame(index: number) {
    const item = frames[index];
    if (!item) return;
    loading = true;
    const request = ++requestCounter;
    try {
      const frame = await getRewindFrame(item.id);
      if (request === requestCounter) currentFrame = frame;
    } catch {
      if (request === requestCounter) currentFrame = null;
    } finally {
      if (request === requestCounter) loading = false;
    }
  }

  function next() {
    if (currentIndex < frames.length - 1) {
      currentIndex++;
      loadFrame(currentIndex);
    }
  }

  function prev() {
    if (currentIndex > 0) {
      currentIndex--;
      loadFrame(currentIndex);
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === "Escape") onClose();
    if (e.key === "ArrowLeft") { e.preventDefault(); prev(); }
    if (e.key === "ArrowRight") { e.preventDefault(); next(); }
  }

  function formatDate(iso: string): string {
    if (!iso) return "";
    try { return new Date(iso).toLocaleString(); } catch { return iso; }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="lightbox-backdrop" onclick={onClose} onkeydown={handleKeydown} role="dialog" aria-modal="true" aria-label="Screenshot viewer" tabindex="-1">
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="lightbox" onclick={(e: MouseEvent) => e.stopPropagation()} onkeydown={(e: KeyboardEvent) => e.stopPropagation()}>
    <div class="lightbox-header">
      <span>{currentIndex + 1} of {frames.length}</span>
      <button type="button" class="ghost xs" onclick={onClose} aria-label="Close viewer"><MaterialIcon name="close" size={16} /></button>
    </div>
    <div class="lightbox-frame">
      {#if loading}
        <MaterialIcon name="progress_activity" size={32} />
      {:else if currentFrame}
        <img src={currentFrame} alt="Frame {currentIndex + 1} at {formatDate(frames[currentIndex]?.start_timestamp || '')}" />
      {:else}
        <span>Frame unavailable</span>
      {/if}
    </div>
    <div class="lightbox-controls">
      <button type="button" class="ghost sm" onclick={prev} disabled={currentIndex === 0}><MaterialIcon name="chevron_left" size={20} /></button>
      <span class="lightbox-info">{frames[currentIndex]?.app_name || 'Screen'} · {formatDate(frames[currentIndex]?.start_timestamp || '')}</span>
      <button type="button" class="ghost sm" onclick={next} disabled={currentIndex >= frames.length - 1}><MaterialIcon name="chevron_right" size={20} /></button>
    </div>
  </div>
</div>

<style>
  .lightbox-backdrop {
    position: fixed;
    inset: 0;
    z-index: 30;
    display: grid;
    place-items: center;
    padding: 24px;
    background: rgb(0 0 0 / 78%);
  }
  .lightbox {
    display: flex;
    flex-direction: column;
    width: min(100%, 1080px);
    max-height: calc(100vh - 48px);
    gap: 10px;
    padding: 14px;
    border-radius: 12px;
    background: var(--bg-elevated);
    border: 1px solid var(--border);
  }
  .lightbox-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    color: var(--text-muted);
    font-size: 12px;
  }
  .lightbox-frame {
    display: grid;
    min-height: 240px;
    place-items: center;
    overflow: hidden;
    border-radius: 8px;
    background: #000;
    color: var(--text-muted);
  }
  .lightbox-frame img {
    display: block;
    max-width: 100%;
    max-height: calc(100vh - 220px);
    object-fit: contain;
  }
  .lightbox-controls {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
  }
  .lightbox-info {
    color: var(--text-muted);
    font-size: 11px;
    text-align: center;
    min-width: 200px;
  }
</style>
