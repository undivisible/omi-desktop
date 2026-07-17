<script lang="ts">
  import { onMount } from "svelte";
  import { Select, Switch } from "kumo-svelte";
  import { app, activeThread, showToast } from "$lib/app.svelte";
  import {
    saveSettings,
    startBrowserExtensionRelay,
    stopBrowserExtensionRelay,
    browserExtensionRelayStatus,
    computerUseDoctor,
    computerUseScreenshot,
    rotaryPrompt,
    rotaryTools,
  } from "$lib/tauri";

  let relayRunning = $state(false);
  let relayLoading = $state(false);
  let doctorLoading = $state(false);
  let screenshotLoading = $state(false);
  let promptLoading = $state(false);
  let promptResult = $state<string>("");
  let sessionNameDraft = $state("");
  let skillNameDraft = $state("");
  let subagentTaskDraft = $state("");
  let toolsResult = $state<unknown>(null);

  const thread = $derived(activeThread());
  const apiKey = $derived(app.settings.apiKey || "");
  const model = $derived(app.settings.chatModel || "gpt-4o-mini");

  const engineOptions = [
    { value: "direct", label: "Direct (BYOK)" },
    { value: "rotary", label: "Rotary (rx4 agent loop)" },
  ];

  const scopeOptions = [
    { value: "coding", label: "coding" },
    { value: "computer-use", label: "computer-use" },
    { value: "research", label: "research" },
    { value: "general", label: "general" },
  ];

  const displayedTools = $derived.by(() => {
    const v = toolsResult;
    if (Array.isArray(v)) return v.map((t) => (typeof t === "string" ? t : JSON.stringify(t)));
    if (typeof v === "string") return [v];
    return [];
  });

  onMount(() => {
    void refreshRelay();
    void loadTools();
  });

  function debouncedSave() {
    if (typeof window !== "undefined" && (window as any).__settingsTimer) {
      clearTimeout((window as any).__settingsTimer);
    }
    (window as any).__settingsTimer = setTimeout(() => saveSettings(app.settings), 300);
  }

  async function refreshRelay() {
    try {
      relayRunning = await browserExtensionRelayStatus();
    } catch {
      relayRunning = false;
    }
  }

  async function startRelay() {
    relayLoading = true;
    try {
      await startBrowserExtensionRelay();
      relayRunning = true;
      showToast("Browser extension relay started");
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Relay start failed");
    } finally {
      relayLoading = false;
    }
  }

  async function stopRelay() {
    relayLoading = true;
    try {
      await stopBrowserExtensionRelay();
      relayRunning = false;
      showToast("Browser extension relay stopped");
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Relay stop failed");
    } finally {
      relayLoading = false;
    }
  }

  async function runDoctor() {
    doctorLoading = true;
    try {
      const result = await computerUseDoctor();
      promptResult = JSON.stringify(result, null, 2);
    } catch (e) {
      promptResult = e instanceof Error ? e.message : "Doctor failed";
    } finally {
      doctorLoading = false;
    }
  }

  async function takeScreenshot() {
    screenshotLoading = true;
    try {
      const result = await computerUseScreenshot("screen");
      showToast(`Screenshot saved: ${result.path}`);
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Screenshot failed");
    } finally {
      screenshotLoading = false;
    }
  }

  async function loadTools() {
    try {
      toolsResult = await rotaryTools();
    } catch {
      toolsResult = null;
    }
  }

  async function callRotary(prompt: string) {
    promptLoading = true;
    try {
      promptResult = await rotaryPrompt(apiKey, model, prompt);
    } catch (e) {
      promptResult = e instanceof Error ? e.message : "Rotary call failed";
      showToast(promptResult);
    } finally {
      promptLoading = false;
    }
  }

  async function saveSession() {
    const name = sessionNameDraft.trim() || "default";
    const threadId = thread?.id || "current";
    await callRotary(`Save rotary session "${name}" for thread ${threadId}. Persist any state needed to resume this session later.`);
  }

  async function loadSession() {
    const name = sessionNameDraft.trim() || "default";
    const threadId = thread?.id || "current";
    await callRotary(`Load rotary session "${name}" for thread ${threadId}. Restore the previously saved agent state.`);
  }

  async function addSkill() {
    const name = skillNameDraft.trim();
    if (!name) return;
    await callRotary(`Add skill: ${name}. Make this skill available as a tool in the rotary agent loop.`);
    skillNameDraft = "";
  }

  async function spawnSubagent() {
    const task = subagentTaskDraft.trim();
    if (!task) return;
    await callRotary(`Spawn subagent with the following task: ${task}`);
    subagentTaskDraft = "";
  }
</script>

