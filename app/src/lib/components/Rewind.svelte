<script lang="ts">
  import MaterialIcon from "$lib/components/MaterialIcon.svelte";
  import {
    createActionItem,
    createActiveMeetingAction,
    createActiveMeetingRecord,
    captureRewindFrame,
    createRewindGoal,
    getRewindStats,
    getRewindFrame,
    getRewindAudio,
    getTranscriptions,
    getTimeline,
    listActionItems,
    listMeetingRecords,
    listRewindGoals,
    meetingCaptureFrame,
    meetingBrief,
    meetingStart,
    meetingStop,
    listRewindSessions,
    searchTimeline,
    toggleActionItem,
    updateRewindGoalProgress,
    type ActionItem,
    type GoalRecord,
    type MeetingBrief,
    type MeetingInsight,
    type MeetingRecord,
    type RewindSession,
    type RewindStats,
    type TimelineSegment,
    type TranscriptionEntry,
  } from "$lib/tauri";
  import { onMount } from "svelte";
  import { app, showToast } from "$lib/app.svelte";
  import {
    applyMeetingTranscript,
    emptyMeetingTranscript,
    meetingTranscriptText,
    type MeetingTranscript,
    type TranscriptChunk,
  } from "$lib/meeting-transcript";
  import { listen } from "@tauri-apps/api/event";
  import RewindFilmstrip from "$lib/components/RewindFilmstrip.svelte";
  import RewindLightbox from "$lib/components/RewindLightbox.svelte";
  import { Select } from "kumo-svelte";
  import { scale } from "svelte/transition";

  let sessions = $state<RewindSession[]>([]);
  let loading = $state(true);
  let recordingNew = $state(false);
  let timeline = $state<TimelineSegment[]>([]);
  let actions = $state<ActionItem[]>([]);
  let goals = $state<GoalRecord[]>([]);
  let stats = $state<RewindStats | null>(null);
  let actionDraft = $state("");
  let goalDraft = $state("");
  let selectedTimelineId = $state<number | null>(null);
  let transcriptions = $state<TranscriptionEntry[]>([]);
  let framePreview = $state<string | null>(null);
  let audioPreview = $state<string | null>(null);
  let meetingTitle = $state("");
  let meetingActive = $state(false);
  let meetingPrompt = $state("");
  let meetingInsights = $state<MeetingInsight[]>([]);
  let brief = $state<MeetingBrief | null>(null);
  let meetingNote = $state("");
  let meetingAction = $state("");
  let meetingRecords = $state<MeetingRecord[]>([]);
  let meetingTranscript = $state<MeetingTranscript>(emptyMeetingTranscript());
  let meetingPhase = $state<"idle" | "researching" | "live" | "wrapping-up">("idle");
  let meetingStartedAt = $state<number | null>(null);
  let meetingElapsed = $state(0);
  let wrapUpTimer: ReturnType<typeof setTimeout> | null = null;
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
    const [nextSessions, nextTimeline, nextActions, nextGoals, nextStats] = await Promise.all([
      listRewindSessions(), getTimeline(120), listActionItems(false), listRewindGoals(), getRewindStats(),
    ]);
    sessions = nextSessions;
    timeline = nextTimeline;
    actions = nextActions;
    goals = nextGoals;
    stats = nextStats;
  }

  onMount(() => {
    let unlistenPrompt: (() => void) | undefined;
    let unlistenStopped: (() => void) | undefined;
    let unlistenTranscript: (() => void) | undefined;
    void listen<MeetingInsight>("meeting-insight", (event) => { meetingPrompt = event.payload.text; meetingInsights = [event.payload, ...meetingInsights].slice(0, 3); }).then((stop) => { unlistenPrompt = stop; });
    void listen("meeting-stopped", () => { meetingActive = false; meetingPrompt = ""; meetingTranscript = emptyMeetingTranscript(); if (meetingPhase === "live") beginWrapUp(); }).then((stop) => { unlistenStopped = stop; });
    void listen<TranscriptChunk>("stt-transcript", (event) => {
      if (meetingActive) meetingTranscript = applyMeetingTranscript(meetingTranscript, event.payload);
    }).then((stop) => { unlistenTranscript = stop; });
    void load().catch(() => { sessions = []; }).finally(() => { loading = false; });
    return () => { unlistenPrompt?.(); unlistenStopped?.(); unlistenTranscript?.(); stopPlayback(); };
  });

  function beginWrapUp() {
    meetingPhase = "wrapping-up";
    meetingStartedAt = null;
    meetingElapsed = 0;
    if (wrapUpTimer) clearTimeout(wrapUpTimer);
    wrapUpTimer = setTimeout(() => { meetingPhase = "idle"; wrapUpTimer = null; }, 3000);
  }

  $effect(() => {
    if (meetingPhase !== "live") return;
    const started = meetingStartedAt ?? Date.now();
    const timer = setInterval(() => {
      meetingElapsed = Math.max(0, Math.floor((Date.now() - started) / 1000));
    }, 1000);
    return () => clearInterval(timer);
  });

  async function toggleMeeting() {
    if (meetingActive) {
      await meetingStop();
      meetingActive = false;
      meetingPrompt = "";
      meetingTranscript = emptyMeetingTranscript();
      beginWrapUp();
      await load();
      return;
    }
    const apiKey = app.providerKeys.deepgram?.key || app.settings.providerKeys?.deepgram?.key || "";
    if (!apiKey) {
      showToast("Add a Deepgram key in Settings → Providers.");
      return;
    }
    try {
      await meetingStart(apiKey, meetingTitle.trim(), app.settings.systemAudioCaptureMode, app.settings.vadGate);
      meetingActive = true;
      meetingPhase = "live";
      meetingStartedAt = Date.now();
      meetingElapsed = 0;
      meetingInsights = [];
      meetingTranscript = emptyMeetingTranscript();
      showToast("Meeting mode started");
      await load();
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Meeting mode failed");
    }
  }

  async function refreshBrief() {
    const title = meetingTitle.trim();
    meetingPhase = "researching";
    try {
      brief = title ? await meetingBrief(title) : null;
    } finally {
      meetingPhase = meetingActive ? "live" : "idle";
    }
  }

  async function addMeetingRecord(kind: "note" | "decision", text = meetingNote) {
    const value = text.trim();
    if (!value) return;
    try {
      await createActiveMeetingRecord(kind, value);
      meetingNote = "";
      showToast(kind === "decision" ? "Decision saved" : "Meeting note saved");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Meeting note failed");
    }
  }

  async function addMeetingAction(text = meetingAction) {
    const value = text.trim();
    if (!value) return;
    try {
      await createActiveMeetingAction(value);
      meetingAction = "";
      await load();
      showToast("Meeting action saved");
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Meeting action failed");
    }
  }

  async function sampleMeetingFrame() {
    try {
      const result = await meetingCaptureFrame(meetingTitle.trim() || "Meeting", app.settings.rewindRetentionDays);
      if (result.persisted) await load();
    } catch (error) {
      showToast(error instanceof Error ? error.message : "Meeting frame failed");
    }
  }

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

  async function addAction() {
    const text = actionDraft.trim();
    if (!text) return;
    if (meetingActive) await addMeetingAction(text);
    else await createActionItem({ text, completed: false, created_at: new Date().toISOString(), source: "rewind" });
    actionDraft = "";
    await load();
  }

  async function addGoal() {
    const name = goalDraft.trim();
    if (!name) return;
    await createRewindGoal({ name, current: 0, target: 1, unit: "complete", completed: false, created_at: new Date().toISOString() });
    goalDraft = "";
    await load();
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

  $effect(() => {
    if (!meetingActive) {
      meetingTitle = app.globalSearchQuery;
    }
  });

  async function advanceGoal(goal: GoalRecord) {
    if (goal.id == null) return;
    const current = Math.min(goal.current + 1, goal.target ?? goal.current + 1);
    await updateRewindGoalProgress(goal.id, current, current >= (goal.target ?? Infinity));
    await load();
  }

  async function selectTimelineItem(item: TimelineSegment) {
    selectedTimelineId = item.id;
    const [nextTranscriptions, nextFramePreview, nextAudioPreview, nextMeetingRecords] = await Promise.all([
      getTranscriptions(item.id),
      getRewindFrame(item.id),
      getRewindAudio(item.id),
      listMeetingRecords(item.id),
    ]);
    transcriptions = nextTranscriptions;
    framePreview = nextFramePreview;
    audioPreview = nextAudioPreview;
    meetingRecords = nextMeetingRecords;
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
    <div><strong>Rewind</strong><span>Capture and revisit local context.</span></div>
    <button type="button" class="ghost sm transition-all duration-200" onclick={startRecording} disabled={recordingNew}>
      <MaterialIcon name="fiber_manual_record" size={14} />
      {recordingNew ? "Capturing…" : "Capture frame"}
    </button>
  </div>
  <section class="meeting-chat">
    <div class="meeting-lifecycle" data-phase={meetingPhase}>
      {#if meetingPhase === "live"}
        <MaterialIcon name="fiber_manual_record" size={12} class="lc-icon live" />
        <span class="lc-label">Live</span>
        <span class="lc-timer">{formatDuration(meetingElapsed)}</span>
      {:else if meetingPhase === "researching"}
        <MaterialIcon name="fiber_manual_record" size={12} class="lc-icon researching" />
        <span class="lc-label">Researching</span>
      {:else if meetingPhase === "wrapping-up"}
        <MaterialIcon name="fiber_manual_record" size={12} class="lc-icon wrapping" />
        <span class="lc-label">Wrapping up…</span>
      {:else}
        <MaterialIcon name="fiber_manual_record" size={12} class="lc-icon idle" />
        <span class="lc-label">Ready</span>
      {/if}
    </div>
    <div class="meeting-thread">
      {#if meetingPhase === "wrapping-up"}
        <div class="bubble omi">
          <div class="who">Saved</div>
          <div class="text">Meeting saved. Notes, decisions, and actions are in your history.</div>
        </div>
      {/if}
      {#if brief || meetingActive || meetingPrompt}
        {#if meetingTitle.trim()}
          <div class="bubble you">
            <div class="who">You</div>
            <div class="text">{meetingTitle.trim()}</div>
          </div>
        {/if}
        {#if brief}
          <div class="bubble omi">
            <div class="who">Research</div>
            <div class="text">{brief.summary || "Local context and research links ready."}</div>
            {#if brief.people.length}
              <div class="chips">{#each brief.people as person (person)}<span class="chip person">{person}</span>{/each}</div>
            {/if}
            {#if brief.context.length}
              <div class="chips">{#each brief.context as item (item)}<span class="chip note">{item}</span>{/each}</div>
            {/if}
            {#if brief.research?.length}
              <div class="links">
                {#each brief.research as item (item)}
                  {@const parts = item.split(": ")}
                  {@const href = parts.slice(1).join(": ")}
                  <button type="button" class="link transition-all duration-200" onclick={() => { if (href) window.open(href, "_blank", "noopener,noreferrer"); }}>{parts[0]}</button>
                {/each}
              </div>
            {/if}
          </div>
        {/if}
        {#if meetingActive}
          <div class="bubble omi">
            <div class="who">Meeting</div>
            <div class="text">{meetingTranscriptText(meetingTranscript) || "Listening for speech…"}</div>
          </div>
        {/if}
        {#if meetingPrompt}
          <div class="bubble omi">
            <div class="who">Insight</div>
            <div class="text">{meetingPrompt}</div>
          </div>
        {/if}
      {:else}
        <div class="meeting-empty">
          <strong>Research before you join</strong>
          <p>Type a person or meeting, hit Research for LinkedIn/web prep, or Start to record.</p>
        </div>
      {/if}
    </div>

    <form
      class="meeting-composer"
      onsubmit={(event) => {
        event.preventDefault();
        if (meetingActive) void toggleMeeting();
        else void refreshBrief();
      }}
    >
      <div class="meeting-toolbar">
        <div class="meeting-hint">{meetingActive ? "Live meeting capture" : "Research first · then start"}</div>
        <div class="meeting-actions">
          {#if !meetingActive}
            <button type="submit" class="text-btn transition-all duration-200" disabled={!meetingTitle.trim()}>Research</button>
          {/if}
          <button type="button" class="text-btn transition-all duration-200" class:recording={meetingActive} onclick={() => void toggleMeeting()}>
            <MaterialIcon name={meetingActive ? "stop" : "mic"} size={14} />
            {meetingActive ? "Stop" : "Start"}
          </button>
          {#if meetingActive}
            <button type="button" class="text-btn transition-all duration-200" onclick={() => void sampleMeetingFrame()}><MaterialIcon name="photo_camera" size={14} /></button>
          {/if}
        </div>
      </div>
    </form>

    {#if meetingActive}
      <div class="meeting-capture">
        <form class="compact-form" onsubmit={(event) => { event.preventDefault(); void addMeetingRecord("note"); }}><input bind:value={meetingNote} placeholder="Capture a note or decision…" aria-label="Meeting note" /><button type="submit" class="ghost xs transition-all duration-200">Note</button><button type="button" class="ghost xs transition-all duration-200" onclick={() => void addMeetingRecord("decision")}>Decision</button></form>
        <form class="compact-form" onsubmit={(event) => { event.preventDefault(); void addMeetingAction(); }}><input bind:value={meetingAction} placeholder="Capture an action…" aria-label="Meeting action" /><button type="submit" class="ghost xs transition-all duration-200">Action</button></form>
      </div>
      {#if meetingInsights.length}<div class="meeting-insights">{#each meetingInsights as insight, index (`${insight.kind}-${index}`)}<button type="button" class="ghost xs transition-all duration-200" onclick={() => insight.kind === "action" ? void addMeetingAction(insight.source_text) : void addMeetingRecord(insight.kind === "decision" ? "decision" : "note", insight.source_text)}>{insight.text}</button>{/each}</div>{/if}
    {/if}
  </section>

  {#if loading}
    <div class="rewind-skeleton" aria-label="Loading rewind sessions" aria-busy="true" in:scale={{ duration: 200, start: 0.96, opacity: 0 }}><span></span><span></span><span></span></div>
  {:else if sessions.length === 0 && timeline.length === 0}
    <div class="empty" in:scale={{ duration: 200, start: 0.96, opacity: 0 }}>
      <MaterialIcon name="history" size={48} />
      <p>No rewind sessions yet.</p>
      <p class="sub">Screen recordings appear here as they're captured.</p>
    </div>
  {:else}
    {#if stats}
      <div class="stats" in:scale={{ duration: 200, start: 0.96, opacity: 0 }}><span>{stats.total_observations} observations</span><span>{stats.metadata_indexed_observations} screen metadata</span><span>{stats.ocr_indexed_observations} OCR</span><span>{stats.total_action_items} actions</span><span>{stats.total_goals} goals</span></div>
    {/if}
    <div class="rewind-panel" in:scale={{ duration: 200, start: 0.96, opacity: 0 }}><RewindFilmstrip frames={frameTimeline} activeFrameId={lightboxFrameId} onSelectFrame={(index) => openLightbox(index)} /></div>
    <div class="session-list" in:scale={{ duration: 200, start: 0.96, opacity: 0 }}>
      {#each sessions as s (s.id)}
        <div class="session-card transition-all duration-200">
          <div class="session-main">
            <MaterialIcon name="videocam" size={20} />
            <div class="session-info">
              <span class="session-title">{s.title}</span>
              <span class="session-meta">{formatDate(s.started_at)} · {formatDuration(s.duration_secs)}</span>
            </div>
          </div>
          {#if s.frame_count > 0}
            <span class="frame-badge">{s.frame_count} frames</span>
          {/if}
        </div>
      {/each}
    </div>
    <div class="rewind-grid">
      <section class="rewind-panel" in:scale={{ duration: 200, start: 0.96, opacity: 0 }}>
        <div class="timeline-heading"><h3>Timeline</h3><button type="button" class="ghost xs transition-all duration-200" onclick={() => void openPlayback()} disabled={!frameTimeline.length}><MaterialIcon name="play_arrow" size={14} />Playback</button></div>

        {#each timeline as item (item.id)}
          <button type="button" class="compact-row action transition-all duration-200" onclick={() => void selectTimelineItem(item)}>
            <span class="timeline-time">{formatTime(item.start_timestamp)}</span>
            <span>{item.app_name || item.segment_type}</span>
            <span class="timeline-preview">{item.preview_text || "Captured context"}</span>
            {#if item.has_frame}<MaterialIcon name="photo_camera" size={12} />{/if}
          </button>
          {#if selectedTimelineId === item.id && transcriptions.length}
            {#each transcriptions as transcription (transcription.id)}
              <p class="transcription">{transcription.speaker_label ? `${transcription.speaker_label}: ` : ""}{transcription.text}</p>
            {/each}
          {/if}
          {#if selectedTimelineId === item.id && meetingRecords.length}
            {#each meetingRecords as record (record.id)}
              <p class="meeting-record"><strong>{record.kind}</strong> {record.text}</p>
            {/each}
          {/if}
          {#if selectedTimelineId === item.id && framePreview}
            <img class="frame-preview" src={framePreview} alt="Captured Rewind frame" />
          {/if}
          {#if selectedTimelineId === item.id && audioPreview}
            <audio class="audio-preview" controls src={audioPreview}><track kind="captions" /></audio>
          {/if}
        {:else}<p class="sub">No captured context yet.</p>{/each}
      </section>
      <section class="rewind-panel" in:scale={{ duration: 200, start: 0.96, opacity: 0 }}>
        <h3>Action items</h3>
        <form class="compact-form" onsubmit={(e) => { e.preventDefault(); void addAction(); }}><input bind:value={actionDraft} placeholder="Add action…" /><button type="submit" class="ghost xs transition-all duration-200">Add</button></form>
        {#each actions as item (item.id)}
          <button type="button" class="compact-row action transition-all duration-200" onclick={() => item.id && toggleActionItem(item.id).then(load)}>{item.text}</button>
        {:else}<p class="sub">No open actions.</p>{/each}
      </section>
      <section class="rewind-panel" in:scale={{ duration: 200, start: 0.96, opacity: 0 }}>
        <h3>Goals</h3>
        <form class="compact-form" onsubmit={(e) => { e.preventDefault(); void addGoal(); }}><input bind:value={goalDraft} placeholder="Add goal…" /><button type="submit" class="ghost xs transition-all duration-200">Add</button></form>
        {#each goals as goal (goal.id)}
          <button type="button" class="compact-row action transition-all duration-200" onclick={() => void advanceGoal(goal)}><span>{goal.name}</span><span>{goal.current}/{goal.target ?? 1}</span></button>
        {:else}<p class="sub">No goals yet.</p>{/each}
      </section>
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
  .meeting-chat { display:grid; gap:10px; }
  .meeting-lifecycle { display:flex; align-items:center; gap:6px; height:28px; padding:0 12px; border-radius:999px; background:#3b2a32; color:#ffd7e3; font-size:11px; width:fit-content; }
  :global(.lc-icon) { display:inline-flex; flex:0 0 auto; }
  :global(.lc-icon.idle) { color:#8a8a8a; }
  :global(.lc-icon.researching) { color:#7db4ff; animation:lc-pulse 1.2s ease-in-out infinite alternate; }
  :global(.lc-icon.live) { color:#ff5a5a; animation:lc-pulse 1s ease-in-out infinite alternate; }
  :global(.lc-icon.wrapping) { color:#f5a623; }
  .lc-label { font-weight:600; letter-spacing:.02em; }
  .lc-timer { margin-left:2px; color:#efb7c8; font-variant-numeric:tabular-nums; }
  @keyframes lc-pulse { from { opacity:.45; transform:scale(.8); } to { opacity:1; transform:scale(1); } }
  .meeting-thread { display:flex; min-height:140px; max-height:220px; flex-direction:column; gap:8px; overflow:auto; }
  .meeting-empty { margin:auto; max-width:420px; text-align:center; color:var(--text-muted); }
  .meeting-empty strong { display:block; margin-bottom:4px; color:var(--text); font-size:14px; }
  .meeting-empty p { margin:0; font-size:12px; line-height:1.45; }
  .bubble { max-width:88%; border-radius:14px; padding:10px 12px; font-size:13px; line-height:1.4; }
  .bubble.you { align-self:flex-end; background:#3b2a32; color:#ffd7e3; }
  .bubble.omi { align-self:flex-start; background:#2f3338; color:var(--text); }
  .who { margin-bottom:4px; font-size:10px; font-weight:600; letter-spacing:.08em; text-transform:uppercase; color:var(--text-muted); }
  .chips, .links { display:flex; flex-wrap:wrap; gap:6px; margin-top:8px; }
  .chip { border-radius:999px; padding:3px 8px; font-size:11px; }
  .chip.person { background:#3b2a32; color:#ffc4d4; }
  .chip.note { background:#2a3440; color:#b7dbff; }
  .link { border:0; background:transparent; color:#b7dbff; font:inherit; font-size:11px; text-decoration:none; cursor:pointer; padding:0; }
  .link:hover { text-decoration:underline; }
  .meeting-composer { overflow:hidden; border-radius:14px; background:#3b2a32; padding:8px; }
  .meeting-toolbar { display:flex; align-items:center; justify-content:space-between; gap:8px; min-height:32px; padding:4px 4px 0; }
  .meeting-hint { color:#efb7c8; font-size:11px; }
  .meeting-actions { display:flex; align-items:center; gap:10px; }
  .text-btn { display:inline-flex; align-items:center; gap:4px; border:0; background:transparent; color:#ffd7e3; font:inherit; font-size:12px; cursor:pointer; }
  .text-btn:disabled { opacity:.4; cursor:default; }
  .meeting-capture, .meeting-insights { display:flex; align-items:center; gap:6px; width:100%; font-size:11px; color:var(--text-muted); flex-wrap:wrap; }
  .meeting-capture .compact-form { flex:1; min-width:220px; }
  .recording { color:#ff9aa8; }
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
  .session-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
    flex: 1;
    overflow: auto;
  }
  .session-card {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 12px;
    background: var(--bg-secondary);
    border-radius: 8px;
  }
  .session-main {
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .session-info {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .session-title { font-size: 13px; color: var(--text); }
  .session-meta { font-size: 11px; color: var(--text-muted); }
  .frame-badge {
    font-size: 11px;
    color: var(--accent);
    background: color-mix(in srgb, var(--accent) 15%, transparent);
    padding: 2px 8px;
    border-radius: 10px;
  }
  .stats, .rewind-grid, .compact-form { display:flex; gap:8px; }
  .timeline-heading { display:flex; align-items:center; justify-content:space-between; }
  .stats { flex-wrap:wrap; font-size:11px; color:var(--text-muted); }
  .stats span { padding:3px 7px; border-radius:999px; background:var(--bg-element); }
  .rewind-grid { display:grid; grid-template-columns:repeat(3,minmax(0,1fr)); }
  section { min-width:0; }
  .rewind-panel { min-width:0; padding:12px; border:1px solid var(--border-subtle); border-radius:8px; background:var(--bg-elevated); }
  h3 { margin:0 0 6px; font-size:11px; text-transform:uppercase; color:var(--text-muted); }
  .compact-row { display:flex; width:100%; justify-content:space-between; gap:8px; padding:6px 0; border:0; border-bottom:1px solid var(--border-subtle); background:transparent; color:var(--text); font-size:12px; text-align:left; }
  .compact-row span:last-child { overflow:hidden; text-overflow:ellipsis; white-space:nowrap; color:var(--text-muted); }
  .action { cursor:pointer; }
  .compact-form input { min-width:0; flex:1; background:var(--bg-element); border:0; border-radius:4px; color:var(--text); padding:5px 7px; }
  .transcription { margin:4px 0 6px; color:var(--text-muted); font-size:11px; line-height:1.4; }
  .meeting-record { margin:4px 0; color:var(--text); font-size:11px; line-height:1.4; }
  .frame-preview { display:block; width:100%; max-height:180px; margin:6px 0 10px; object-fit:contain; border-radius:4px; background:var(--bg-element); }
  .playback-backdrop { position:fixed; inset:0; z-index:20; display:grid; place-items:center; padding:24px; background:rgb(0 0 0 / 72%); }
  .playback { display:flex; flex-direction:column; width:min(100%, 960px); max-height:calc(100vh - 48px); gap:12px; padding:16px; border:1px solid var(--border); border-radius:12px; background:var(--bg-secondary); }
  .playback-header, .playback-controls { display:flex; align-items:center; gap:8px; }
  .playback-header { justify-content:space-between; color:var(--text-muted); font-size:12px; }
  .playback-frame { display:grid; min-height:280px; place-items:center; overflow:hidden; border-radius:8px; background:#000; color:var(--text-muted); }
  .playback-frame img { display:block; max-width:100%; max-height:calc(100vh - 270px); object-fit:contain; }
  .playback-slider { width:100%; }
  .playback-controls { justify-content:center; }
  .playback-info { margin:0; color:var(--text-muted); font-size:12px; text-align:center; }

  @media (max-width: 820px) { .rewind-grid { grid-template-columns:1fr; } }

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
  @keyframes pulse { from { opacity:.55; } to { opacity:1; } }

</style>
