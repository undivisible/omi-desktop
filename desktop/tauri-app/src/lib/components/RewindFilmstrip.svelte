<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import type { TimelineSegment } from "$lib/tauri";

  let { frames, activeFrameId, onSelectFrame }: {
    frames: TimelineSegment[];
    activeFrameId: string | null;
    onSelectFrame: (index: number) => void;
  } = $props();

  function formatTime(iso: string): string {
    if (!iso) return "";
    try { return new Date(iso).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }); } catch { return ""; }
  }
</script>

{#if frames.length > 0}
  <div class="filmstrip">
    <div class="filmstrip-scroll">
      {#each frames as item, index (item.id)}
        <button
          class="filmstrip-item"
          class:active={activeFrameId === String(item.id)}
          onclick={() => onSelectFrame(index)}
        >
          <div class="filmstrip-thumb"><MaterialIcon name="photo_camera" size={18} /></div>
          <span class="filmstrip-time">{formatTime(item.start_timestamp)}</span>
        </button>
      {/each}
    </div>
  </div>
{/if}

<style>
  .filmstrip {
    padding: 4px 0;
    border-bottom: 1px solid var(--border-subtle);
  }
  .filmstrip-scroll {
    display: flex;
    gap: 8px;
    overflow-x: auto;
    padding: 4px 0;
    scrollbar-width: thin;
    scrollbar-color: var(--border) transparent;
  }
  .filmstrip-item {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    border: 0;
    background: transparent;
    cursor: pointer;
    flex-shrink: 0;
    padding: 2px;
    border-radius: 8px;
    transition: background 0.15s;
  }
  .filmstrip-item:hover {
    background: var(--bg-element);
  }
  .filmstrip-item.active {
    background: var(--bg-element);
    outline: 2px solid var(--text-muted);
    outline-offset: -2px;
  }
  .filmstrip-thumb {
    display: grid;
    place-items: center;
    width: 72px;
    height: 48px;
    border-radius: 6px;
    background: var(--bg-elevated);
    color: var(--text-muted);
    border: 1px solid var(--border-subtle);
  }
  .filmstrip-time {
    font-size: 10px;
    color: var(--text-muted);
    white-space: nowrap;
  }
</style>
