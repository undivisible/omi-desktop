<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import {
    captureRewindFrame,
    getRewindStats,
    getRewindFrame,
    getRewindAudio,
    getTranscriptions,
    getTimeline,
    listRewindSessions,
    searchTimeline,
    type RewindSession,
    type RewindStats,
    type TimelineSegment,
    type TranscriptionEntry,
  } from "$lib/tauri";
  import { onMount } from "svelte";
  import { app, showToast } from "$lib/app.svelte";
  import RewindFilmstrip from "$lib/components/RewindFilmstrip.svelte";
  import RewindLightbox from "$lib/components/RewindLightbox.svelte";
  import { Select } from "kumo-svelte";
  import { scale } from "svelte/transition";

  let sessions = $state<RewindSession[]>([]);
  let loading = $state(true);
  let recordingNew = $state(false);
  let timeline = $state<TimelineSegment[]>([]);
  let stats = $state<RewindStats | null>(null);
  let selectedTimelineId = $state<number | null>(null);
  let transcriptions = $state<TranscriptionEntry[]>([]);
  let framePreview = $state<string | null>(null);
  let audioPreview = $state<string | null>(null);
  let playbackOpen = $state(false);
  let playbackIndex = $state(0);
  let playbackFrame = $state<string | null>(null);
  let playbackLoading = $state(false);
  let playbackRunning = $state(false);
  let playbackSpeed = $state(1);
  let playbackRequest = $state(0);
  let playbackTimer: ReturnType<typeof setInterval> | null = null;
  const frameTimeline = $derived(timeline.filter((item) => item.has_frame));
  let lightboxOpen = $state(false);
  let lightboxFrameId = $state<string | null>(null);

  async function load() {
    const [nextSessions, nextTimeline, nextStats] = await Promise.all([
      listRewindSessions(), getTimeline(120), getRewindStats(),
    ]);
    sessions = nextSessions;
    timeline = nextTimeline;
    stats = nextStats;
  }

  onMount(() => {
    void load().catch(() => { sessions = []; timeline = []; }).finally(() => { loading = false; });
    return () => stopPlayback();
  });

  async function startRecording() {
    recordingNew = true;
    try {
      const result = await captureRewindFrame("Omi", document.title);
      if (result.persisted) await load();
    } catch (e) {
      console.error("record failed", e);
    } finally {
      recordingNew = false;
    }
  }

  async function search() {
    const query = app.globalSearchQuery.trim();
    timeline = query ? await searchTimeline(query) : await getTimeline(120);
  }

  $effect(() => {
    if (app.screen === "timeline" && app.timelineView === "rewind") {
      app.globalSearchQuery;
      void search();
    }
  });

  async function selectTimelineItem(item: TimelineSegment) {
    selectedTimelineId = item.id;
    const [nextTranscriptions, nextFramePreview, nextAudioPreview] = await Promise.all([
      getTranscriptions(item.id),
      getRewindFrame(item.id),
      getRewindAudio(item.id),
    ]);
    transcriptions = nextTranscriptions;
    framePreview = nextFramePreview;
    audioPreview = nextAudioPreview;
  }

  async function showPlaybackFrame(index: number) {
    const item = frameTimeline[index];
    if (!item) return;
    playbackIndex = index;
    playbackLoading = true;
    const request = ++playbackRequest;
    try {
      const frame = await getRewindFrame(item.id);
      if (request === playbackRequest) playbackFrame = frame;
    } catch {
      if (request === playbackRequest) playbackFrame = null;
    } finally {
      if (request === playbackRequest) playbackLoading = false;
    }
  }

  async function openPlayback() {
    const selected = frameTimeline.findIndex((item) => item.id === selectedTimelineId);
    playbackOpen = true;
    stopPlayback();
    await showPlaybackFrame(Math.max(0, selected));
  }

  function stopPlayback() {
    if (playbackTimer) clearInterval(playbackTimer);
    playbackRunning = false;
  }

  function togglePlayback() {
    if (playbackRunning) {
      stopPlayback();
      return;
    }
    if (playbackIndex >= frameTimeline.length - 1) void showPlaybackFrame(0);
    playbackRunning = true;
    const interval = 1000 / playbackSpeed;
    const timer = setInterval(() => {
      if (playbackIndex >= frameTimeline.length - 1) {
        stopPlayback();
      } else {
        void showPlaybackFrame(playbackIndex + 1);
      }
    }, interval);
    if (playbackTimer) clearInterval(playbackTimer);
    playbackTimer = timer;
  }

  function closePlayback() {
    stopPlayback();
    playbackOpen = false;
    playbackFrame = null;
  }

  function onPlaybackKey(event: KeyboardEvent) {
    if (lightboxOpen) return;
    if (!playbackOpen) return;
    if (event.key === "Escape") closePlayback();
    if (event.key === " ") { event.preventDefault(); togglePlayback(); }
    if (event.key === "ArrowLeft") void showPlaybackFrame(playbackIndex - 1);
    if (event.key === "ArrowRight") void showPlaybackFrame(playbackIndex + 1);
  }

  function formatDate(iso: string): string {
    if (!iso) return "";
    try { return new Date(iso).toLocaleString(); } catch { return iso; }
  }

  function formatDuration(s: number): string {
    if (s < 60) return `${Math.round(s)}s`;
    return `${Math.floor(s / 60)}m ${Math.round(s % 60)}s`;
  }

  function formatTime(iso: string): string {
    if (!iso) return "";
    try { return new Date(iso).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }); } catch { return ""; }
  }

  function sectionLabel(value: string): string {
    const date = new Date(value);
    if (Number.isNaN(date.getTime())) return "Earlier";
    const today = new Date();
    const startOfToday = new Date(today.getFullYear(), today.getMonth(), today.getDate());
    const daysAgo = Math.floor((startOfToday.getTime() - new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime()) / 86_400_000);
    if (daysAgo === 0) return "Today";
    if (daysAgo === 1) return "Yesterday";
    if (daysAgo < 7) return "This week";
    if (date.getFullYear() === today.getFullYear()) return date.toLocaleDateString("en-US", { month: "long" });
    return String(date.getFullYear());
  }

  type TimelineGroup = { label: string; items: TimelineSegment[] };

  function groupTimeline(items: TimelineSegment[]): TimelineGroup[] {
    const groups = new Map<string, TimelineSegment[]>();
    for (const item of items) {
      const label = sectionLabel(item.start_timestamp);
      groups.set(label, [...(groups.get(label) || []), item]);
    }
    return [...groups].map(([label, items]) => ({ label, items }));
  }

  const groupedTimeline = $derived(groupTimeline(timeline));

  function openLightbox(index: number) {
    const item = frameTimeline[index];
    if (!item) return;
    lightboxFrameId = String(item.id);
    lightboxOpen = true;
  }