<div class="settings-section">
  <h2 class="h3">Agent Tools</h2>

  <div class="setting-row">
    <span>Agent engine</span>
    <Select
      size="sm"
      value={app.settings.engine || "direct"}
      options={engineOptions}
      onValueChange={(engine) => {
        app.settings.engine = String(engine) as "direct" | "rotary";
        debouncedSave();
      }}
      aria-label="Agent engine"
    />
  </div>

  <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:4px">
    <div class="setting-row" style="width:100%">
      <span>
        Computer use
        <span class="text-[11px] text-[var(--text-muted)]">
          · rs_peekaboo tools
        </span>
      </span>
      <Switch
        size="sm"
        checked={app.settings.computerUseEnabled ?? false}
        onCheckedChange={(computerUseEnabled) => {
          app.settings.computerUseEnabled = computerUseEnabled;
          debouncedSave();
        }}
        aria-label="Computer use"
      />
    </div>
    {#if app.settings.computerUseEnabled}
      <div class="agent-actions">
        <button type="button" class="ghost sm" onclick={() => void runDoctor()} disabled={doctorLoading}>
          {doctorLoading ? "…" : "Doctor"}
        </button>
        <button type="button" class="ghost sm" onclick={() => void takeScreenshot()} disabled={screenshotLoading}>
          {screenshotLoading ? "…" : "Screenshot"}
        </button>
      </div>
    {/if}
  </div>

  <div class="setting-row">
    <span>
      MCP relay
      <span class="text-[11px] text-[var(--text-muted)]">
        {relayRunning ? "· running" : "· not running"}
      </span>
    </span>
    <div class="agent-actions">
      <button type="button" class="ghost sm" onclick={() => void startRelay()} disabled={relayLoading || relayRunning}>
        Start
      </button>
      <button type="button" class="ghost sm" onclick={() => void stopRelay()} disabled={relayLoading || !relayRunning}>
        Stop
      </button>
    </div>
  </div>

  {#if app.settings.engine === "rotary"}
    <div class="setting-divider"></div>

    <div class="setting-row">
      <span>
        Scope
        <span class="text-[11px] text-[var(--text-muted)]">
          · active rotary scope
        </span>
      </span>
      <Select
        size="sm"
        value={app.settings.rotaryScope || "coding"}
        options={scopeOptions}
        onValueChange={(scope) => {
          app.settings.rotaryScope = String(scope);
          debouncedSave();
        }}
        aria-label="Rotary scope"
      />
    </div>

    <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
      <span>Session management</span>
      <p class="sub">Thread: {thread?.title || "No active thread"}</p>
      <div style="display:flex;gap:8px;width:100%">
        <input
          type="text"
          class="setting-input"
          style="flex:1"
          placeholder="Session name"
          bind:value={sessionNameDraft}
          disabled={!thread}
        />
        <button type="button" class="ghost sm" onclick={() => void saveSession()} disabled={promptLoading || !thread}>
          {promptLoading ? "…" : "Save"}
        </button>
        <button type="button" class="ghost sm" onclick={() => void loadSession()} disabled={promptLoading || !thread}>
          {promptLoading ? "…" : "Load"}
        </button>
      </div>
    </div>

    <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
      <span>Skill management</span>
      <div class="tool-list">
        {#each displayedTools as tool (tool)}
          <span class="tool-chip">{tool}</span>
        {:else}
          <span class="sub">No skill data available.</span>
        {/each}
      </div>
      <div style="display:flex;gap:8px;width:100%">
        <input
          type="text"
          class="setting-input"
          style="flex:1"
          placeholder="Skill name"
          bind:value={skillNameDraft}
        />
        <button type="button" class="ghost sm" onclick={() => void addSkill()} disabled={promptLoading}>
          {promptLoading ? "…" : "Add skill"}
        </button>
      </div>
    </div>

    <div class="setting-row" style="align-items:flex-start;flex-direction:column;gap:8px">
      <span>Subagent deployment</span>
      <div style="display:flex;gap:8px;width:100%">
        <input
          type="text"
          class="setting-input"
          style="flex:1"
          placeholder="Task for the subagent"
          bind:value={subagentTaskDraft}
        />
        <button type="button" class="ghost sm" onclick={() => void spawnSubagent()} disabled={promptLoading}>
          {promptLoading ? "…" : "Spawn subagent"}
        </button>
      </div>
    </div>
  {/if}

  {#if promptResult}
    <pre class="agent-output">{promptResult}</pre>
  {/if}
</div>

<style>
  .setting-divider {
    height: 1px;
    background: var(--border-subtle);
    margin: 12px 0;
  }
  .agent-actions {
    display: flex;
    gap: 8px;
  }
  .tool-list {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .tool-chip {
    font-size: 12px;
    padding: 4px 8px;
    border-radius: 6px;
    background: var(--bg-active);
    color: var(--text-soft);
  }
  .agent-output {
    font-size: 11px;
    line-height: 1.4;
    max-height: 220px;
    overflow: auto;
    background: var(--bg-active);
    border-radius: 4px;
    padding: 8px;
    white-space: pre-wrap;
    word-break: break-word;
  }
</style>
