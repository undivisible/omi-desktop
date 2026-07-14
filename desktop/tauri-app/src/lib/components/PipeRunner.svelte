<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";

  let command = $state("");
  let output = $state("");
  let error = $state("");
  let running = $state(false);

  async function run() {
    const trimmed = command.trim();
    if (!trimmed) return;
    running = true;
    output = "";
    error = "";
    try {
      const parts = parseCommand(trimmed);
      const result: string = await invoke("run_shell_command", {
        program: parts[0],
        args: parts.slice(1),
      });
      output = result;
    } catch (e) {
      error = e instanceof Error ? e.message : String(e);
    } finally {
      running = false;
    }
  }

  function parseCommand(raw: string): string[] {
    const tokens: string[] = [];
    let current = "";
    let inSingle = false;
    let inDouble = false;
    for (const ch of raw) {
      if (inSingle) {
        if (ch === "'") { inSingle = false; } else { current += ch; }
      } else if (inDouble) {
        if (ch === '"') { inDouble = false; } else { current += ch; }
      } else if (ch === "'") {
        inSingle = true;
      } else if (ch === '"') {
        inDouble = true;
      } else if (ch === " " || ch === "\t") {
        if (current) { tokens.push(current); current = ""; }
      } else {
        current += ch;
      }
    }
    if (current) tokens.push(current);
    return tokens;
  }

  function onKeydown(e: KeyboardEvent) {
    if (e.key === "Enter" && (e.metaKey || e.ctrlKey)) {
      e.preventDefault();
      run();
    }
  }
</script>

<div class="pipe-runner">
  <div class="pipe-input-row">
    <textarea
      class="pipe-input"
      bind:value={command}
      onkeydown={onKeydown}
      placeholder="echo hello world"
      rows={3}
      disabled={running}
    ></textarea>
    <button
      type="button"
      class="pipe-run-btn"
      onclick={run}
      disabled={running || !command.trim()}
    >
      <MaterialIcon name={running ? "pending" : "play_arrow"} size={18} />
      {running ? "Running…" : "Run"}
    </button>
  </div>

  {#if error}
    <div class="pipe-output pipe-error">{error}</div>
  {/if}

  {#if output}
    <pre class="pipe-output">{output}</pre>
  {/if}
</div>

<style>
  .pipe-runner {
    display: flex;
    flex-direction: column;
    gap: 10px;
    width: 100%;
  }
  .pipe-input-row {
    display: flex;
    gap: 8px;
    align-items: flex-end;
  }
  .pipe-input {
    flex: 1;
    border: 1px solid var(--border-subtle);
    background: var(--bg-element);
    color: var(--text);
    font: 13px/1.5 var(--font-mono, "SF Mono", "Fira Code", monospace);
    padding: 10px 12px;
    border-radius: var(--radius-xl, 12px);
    resize: vertical;
    outline: none;
    transition: border-color var(--dur-fast, 120ms) var(--ease-soft, ease);
  }
  .pipe-input:focus {
    border-color: var(--border-focus, #666);
  }
  .pipe-input:disabled {
    opacity: 0.5;
  }
  .pipe-run-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    color: var(--text);
    font: inherit;
    font-size: 13px;
    font-weight: 500;
    padding: 8px 14px;
    border-radius: var(--radius-xl, 12px);
    cursor: pointer;
    white-space: nowrap;
    transition:
      background var(--dur-fast, 120ms) var(--ease-soft, ease),
      border-color var(--dur-fast, 120ms) var(--ease-soft, ease);
  }
  .pipe-run-btn:hover:not(:disabled) {
    background: var(--bg-element);
    border-color: var(--border-focus);
  }
  .pipe-run-btn:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .pipe-output {
    border: 1px solid var(--border-subtle);
    background: var(--bg-elevated);
    color: var(--text);
    font: 12px/1.5 var(--font-mono, "SF Mono", "Fira Code", monospace);
    padding: 10px 12px;
    border-radius: var(--radius-xl, 12px);
    white-space: pre-wrap;
    word-break: break-all;
    margin: 0;
    max-height: 320px;
    overflow: auto;
  }
  .pipe-error {
    color: #f87171;
    border-color: rgba(248, 113, 113, 0.3);
  }
</style>
