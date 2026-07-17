<script lang="ts">
  import { showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { exportView } from "$lib/tauri";

  let busy = $state<string | null>(null);

  async function doExport(format: string) {
    busy = format;
    try {
      const msg = await exportView(format);
      showToast(msg);
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Export failed");
    } finally {
      busy = null;
    }
  }
</script>

<div class="export-panel">
  <h3>Export</h3>
  <div class="export-buttons">
    <button type="button" class="ghost sm" disabled={busy !== null} onclick={() => doExport("screenshot")}>
      <MaterialIcon name="camera" size={14} />
      Screenshot
    </button>
    <button type="button" class="ghost sm" disabled={busy !== null} onclick={() => doExport("json")}>
      <MaterialIcon name="data_object" size={14} />
      JSON
    </button>
    <button type="button" class="ghost sm" disabled={busy !== null} onclick={() => doExport("markdown")}>
      <MaterialIcon name="description" size={14} />
      Markdown
    </button>
    <button type="button" class="ghost sm" disabled={busy !== null} onclick={() => doExport("csv")}>
      <MaterialIcon name="table_chart" size={14} />
      CSV
    </button>
  </div>
  {#if busy}
    <span class="sub">Exporting {busy}…</span>
  {/if}
</div>

<style>
  .export-panel {
    margin-top: 16px;
    padding-top: 12px;
    border-top: 1px solid var(--border-subtle);
  }
  .export-panel h3 {
    margin: 0 0 8px 0;
    font-size: 13px;
    font-weight: 600;
    color: var(--text-soft);
  }
  .export-buttons {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
</style>
