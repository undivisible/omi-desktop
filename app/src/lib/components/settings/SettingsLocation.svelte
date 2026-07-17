<script lang="ts">
  import { onMount } from "svelte";
  import { Switch, Button } from "kumo-svelte";
  import { app, showToast } from "$lib/app.svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { getLocationConfig, setLocationConfig, type LocationConfig } from "$lib/tauri";

  let config = $state<LocationConfig>({ enabled: false, precise: false, captureMode: "significant" });
  let loading = $state(true);
  let saving = $state(false);

  onMount(async () => {
    try {
      config = await getLocationConfig();
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Could not load location settings");
    } finally {
      loading = false;
    }
  });

  async function save(next: LocationConfig) {
    saving = true;
    try {
      await setLocationConfig(next.enabled, next.precise, next.captureMode);
      config = next;
    } catch (e) {
      showToast(e instanceof Error ? e.message : "Could not save location settings");
    } finally {
      saving = false;
    }
  }

  function toggleEnabled(enabled: boolean) {
    void save({ ...config, enabled });
  }

  function togglePrecise(precise: boolean) {
    void save({ ...config, precise });
  }

  function setCaptureMode(captureMode: "significant" | "continuous") {
    void save({ ...config, captureMode });
  }

  function disableAll() {
    void save({ ...config, enabled: false, precise: false });
  }
</script>

<div class="settings-section">
  {#if loading}
    <div class="setting-row">
      <span class="sub">Loading location settings…</span>
    </div>
  {:else}
    <div class="setting-row">
      <span>Location capture</span>
      <Switch
        size="sm"
        checked={config.enabled}
        onCheckedChange={toggleEnabled}
        aria-label="Location capture enabled"
        disabled={saving}
      />
    </div>

    {#if config.enabled}
      <div class="setting-row">
        <span>Precise location</span>
        <Switch
          size="sm"
          checked={config.precise}
          onCheckedChange={togglePrecise}
          aria-label="Precise location"
          disabled={saving}
        />
      </div>
      <div class="setting-row sub-row">
        <span class="sub">
          When disabled, location is rounded to ~1 km precision for privacy.
        </span>
      </div>

      <div class="setting-row capture-mode-row">
        <span>Capture mode</span>
      </div>
      <div class="capture-mode-options">
        <label class="capture-mode-option" class:active={config.captureMode === "significant"}>
          <input
            type="radio"
            name="captureMode"
            value="significant"
            checked={config.captureMode === "significant"}
            onchange={() => setCaptureMode("significant")}
            disabled={saving}
          />
          <span class="capture-mode-label">Significant movements</span>
          <span class="capture-mode-desc">Records location only when you move a meaningful distance. Uses less battery.</span>
        </label>
        <label class="capture-mode-option" class:active={config.captureMode === "continuous"}>
          <input
            type="radio"
            name="captureMode"
            value="continuous"
            checked={config.captureMode === "continuous"}
            onchange={() => setCaptureMode("continuous")}
            disabled={saving}
          />
          <span class="capture-mode-label">Continuous</span>
          <span class="capture-mode-desc">Records location at regular intervals. Higher accuracy but more battery usage.</span>
        </label>
      </div>

      <div class="setting-row note-row">
        <MaterialIcon name="battery_saver" size={16} />
        <span class="sub">Significant movement mode uses less battery by only capturing location changes above a threshold.</span>
      </div>
    {/if}

    {#if config.enabled}
      <div class="setting-row danger-row">
        <Button type="button" size="sm" variant="outline" onclick={disableAll} disabled={saving}>
          <MaterialIcon name="location_off" size={14} />
          Disable all location capture
        </Button>
      </div>
    {/if}
  {/if}
</div>

<style>
  .capture-mode-row {
    margin-top: 16px;
    font-weight: 600;
  }

  .capture-mode-options {
    display: flex;
    flex-direction: column;
    gap: 8px;
    margin: 8px 0 12px;
  }

  .capture-mode-option {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 10px 12px;
    border: 1px solid var(--border-subtle);
    border-radius: 8px;
    cursor: pointer;
    transition: border-color 0.15s ease, background 0.15s ease;
  }

  .capture-mode-option:hover {
    border-color: var(--border-focus);
  }

  .capture-mode-option.active {
    border-color: var(--text);
    background: var(--bg-active);
  }

  .capture-mode-option input[type="radio"] {
    position: absolute;
    opacity: 0;
    width: 0;
    height: 0;
  }

  .capture-mode-label {
    font-size: 13px;
    font-weight: 500;
    color: var(--text);
  }

  .capture-mode-desc {
    font-size: 11px;
    color: var(--text-muted);
    line-height: 1.4;
  }

  .sub-row {
    padding-top: 0;
    margin-top: -4px;
  }

  .note-row {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    margin-top: 8px;
    color: var(--text-muted);
  }

  .note-row .sub {
    line-height: 1.5;
  }

  .danger-row {
    margin-top: 16px;
    border-top: 1px solid var(--border-subtle);
    padding-top: 16px;
  }
</style>
