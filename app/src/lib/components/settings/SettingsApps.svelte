<script lang="ts">
  import { onMount } from "svelte";
  import { app, showToast } from "$lib/app.svelte";
  import { marketplaceApps, type MarketplaceApp } from "$lib/apps-catalog";
  import { omiApiGet, setAppEnabled } from "$lib/tauri";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";

  let apps = $state<MarketplaceApp[]>([]);
  let loading = $state(true);
  let query = $state("");
  let changing = $state("");
  const visible = $derived(apps.filter((entry) => `${entry.name} ${entry.description} ${entry.category}`.toLowerCase().includes(query.trim().toLowerCase())));

  async function load() {
    loading = true;
    try {
      apps = marketplaceApps(await omiApiGet("v2/apps?offset=0&limit=100", app.settings.authToken));
    } catch (error) {
      apps = [];
      showToast(error instanceof Error ? error.message : "Could not load apps");
    }
    loading = false;
  }

  async function toggle(entry: MarketplaceApp) {
    changing = entry.id;
    try {
      await setAppEnabled(entry.id, !entry.enabled, app.settings.authToken || "");
      apps = apps.map((candidate) => candidate.id === entry.id ? { ...candidate, enabled: !candidate.enabled } : candidate);
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Could not update app");
    }
    changing = "";
  }

  onMount(() => { void load(); });
</script>

<div class="settings-section apps">
  <div class="apps-heading">
    <div>
      <h2>Apps</h2>
      <p class="sub">Install capabilities that can act on Omi context.</p>
    </div>
    <button type="button" class="ghost sm" onclick={() => void load()} disabled={loading}>
      <MaterialIcon name="refresh" size={16} /> Refresh
    </button>
  </div>
  <input class="setting-input" bind:value={query} placeholder="Search apps" aria-label="Search apps" />
  {#if loading}
    <div class="apps-skeleton" aria-label="Loading apps" aria-busy="true"><span></span><span></span><span></span></div>
  {:else if visible.length === 0}
    <div class="empty-inline">No apps found.</div>
  {:else}
    <div class="apps-list">
      {#each visible as entry (entry.id)}
        <div class="app-row">
          <div class="app-icon">{#if entry.image}<img src={entry.image} alt="" />{:else}<MaterialIcon name="extension" size={18} />{/if}</div>
          <div class="app-copy"><strong>{entry.name}</strong><span>{entry.description || entry.category}</span><small>{entry.group}</small></div>
          <button type="button" class="ghost sm" disabled={changing === entry.id} onclick={() => void toggle(entry)}>{entry.enabled ? "Installed" : "Install"}</button>
        </div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .apps { display:flex; flex-direction:column; gap:14px; }
  .apps-heading { display:flex; justify-content:space-between; align-items:flex-start; gap:12px; }
  .apps-heading h2 { margin:0; font-size:18px; }
  .apps-heading .sub { margin:4px 0 0; }
  .apps-list { display:flex; flex-direction:column; gap:6px; }
  .app-row { display:flex; align-items:center; gap:10px; padding:10px; border:1px solid var(--border-subtle); background:var(--surface); }
  .app-icon { display:grid; place-items:center; width:32px; height:32px; color:var(--text-soft); background:var(--bg-active); overflow:hidden; }
  .app-icon img { width:100%; height:100%; object-fit:cover; }
  .app-copy { min-width:0; flex:1; display:flex; flex-direction:column; gap:2px; }
  .app-copy strong { font-size:13px; }
  .app-copy span { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; color:var(--text-muted); font-size:12px; }
  .app-copy small { color:var(--text-muted); font-size:11px; }
  .apps-skeleton { display:grid; gap:6px; }
  .apps-skeleton span { height:54px; background:var(--bg-active); animation:pulse 1.2s ease-in-out infinite alternate; }
  @keyframes pulse { to { opacity:.55; } }
</style>
