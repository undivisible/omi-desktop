<script lang="ts">
  import { webSearch, type SearchResult } from "$lib/tauri";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";

  let query = $state("");
  let results = $state<SearchResult[]>([]);
  let loading = $state(false);
  let error = $state("");
  let lastQuery = $state("");

  async function search() {
    const q = query.trim();
    if (!q) return;
    loading = true;
    error = "";
    results = [];
    try {
      results = await webSearch(q);
      lastQuery = q;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      loading = false;
    }
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === "Enter") {
      e.preventDefault();
      void search();
    }
  }
</script>

<div class="web-research">
  <div class="search-bar">
    <MaterialIcon name="search" size={16} />
    <input
      type="text"
      bind:value={query}
      onkeydown={onKeydown}
      placeholder="Search the web…"
      disabled={loading}
      aria-label="Search the web"
    />
    <button
      type="button"
      onclick={() => void search()}
      disabled={loading || !query.trim()}
      aria-label="Search"
    >
      <MaterialIcon name={loading ? "hourglass_empty" : "arrow_forward"} size={16} />
    </button>
  </div>

  {#if loading}
    <div class="status">Searching…</div>
  {/if}

  {#if error}
    <div class="status error">{error}</div>
  {/if}

  {#if lastQuery && !loading && !error}
    <div class="result-count">{results.length} result{results.length !== 1 ? "s" : ""} for “{lastQuery}”</div>
  {/if}

  <div class="results">
    {#each results as result, i (result.url + i)}
      <a class="card" href={result.url} target="_blank" rel="noopener noreferrer">
        <div class="card-title">{result.title}</div>
        <div class="card-snippet">{result.snippet}</div>
        <div class="card-url">{result.url}</div>
      </a>
    {/each}
  </div>
</div>

<style>
  .web-research {
    display: flex;
    flex-direction: column;
    height: 100%;
    min-height: 0;
    gap: 12px;
    padding: 12px 8px;
  }
  .search-bar {
    display: flex;
    align-items: center;
    gap: 8px;
    border: 1px solid var(--border-subtle);
    border-radius: 10px;
    background: var(--bg-elevated);
    padding: 6px 10px;
    transition: border-color var(--dur-med) var(--ease-soft), box-shadow var(--dur-med) var(--ease-soft);
  }
  .search-bar:focus-within {
    border-color: var(--border-focus);
  }
  .search-bar :global(.material-icon) {
    color: var(--text-muted);
    flex-shrink: 0;
  }
  input {
    flex: 1;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: 14px;
    min-width: 0;
  }
  input::placeholder {
    color: var(--text-muted);
  }
  input:disabled {
    opacity: 0.5;
  }
  button {
    width: 28px;
    height: 28px;
    border: 0;
    border-radius: 6px;
    display: grid;
    place-items: center;
    background: var(--text);
    color: var(--bg);
    cursor: pointer;
    flex-shrink: 0;
    transition: opacity var(--dur-fast);
  }
  button:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }
  button:hover:not(:disabled) {
    opacity: 0.9;
  }
  .status {
    font-size: 13px;
    color: var(--text-muted);
    padding: 0 4px;
  }
  .status.error {
    color: var(--danger);
  }
  .result-count {
    font-size: 12px;
    color: var(--text-muted);
    padding: 0 4px;
  }
  .results {
    flex: 1;
    min-height: 0;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .card {
    display: block;
    padding: 12px 14px;
    border: 1px solid var(--border-subtle);
    border-radius: 10px;
    background: var(--bg-element);
    text-decoration: none;
    transition: background var(--dur-fast), border-color var(--dur-fast);
  }
  .card:hover {
    background: var(--bg-active);
    border-color: var(--border-focus);
  }
  .card-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--text);
    margin-bottom: 4px;
    line-height: 1.3;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .card-snippet {
    font-size: 13px;
    color: var(--text-muted);
    line-height: 1.45;
    margin-bottom: 6px;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .card-url {
    font-size: 11px;
    color: var(--text-muted);
    opacity: 0.7;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
