<script lang="ts">
  import { listProjectItems, getProjectChatSources, type ProjectChatSource } from "$lib/project-chat";
  import { setProjectItemContextMode } from "$lib/tauri";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";

  interface Props {
    projectId: string;
    query?: string;
    onSourceClick?: (source: ProjectChatSource) => void;
  }

  let { projectId, query = "", onSourceClick }: Props = $props();

  let sources = $state<ProjectChatSource[]>([]);
  let loading = $state(false);
  let error = $state<string | null>(null);

  function iconFor(sourceType: string): string {
    switch (sourceType) {
      case "project":
        return "folder";
      case "file":
        return "attach_file";
      case "conversation":
        return "chat";
      case "note":
      default:
        return "description";
    }
  }

  async function load(currentId: string, currentQuery: string) {
    if (!currentId) return;
    loading = true;
    error = null;
    try {
      const trimmed = currentQuery.trim();
      sources = trimmed
        ? await getProjectChatSources(currentId, trimmed)
        : await listProjectItems(currentId);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      loading = false;
    }
  }

  async function setMode(id: string, mode: ProjectChatSource["context_mode"]) {
    try {
      await setProjectItemContextMode(id, mode);
      await load(projectId, query);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    }
  }

  $effect(() => {
    void load(projectId, query);
  });
</script>

<div class="sources-panel">
  {#if loading && sources.length === 0}
    <div class="sources-empty">Loading sources…</div>
  {:else if error}
    <div class="sources-error">{error}</div>
  {:else if sources.length === 0}
    <div class="sources-empty">No sources for this project.</div>
  {:else}
    <ul class="sources-list" role="list">
      {#each sources as source (source.id)}
        <li class="source-row" class:used={source.used}>
          <button
            type="button"
            class="source-main"
            disabled={!onSourceClick}
            onclick={() => onSourceClick?.(source)}
          >
            <span class="source-icon">
              <MaterialIcon name={iconFor(source.source_type)} size={16} />
            </span>
            <div class="source-body">
              <div class="source-header">
                <span class="source-title">{source.title}</span>
                <span class="source-type-pill">{source.source_type}</span>
                <span class="context-badge {source.context_mode}">{source.context_mode}</span>
              </div>
              <div class="source-snippet">
                {source.content.slice(0, 140).trim()}{source.content.length > 140 ? "…" : ""}
              </div>
            </div>
          </button>
          <select
            class="source-mode"
            value={source.context_mode}
            disabled={source.source_type === "project"}
            onchange={(event) =>
              void setMode(
                source.id,
                (event.currentTarget as HTMLSelectElement).value as ProjectChatSource["context_mode"],
              )}
            aria-label={`Context mode for ${source.title}`}
          >
            <option value="automatic">Automatic</option>
            <option value="always">Always include</option>
            <option value="exclude">Exclude</option>
          </select>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .sources-panel {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px;
    color: var(--text);
    font-size: 12px;
  }

  .sources-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .source-row {
    display: flex;
    align-items: center;
    gap: 8px;
    border-radius: 8px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    padding: 8px;
    transition: background 0.1s ease;
  }

  .source-row.used {
    background: var(--bg-active);
    border-left: 2px solid var(--text-muted);
  }

  .source-main {
    flex: 1;
    display: flex;
    align-items: flex-start;
    gap: 8px;
    text-align: left;
    background: transparent;
    border: 0;
    color: inherit;
    cursor: pointer;
    padding: 0;
    margin: 0;
    min-width: 0;
  }

  .source-main:disabled {
    cursor: default;
  }

  .source-icon {
    flex-shrink: 0;
    color: var(--text-muted);
    margin-top: 2px;
  }

  .source-body {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .source-header {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }

  .source-title {
    font-weight: 500;
    color: var(--text);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 100%;
  }

  .source-type-pill,
  .context-badge {
    flex-shrink: 0;
    border-radius: 999px;
    padding: 1px 6px;
    font-size: 10px;
    text-transform: uppercase;
    letter-spacing: 0.02em;
  }

  .source-type-pill {
    background: var(--bg-active);
    color: var(--text-muted);
  }

  .context-badge {
    background: var(--border-subtle);
    color: var(--text-muted);
  }

  .context-badge.always {
    background: rgba(34, 197, 94, 0.18);
    color: rgb(34, 197, 94);
  }

  .context-badge.exclude {
    background: rgba(239, 68, 68, 0.15);
    color: rgb(239, 68, 68);
  }

  .source-snippet {
    color: var(--text-muted);
    line-height: 1.35;
    display: -webkit-box;
    line-clamp: 2;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }

  .source-mode {
    flex-shrink: 0;
    background: var(--bg-active);
    color: var(--text);
    border: 1px solid var(--border-subtle);
    border-radius: 6px;
    padding: 2px 4px;
    font-size: 11px;
    cursor: pointer;
  }

  .source-mode:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .sources-empty,
  .sources-error {
    padding: 12px;
    text-align: center;
    color: var(--text-muted);
  }

  .sources-error {
    color: rgb(239, 68, 68);
  }
</style>
