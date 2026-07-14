<script lang="ts">
  import { app } from "$lib/app.svelte";
</script>

{#if app.toast}
  <div class="toast" role="status">{app.toast}</div>
{/if}

<style>
  .toast {
    position: fixed;
    left: 50%;
    bottom: 28px;
    transform: translateX(-50%);
    z-index: 50;
    padding: 10px 16px;
    border-radius: var(--radius-pill);
    color: var(--text);
    background: var(--bg-elevated);
    border: 1px solid var(--border);
    box-shadow: var(--shadow);
    font-size: 13px;
    max-width: min(480px, calc(100vw - 32px));
  }
</style>
