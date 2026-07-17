# ProjectSourcesPanel integration notes

These are the minimal wiring changes needed to compile and use the new project-chat source panel. Apply them to the existing files listed below.

## Rust module wiring

1. `src-tauri/src/memory/mod.rs` — add the new submodule after the other `pub mod` lines:

```rust
pub mod project_chat;
```

2. `src-tauri/src/lib.rs` — import the two new commands near the existing `use memory::{...}` block:

```rust
use memory::project_chat::{project_chat_sources, project_items_all};
```

3. `src-tauri/src/lib.rs` — register them in the `.invoke_handler` list. Suggested placement near the existing project commands:

```rust
            set_project_item_context_mode,
            project_chat_sources,
            project_items_all,
            link_project_chat,
```

## TypeScript wiring

`src/lib/project-chat.ts` is already created and exports `ProjectChatSource`, `ProjectChatSourcesRequest`, `getProjectChatSources`, and `listProjectItems`.

To keep the existing `$lib/tauri` barrel consistent, add the following near `setProjectItemContextMode`:

```ts
export type ProjectChatSource = {
  id: string;
  title: string;
  source_type: string;
  content: string;
  context_mode: "automatic" | "always" | "exclude";
  used: boolean;
};

export async function listProjectItems(projectId: string): Promise<ProjectChatSource[]> {
  return invoke<ProjectChatSource[]>("project_items_all", { projectId });
}

export async function getProjectChatSources(
  projectId: string,
  query?: string,
  limit?: number,
): Promise<ProjectChatSource[]> {
  return invoke<ProjectChatSource[]>("project_chat_sources", { projectId, query, limit });
}
```

## Usage

Import the panel in a parent component:

```svelte
<script>
  import ProjectSourcesPanel from "$lib/components/ProjectSourcesPanel.svelte";
</script>
```

### In `Chat.svelte` (query-aware)

Show sources for the active project, using the current draft as the relevance query:

```svelte
{#if app.activeProjectId}
  <ProjectSourcesPanel
    projectId={app.activeProjectId}
    query={draft}
    onSourceClick={(source) => {
      draft = draft ? `${draft} [${source.title}]` : source.title;
    }}
  />
{/if}
```

### In `Workspace.svelte` (project detail)

Show all project sources and let users change context modes:

```svelte
{#if activeProject}
  <ProjectSourcesPanel
    projectId={activeProject.id}
    onSourceClick={(source) => {
      /* open source detail / preview */
    }}
  />
{/if}
```
