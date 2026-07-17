<script lang="ts">
  import { Select } from "kumo-svelte";
  import { invoke } from "@tauri-apps/api/core";
  // ponytail: diagnostic command name unique to avoid Tauri macro collisions
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { bleConnect, bleDisconnect, bleGetState, bleListDevices, bleReadCharacteristic, bleStartScan, bleStopScan, isRecording, startCapture, stopCapture, type BleScanState, type BtDevice } from "$lib/tauri";

  let info = $state<any>(null);
  let loading = $state(true);
  let recording = $state(false);
  let bluetooth = $state<BleScanState | null>(null);
  let devices = $state<BtDevice[]>([]);
  let characteristicDeviceId = $state("");
  let serviceUuid = $state("");
  let characteristicUuid = $state("");
  let characteristicResult = $state("");

  async function load() {
    loading = true;
    try {
      info = await invoke("collect_diag_cmd");
    } catch {}
    loading = false;
  }

  function copy() {
    if (!info) return;
    const text = [
      `App: Omi Desktop v${info.app_version}`,
      `OS: ${info.os_version}`,
      `CPU: ${info.cpu_model}`,
      `Memory: ${info.memory_used_mb} MB / ${info.memory_total_mb} MB`,
      `Disk free: ${info.disk_free_mb} MB`,
      `Uptime: ${info.uptime_hours.toFixed(1)} hours`,
      `DB size: ${info.db_size_kb} KB`,
    ].join("\n");
    navigator.clipboard.writeText(text);
  }

  async function refreshCapture() { recording = await isRecording(); }
  async function toggleCapture() { if (recording) await stopCapture(); else await startCapture(); await refreshCapture(); }
  async function refreshBluetooth() { bluetooth = await bleGetState(); devices = await bleListDevices(); if (!devices.some((device) => device.id === characteristicDeviceId)) characteristicDeviceId = devices[0]?.id || ""; }
  async function toggleBluetooth() { if (bluetooth?.is_scanning) await bleStopScan(); else await bleStartScan(); await refreshBluetooth(); }
  async function toggleDevice(device: BtDevice) { if (device.connected) await bleDisconnect(device.id); else await bleConnect(device.id); await refreshBluetooth(); }
  async function readCharacteristic() {
    if (!characteristicDeviceId || !serviceUuid.trim() || !characteristicUuid.trim()) return;
    const result = await bleReadCharacteristic(characteristicDeviceId, serviceUuid.trim(), characteristicUuid.trim());
    characteristicResult = result.error || result.data || "No value returned";
  }

  $effect(() => { void load(); void refreshCapture(); void refreshBluetooth(); });
</script>

<div class="settings-section">
  <p class="sub">System information for debugging.</p>

  {#if loading}
    <div class="diagnostics-skeleton" aria-label="Loading diagnostics" aria-busy="true"><span></span><span></span><span></span><span></span></div>
  {:else if info}
    <div class="diag-grid">
      <div class="diag-row"><span>App version</span><span class="mono">{info.app_version}</span></div>
      <div class="diag-row"><span>OS</span><span>{info.os_version}</span></div>
      <div class="diag-row"><span>CPU</span><span class="mono">{info.cpu_model}</span></div>
      <div class="diag-row"><span>Memory</span>
        <div class="mem-bar-wrap">
          <div class="mem-bar" style="width:{(info.memory_used_mb / Math.max(info.memory_total_mb, 1) * 100).toFixed(1)}%"></div>
          <span class="mono">{info.memory_used_mb} MB / {info.memory_total_mb} MB</span>
        </div>
      </div>
      <div class="diag-row"><span>Disk free</span><span class="mono">{info.disk_free_mb} MB</span></div>
      <div class="diag-row"><span>Uptime</span><span>{info.uptime_hours.toFixed(1)} hours</span></div>
      <div class="diag-row"><span>DB size</span><span class="mono">{info.db_size_kb} KB</span></div>
    </div>
    <div style="display:flex;gap:8px;margin-top:12px">
      <button type="button" class="ghost sm" onclick={load}><MaterialIcon name="refresh" size={14} /> Refresh</button>
      <button type="button" class="ghost sm" onclick={copy}><MaterialIcon name="content_copy" size={14} /> Copy</button>
    </div>
  {:else}
    <p class="sub">Could not load diagnostics.</p>
  {/if}

  <div class="capture-row">
    <span>Capture</span><span class="sub">{recording ? "Recording" : "Idle"}</span>
    <button type="button" class="ghost sm" onclick={() => void toggleCapture()}>{recording ? "Stop" : "Start"}</button>
  </div>
  <div class="capture-row">
    <span>Bluetooth</span><span class="sub">{bluetooth?.bluetooth_state || "Unavailable"}</span>
    <button type="button" class="ghost sm" onclick={() => void toggleBluetooth()}>{bluetooth?.is_scanning ? "Stop scan" : "Scan"}</button>
  </div>
  {#each devices as device (device.id)}
    <div class="capture-row device-row">
      <span>{device.name}</span><span class="sub">{device.connected ? "Connected" : `${device.rssi} dBm`}</span>
      <button type="button" class="ghost sm" onclick={() => void toggleDevice(device)}>{device.connected ? "Disconnect" : "Connect"}</button>
    </div>
  {/each}
  {#if devices.length}
    <form class="characteristic-form" onsubmit={(event) => { event.preventDefault(); void readCharacteristic(); }}>
      <Select size="sm" bind:value={characteristicDeviceId} options={devices.map((device) => ({ value: device.id, label: device.name }))} aria-label="Bluetooth device" />
      <input bind:value={serviceUuid} placeholder="Service UUID" aria-label="Service UUID" />
      <input bind:value={characteristicUuid} placeholder="Characteristic UUID" aria-label="Characteristic UUID" />
      <button type="submit" class="ghost sm">Read</button>
    </form>
    {#if characteristicResult}<p class="sub characteristic-result">{characteristicResult}</p>{/if}
  {/if}
</div>

<style>
  .diag-grid { display:flex; flex-direction:column; gap:8px; }
  .diag-row { display:flex; justify-content:space-between; align-items:center; font-size:13px; padding:4px 0; border-bottom:1px solid var(--border); }
  .mono { font-family:monospace; font-size:12px; color:var(--text-muted); max-width:60%; overflow:hidden; text-overflow:ellipsis; }
  .mem-bar-wrap { display:flex; align-items:center; gap:8px; flex:1; max-width:200px; }
  .mem-bar { height:6px; background:var(--accent); border-radius:3px; min-width:4px; }
  .capture-row { display:flex; align-items:center; gap:8px; padding-top:10px; border-top:1px solid var(--border); margin-top:10px; font-size:13px; }
  .capture-row .sub { margin-right:auto; }
  .device-row { margin-top:0; border-top:0; padding-top:6px; }
  .characteristic-form { display:grid; grid-template-columns:minmax(90px,1fr) minmax(90px,1fr) minmax(90px,1fr) auto; gap:6px; margin-top:8px; }
  .characteristic-form input { min-width:0; border:1px solid var(--border); border-radius:4px; background:var(--bg-element); color:var(--text); padding:5px 7px; font:inherit; font-size:11px; }
  .characteristic-result { margin:5px 0 0; overflow-wrap:anywhere; }
  .diagnostics-skeleton { display:grid; gap:8px; }
  .diagnostics-skeleton span { height:28px; border-radius:4px; background:var(--bg-element); animation:pulse 1.2s ease-in-out infinite alternate; }
  @keyframes pulse { from { opacity:.55; } to { opacity:1; } }
</style>