</script>

<svelte:window onkeydown={onPlaybackKey} />

<div class="rewind">
  <div class="rewind-header">
    <div><strong>Timeline</strong><span>What you did</span></div>
    <button type="button" class="ghost sm transition-all duration-200" onclick={startRecording} disabled={recordingNew}>
      <MaterialIcon name="fiber_manual_record" size={14} />
      {recordingNew ? "Capturing…" : "Capture frame"}
    </button>
  </div>

  {#if loading}
    <div class="rewind-skeleton" aria-label="Loading timeline" aria-busy="true" in:scale={{ duration: 200, start: 0.96, opacity: 0 }}><span></span><span></span><span></span></div>
  {:else if timeline.length === 0}
    <div class="empty" in:scale={{ duration: 200, start: 0.96, opacity: 0 }}>
      <MaterialIcon name="history" size={48} />
      <p>No activity captured yet.</p>
      <p class="sub">Screen recordings and app switches appear here as they're captured.</p>
    </div>
  {:else}
    {#if stats}
      <div class="stats" in:scale={{ duration: 200, start: 0.96, opacity: 0 }}><span>{stats.total_observations} observations</span><span>{stats.metadata_indexed_observations} screen metadata</span><span>{stats.ocr_indexed_observations} OCR</span><span>{stats.total_action_items} actions</span><span>{stats.total_goals} goals</span></div>
    {/if}
    <div class="rewind-panel filmstrip-panel" in:scale={{ duration: 200, start: 0.96, opacity: 0 }}>
      <div class="timeline-heading"><h3>Frames</h3><button type="button" class="ghost xs transition-all duration-200" onclick={() => void openPlayback()} disabled={!frameTimeline.length}><MaterialIcon name="play_arrow" size={14} />Playback</button></div>
      <RewindFilmstrip frames={frameTimeline} activeFrameId={lightboxFrameId} onSelectFrame={(index) => openLightbox(index)} />
    </div>
    <div class="timeline-list" in:scale={{ duration: 200, start: 0.96, opacity: 0 }}>
      {#each groupedTimeline as group (group.label)}
        <section class="timeline-section" aria-label={group.label}>
          <h3 class="timeline-date">{group.label}</h3>
          {#each group.items as item (item.id)}
            <div class="timeline-item">
              <button type="button" class="timeline-row transition-all duration-200" onclick={() => void selectTimelineItem(item)}>
                <span class="timeline-dot"></span>
                <span class="timeline-time">{formatTime(item.start_timestamp)}</span>
                <span class="timeline-app">{item.app_name || item.segment_type}</span>
                <span class="timeline-preview">{item.preview_text || "Captured context"}</span>
                {#if item.has_frame}<MaterialIcon name="photo_camera" size={12} />{/if}
              </button>
              {#if selectedTimelineId === item.id}
                <div class="timeline-detail">
                  {#if framePreview}<img class="frame-preview" src={framePreview} alt="Captured frame" />{/if}
                  {#if audioPreview}<audio class="audio-preview" controls src={audioPreview}><track kind="captions" /></audio>{/if}
                  {#each transcriptions as transcription (transcription.id ?? transcription.text)}
                    <p class="transcription">{transcription.speaker_label ? `${transcription.speaker_label}: ` : ""}{transcription.text}</p>
                  {/each}
                </div>
              {/if}
            </div>
          {/each}
        </section>
      {:else}<p class="sub">No captured context yet.</p>{/each}
    </div>
  {/if}
</div>

{#if playbackOpen}
  <div class="playback-backdrop">
    <div class="playback" role="dialog" aria-modal="true" aria-label="Rewind frame playback" tabindex="-1" in:scale={{ duration: 200, start: 0.96, opacity: 0 }}>
      <div class="playback-header"><span>{playbackIndex + 1} / {frameTimeline.length}</span><button type="button" class="ghost xs transition-all duration-200" onclick={closePlayback} aria-label="Close playback"><MaterialIcon name="close" size={14} /></button></div>
      <div class="playback-frame">
        {#if playbackLoading}<MaterialIcon name="progress_activity" size={32} />
        {:else if playbackFrame}<img src={playbackFrame} alt="Rewind frame at {formatDate(frameTimeline[playbackIndex]?.start_timestamp || '')}" />
        {:else}<span>Frame is no longer available.</span>{/if}
      </div>
      <input class="playback-slider" type="range" min="0" max={Math.max(0, frameTimeline.length - 1)} step="1" value={playbackIndex} oninput={(event) => void showPlaybackFrame(Number((event.currentTarget as HTMLInputElement).value))} aria-label="Rewind timeline" />
      <div class="playback-controls"><button type="button" class="ghost xs transition-all duration-200" onclick={() => void showPlaybackFrame(0)} disabled={playbackIndex === 0}><MaterialIcon name="first_page" size={16} /></button><button type="button" class="ghost xs transition-all duration-200" onclick={() => void showPlaybackFrame(playbackIndex - 1)} disabled={playbackIndex === 0}><MaterialIcon name="skip_previous" size={16} /></button><button type="button" class="ghost sm transition-all duration-200" onclick={togglePlayback}><MaterialIcon name={playbackRunning ? 'pause' : 'play_arrow'} size={16} />{playbackRunning ? 'Pause' : 'Play'}</button><button type="button" class="ghost xs transition-all duration-200" onclick={() => void showPlaybackFrame(playbackIndex + 1)} disabled={playbackIndex >= frameTimeline.length - 1}><MaterialIcon name="skip_next" size={16} /></button><button type="button" class="ghost xs transition-all duration-200" onclick={() => void showPlaybackFrame(frameTimeline.length - 1)} disabled={playbackIndex >= frameTimeline.length - 1}><MaterialIcon name="last_page" size={16} /></button><Select size="sm" value={playbackSpeed} options={[0.5, 1, 2, 4].map((value) => ({ value, label: `${value}×` }))} onValueChange={(speed) => { playbackSpeed = Number(speed); if (playbackRunning) { stopPlayback(); togglePlayback(); } }} aria-label="Playback speed" /></div>
      {#if frameTimeline[playbackIndex]}<p class="playback-info">{frameTimeline[playbackIndex].app_name || 'Screen'} · {formatDate(frameTimeline[playbackIndex].start_timestamp)}</p>{/if}
    </div>
  </div>
{/if}

{#if lightboxOpen}
  <RewindLightbox frameId={lightboxFrameId} frames={frameTimeline} onClose={() => { lightboxOpen = false; lightboxFrameId = null; }} />
{/if}

<style>
  .rewind {
    display: flex;
    flex-direction: column;
    height: 100%;
    gap: 16px;
    padding: 0 clamp(20px, 5vw, 80px);
  }
  .rewind-header { display:flex; align-items:center; justify-content:space-between; gap:12px; }
  .rewind-header div { display:grid; gap:3px; font-size:13px; color:var(--text); }
  .rewind-header span { color:var(--text-muted); font-size:12px; }
  .empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 8px;
    flex:1;
    min-height:320px;
    padding:20px;
    color: var(--text-muted);
  }
  .rewind-skeleton { display:grid; gap:8px; }
  .rewind-skeleton span { height:52px; border-radius:8px; background:var(--bg-secondary); animation:pulse 1.2s ease-in-out infinite alternate; }
  .stats { display:flex; flex-wrap:wrap; gap:8px; font-size:11px; color:var(--text-muted); }
  .stats span { padding:3px 7px; border-radius:999px; background:var(--bg-element); }
  .timeline-heading { display:flex; align-items:center; justify-content:space-between; }
  .filmstrip-panel { display:flex; flex-direction:column; gap:8px; }
  .rewind-panel { min-width:0; padding:12px; border:1px solid var(--border-subtle); border-radius:8px; background:var(--bg-elevated); }
  h3 { margin:0 0 6px; font-size:11px; text-transform:uppercase; color:var(--text-muted); }
  .timeline-list { flex:1; overflow:auto; position:relative; padding-left:24px; }
  .timeline-list::before { content:""; position:absolute; left:10px; top:0; bottom:0; width:2px; background:var(--border-subtle); }
  .timeline-section { position:relative; }
  .timeline-date { position:sticky; top:0; z-index:1; margin:0; padding:10px 0 6px; background:var(--bg-secondary); font-size:11px; text-transform:uppercase; letter-spacing:.06em; color:var(--text-muted); }
  .timeline-item { position:relative; }
  .timeline-row {
    display:flex;
    align-items:center;
    gap:8px;
    width:100%;
    padding:8px 12px 8px 0;
    border:0;
    border-bottom:1px solid var(--border-subtle);
    background:transparent;
    color:var(--text);
    font-size:12px;
    text-align:left;
    cursor:pointer;
  }
  .timeline-row:hover { background:var(--bg-element); }
  .timeline-dot { position:absolute; left:-17px; top:12px; width:8px; height:8px; border-radius:50%; background:var(--text-muted); }
  .timeline-app { flex-shrink:0; max-width:140px; overflow:hidden; text-overflow:ellipsis; white-space:nowrap; color:var(--text); }
  .timeline-time {
    font-size: 10px;
    color: var(--text-muted);
    font-variant-numeric: tabular-nums;
    min-width: 42px;
    flex-shrink: 0;
    white-space: nowrap;
  }
  .timeline-preview {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-muted);
    flex: 1;
  }
  .timeline-detail { padding:4px 0 12px; }
  .transcription { margin:4px 0 6px; color:var(--text-muted); font-size:11px; line-height:1.4; }
  .frame-preview { display:block; width:100%; max-height:180px; margin:6px 0 10px; object-fit:contain; border-radius:4px; background:var(--bg-element); }
  .audio-preview { display:block; width:100%; margin:6px 0; }
  .playback-backdrop { position:fixed; inset:0; z-index:20; display:grid; place-items:center; padding:24px; background:rgb(0 0 0 / 72%); }
  .playback { display:flex; flex-direction:column; width:min(100%, 960px); max-height:calc(100vh - 48px); gap:12px; padding:16px; border:1px solid var(--border); border-radius:12px; background:var(--bg-secondary); }
  .playback-header, .playback-controls { display:flex; align-items:center; gap:8px; }
  .playback-header { justify-content:space-between; color:var(--text-muted); font-size:12px; }
  .playback-frame { display:grid; min-height:280px; place-items:center; overflow:hidden; border-radius:8px; background:#000; color:var(--text-muted); }
  .playback-frame img { display:block; max-width:100%; max-height:calc(100vh - 270px); object-fit:contain; }
  .playback-slider { width:100%; }
  .playback-controls { justify-content:center; }
  .playback-info { margin:0; color:var(--text-muted); font-size:12px; text-align:center; }

  @keyframes pulse { from { opacity:.55; } to { opacity:1; } }
</style>
