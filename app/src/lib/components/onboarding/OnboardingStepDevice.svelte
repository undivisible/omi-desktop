<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import { bleConnect, bleListDevices, bleSetupWifiSync, bleStartScan, bleStopScan, type BtDevice } from "$lib/tauri";

  let { next }: { next?: () => void } = $props();
  let devices = $state<BtDevice[]>([]);
  let scanning = $state(false);
  let error = $state("");
  let connecting = $state("");
  let ssid = $state("");
  let password = $state("");
  let wifiBusy = $state(false);
  let wifiMessage = $state("");
  let poll: number | undefined;

  async function refresh() { devices = await bleListDevices(); }
  async function scan() {
    error = "";
    try { await bleStartScan(); scanning = true; await refresh(); }
    catch (value) { error = value instanceof Error ? value.message : "Bluetooth scan failed"; }
  }
  async function connect(device: BtDevice) {
    connecting = device.id;
    try { await bleConnect(device.id); await refresh(); }
    catch (value) { error = value instanceof Error ? value.message : "Connection failed"; }
    finally { connecting = ""; }
  }
  const omiDevice = $derived(devices.find((device) => device.connected && device.type === "omi"));
  async function setupWifi() {
    if (!omiDevice || wifiBusy) return;
    wifiBusy = true;
    wifiMessage = "";
    try {
      const result = await bleSetupWifiSync(omiDevice.id, ssid.trim(), password);
      wifiMessage = result.success ? "Wi-Fi configured on your Omi." : result.errorMessage || "Wi-Fi setup failed.";
      if (result.success) password = "";
    } catch (value) {
      wifiMessage = value instanceof Error ? value.message : "Wi-Fi setup failed.";
    } finally {
      wifiBusy = false;
    }
  }
  onMount(() => {
    void scan();
    poll = window.setInterval(() => { if (scanning) void refresh(); }, 1000);
  });
  onDestroy(() => { if (poll) clearInterval(poll); if (scanning) void bleStopScan(); });
</script>

<div class="onboarding-step">
  <MaterialIcon name="bluetooth_searching" size={42} />
  <h1>Pair your device</h1>
  <p>{next ? "Keep your Omi nearby. You can also pair it later in Settings." : "Keep your Omi nearby and scan to pair it."}</p>
  <button type="button" class="primary" onclick={() => void scan()} aria-label={scanning ? "Scanning for devices" : undefined}>{scanning ? "Scanning for devices…" : "Scan for devices"}</button>
  {#if error}<p class="error">{error}</p>{/if}
  {#each devices as device (device.id)}
    <div class="device"><span>{device.name} <small>{device.type}</small></span><button type="button" class="ghost" onclick={() => void connect(device)} disabled={device.connected || connecting === device.id} aria-label={connecting === device.id ? `Connecting to ${device.name}` : undefined}>{#if device.connected}Connected{:else if connecting === device.id}<span class="block h-4 w-16 animate-pulse rounded bg-white/10" aria-busy="true"></span>{:else}Connect{/if}</button></div>
  {/each}
  {#if omiDevice}
    <form class="wifi" onsubmit={(event) => { event.preventDefault(); void setupWifi(); }}>
      <strong>Set up Wi-Fi sync</strong>
      <p>Your network details are sent directly to the connected Omi and are not saved in this app.</p>
      <input bind:value={ssid} autocomplete="off" placeholder="Wi-Fi network" aria-label="Wi-Fi network" />
      <input bind:value={password} type="password" autocomplete="new-password" placeholder="Wi-Fi password" aria-label="Wi-Fi password" />
      <button type="submit" class="primary" disabled={wifiBusy || !ssid.trim() || !password} aria-label={wifiBusy ? "Configuring Wi-Fi" : undefined}>{#if wifiBusy}<span class="block h-4 w-24 animate-pulse rounded bg-black/20" aria-busy="true"></span>{:else}Configure Wi-Fi{/if}</button>
      {#if wifiMessage}<p class="wifi-message">{wifiMessage}</p>{/if}
    </form>
  {/if}
  {#if next}<button type="button" class="skip" onclick={next}>Skip for now</button>{/if}
</div>

<style>
  .onboarding-step{box-sizing:border-box;display:flex;flex:1;flex-direction:column;align-items:center;justify-content:center;width:min(100%,420px);min-height:100%;margin:auto;text-align:center}.onboarding-step :global(svg){color:var(--text)}p{color:var(--text-muted)}.primary,.ghost,.skip{font:inherit;cursor:pointer}.primary{margin:16px;padding:10px 18px;border:0;border-radius:10px;background:#fff;color:#000}.device{display:flex;justify-content:space-between;align-items:center;width:100%;padding:10px;border-top:1px solid var(--border)}small,.error{color:var(--text-muted)}.error{color:#ff8c8c}.ghost,.skip{border:0;background:transparent;color:var(--text-muted);padding:8px}.skip{margin-top:12px}.wifi{display:flex;flex-direction:column;align-items:stretch;gap:8px;width:100%;margin-top:16px;padding:16px;border:1px solid var(--border);border-radius:12px;text-align:left}.wifi p{margin:0;font-size:12px}.wifi input{border:1px solid var(--border);border-radius:8px;background:var(--bg-element);color:var(--text);padding:9px;font:inherit}.wifi .primary{align-self:flex-start;margin:4px 0 0}.wifi-message{color:var(--text)!important}
</style>
