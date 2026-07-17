<script lang="ts">
  import { onDestroy, onMount } from "svelte";
  import maplibregl, { type Map, type Marker, type Popup } from "maplibre-gl";
  import "maplibre-gl/dist/maplibre-gl.css";
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import type { LocationMemory } from "$lib/tauri";

  let {
    memories = [],
    authToken = "",
    onMarkerClick,
  }: {
    memories: LocationMemory[];
    authToken?: string;
    onMarkerClick?: (memory: LocationMemory) => void;
  } = $props();

  let mapContainer: HTMLDivElement;
  let map: Map | null = null;
  let markers: Marker[] = [];
  let popups: Popup[] = [];
  let loading = $state(true);
  let error = $state("");

  let timeRangeStart = $state(0);
  let timeRangeEnd = $state(0);
  let timeRangeMin = $state(0);
  let timeRangeMax = $state(0);
  let timelineActive = $state(false);

  const filteredMemories = $derived.by(() => {
    if (!timelineActive || !memories.length) return memories;
    return memories.filter((m) => m.timestamp >= timeRangeStart && m.timestamp <= timeRangeEnd);
  });

  function formatTimestamp(ts: number): string {
    const d = new Date(ts);
    return d.toLocaleString(undefined, {
      month: "short",
      day: "numeric",
      hour: "2-digit",
      minute: "2-digit",
    });
  }

  function formatTimelineLabel(ts: number): string {
    const d = new Date(ts);
    return d.toLocaleDateString(undefined, { month: "short", day: "numeric" });
  }

  function clearMarkers() {
    for (const marker of markers) marker.remove();
    for (const popup of popups) popup.remove();
    markers = [];
    popups = [];
  }

  function addMarkersToMap() {
    if (!map) return;
    clearMarkers();
    for (const memory of filteredMemories) {
      const popup = new maplibregl.Popup({ offset: 25, closeButton: false }).setHTML(
        `<div style="font-size:12px;line-height:1.5;max-width:220px;">` +
          `<div style="font-weight:600;margin-bottom:2px;">${escapeHtml(memory.place_label || "Unknown place")}</div>` +
          `<div style="color:#888;">${formatTimestamp(memory.timestamp)}</div>` +
          (memory.place_category ? `<div style="color:#aaa;font-size:11px;margin-top:2px;">${escapeHtml(memory.place_category)}</div>` : "") +
          `</div>`,
      );
      popups.push(popup);
      const marker = new maplibregl.Marker({ color: "#3b82f6" })
        .setLngLat([memory.lng, memory.lat])
        .setPopup(popup)
        .addTo(map);
      marker.getElement().style.cursor = "pointer";
      marker.getElement().addEventListener("click", () => {
        onMarkerClick?.(memory);
      });
      markers.push(marker);
    }
  }

  function escapeHtml(s: string): string {
    return s
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;")
      .replace(/'/g, "&#039;");
  }

  function fitBounds() {
    if (!map || !filteredMemories.length) return;
    if (filteredMemories.length === 1) {
      const m = filteredMemories[0];
      map.flyTo({ center: [m.lng, m.lat], zoom: 13, duration: 600 });
      return;
    }
    const lngs = filteredMemories.map((m) => m.lng);
    const lats = filteredMemories.map((m) => m.lat);
    const bounds: [[number, number], [number, number]] = [
      [Math.min(...lngs) - 0.01, Math.min(...lats) - 0.01],
      [Math.max(...lngs) + 0.01, Math.max(...lats) + 0.01],
    ];
    map.fitBounds(bounds, { padding: 60, duration: 600 });
  }

  function initTimeline() {
    if (!memories.length) {
      timeRangeMin = 0;
      timeRangeMax = 0;
      timeRangeStart = 0;
      timeRangeEnd = 0;
      timelineActive = false;
      return;
    }
    const timestamps = memories.map((m) => m.timestamp);
    timeRangeMin = Math.min(...timestamps);
    timeRangeMax = Math.max(...timestamps);
    if (!timelineActive) {
      timeRangeStart = timeRangeMin;
      timeRangeEnd = timeRangeMax;
    }
  }

  onMount(() => {
    const maptilerKey = (import.meta.env.VITE_MAPTILER_KEY as string | undefined) || "";
    const styleUrl = maptilerKey
      ? `https://api.maptiler.com/maps/streets-v2/style.json?key=${maptilerKey}`
      : "https://demotiles.maplibre.org/style.json";

    try {
      map = new maplibregl.Map({
        container: mapContainer,
        style: styleUrl,
        center: [0, 20],
        zoom: 1.5,
        attributionControl: { compact: false },
      });

      map.addControl(new maplibregl.NavigationControl(), "top-right");

      map.on("load", () => {
        loading = false;
        initTimeline();
        addMarkersToMap();
        fitBounds();
      });

      map.on("error", (e) => {
        error = "Failed to load map tiles. Check your network connection.";
        loading = false;
      });
    } catch (e) {
      error = e instanceof Error ? e.message : "Could not initialize map.";
      loading = false;
    }
  });

  $effect(() => {
    void memories;
    if (map && !loading) {
      initTimeline();
      addMarkersToMap();
      fitBounds();
    }
  });

  $effect(() => {
    void filteredMemories;
    if (map && !loading) {
      addMarkersToMap();
      fitBounds();
    }
  });

  function onTimelineStart(e: Event) {
    const target = e.target as HTMLInputElement;
    timeRangeStart = Math.min(Number(target.value), timeRangeEnd);
  }

  function onTimelineEnd(e: Event) {
    const target = e.target as HTMLInputElement;
    timeRangeEnd = Math.max(Number(target.value), timeRangeStart);
  }

  function resetTimeline() {
    timeRangeStart = timeRangeMin;
    timeRangeEnd = timeRangeMax;
    timelineActive = false;
  }

  onDestroy(() => {
    clearMarkers();
    map?.remove();
    map = null;
  });
</script>

<div class="location-map-container">
  {#if loading}
    <div class="map-overlay">
      <MaterialIcon name="progress_activity" size={24} />
      <span>Loading map…</span>
    </div>
  {/if}

  {#if error}
    <div class="map-overlay map-error">
      <MaterialIcon name="error" size={24} />
      <span>{error}</span>
    </div>
  {/if}

  {#if !loading && !error && !memories.length}
    <div class="map-overlay">
      <MaterialIcon name="location_off" size={32} />
      <div class="empty-title">No location memories yet</div>
      <div class="empty-subtitle">Location-aware memories will appear on this map once captured.</div>
    </div>
  {/if}

  <div bind:this={mapContainer} class="map-canvas"></div>

  {#if memories.length > 0 && !loading && !error}
    <div class="timeline-panel">
      <div class="timeline-header">
        <div class="timeline-label">
          <MaterialIcon name="schedule" size={14} />
          <span>{formatTimelineLabel(timeRangeStart)} — {formatTimelineLabel(timeRangeEnd)}</span>
        </div>
        <div class="timeline-info">
          {filteredMemories.length} of {memories.length} memories
          {#if timelineActive}
            <button type="button" class="timeline-reset" onclick={resetTimeline}>Reset</button>
          {/if}
        </div>
      </div>
      <div class="timeline-sliders">
        <label>
          <span>From</span>
          <input
            type="range"
            min={timeRangeMin}
            max={timeRangeMax}
            step={(timeRangeMax - timeRangeMin) / 100 || 1}
            value={timeRangeStart}
            oninput={onTimelineStart}
            onchange={() => { timelineActive = true; }}
          />
        </label>
        <label>
          <span>To</span>
          <input
            type="range"
            min={timeRangeMin}
            max={timeRangeMax}
            step={(timeRangeMax - timeRangeMin) / 100 || 1}
            value={timeRangeEnd}
            oninput={onTimelineEnd}
            onchange={() => { timelineActive = true; }}
          />
        </label>
      </div>
    </div>
  {/if}
</div>

<style>
  .location-map-container {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: 0;
    overflow: hidden;
    border-radius: 12px;
    background: var(--bg-element);
  }

  .map-canvas {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }

  .map-overlay {
    position: absolute;
    inset: 0;
    z-index: 10;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    color: var(--text-muted);
    font-size: 13px;
    background: var(--bg);
    pointer-events: none;
  }

  .map-error {
    color: var(--text);
    background: var(--bg);
  }

  .empty-title {
    font-size: 16px;
    font-weight: 600;
    color: var(--text);
  }

  .empty-subtitle {
    font-size: 12px;
    color: var(--text-muted);
    max-width: 280px;
    text-align: center;
  }

  .timeline-panel {
    position: absolute;
    bottom: 12px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 20;
    width: min(520px, calc(100% - 24px));
    background: var(--bg-elevated);
    border: 1px solid var(--border-subtle);
    border-radius: 10px;
    padding: 10px 14px;
    box-shadow: 0 4px 16px rgba(0, 0, 0, 0.2);
  }

  .timeline-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 8px;
  }

  .timeline-label {
    display: flex;
    align-items: center;
    gap: 4px;
    font-size: 12px;
    color: var(--text);
    font-weight: 500;
  }

  .timeline-info {
    font-size: 11px;
    color: var(--text-muted);
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .timeline-reset {
    border: 0;
    background: transparent;
    color: var(--text-soft);
    font-size: 11px;
    cursor: pointer;
    text-decoration: underline;
    padding: 0;
  }

  .timeline-reset:hover {
    color: var(--text);
  }

  .timeline-sliders {
    display: flex;
    gap: 16px;
  }

  .timeline-sliders label {
    display: flex;
    flex-direction: column;
    gap: 2px;
    flex: 1;
  }

  .timeline-sliders label span {
    font-size: 10px;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .timeline-sliders input[type="range"] {
    width: 100%;
    height: 4px;
    -webkit-appearance: none;
    appearance: none;
    background: var(--bg-element);
    border-radius: 2px;
    outline: none;
  }

  .timeline-sliders input[type="range"]::-webkit-slider-thumb {
    -webkit-appearance: none;
    appearance: none;
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--text);
    cursor: pointer;
    border: 2px solid var(--bg-elevated);
  }

  .timeline-sliders input[type="range"]::-moz-range-thumb {
    width: 14px;
    height: 14px;
    border-radius: 50%;
    background: var(--text);
    cursor: pointer;
    border: 2px solid var(--bg-elevated);
  }
</style>
