import { invoke } from "@tauri-apps/api/core";

export type RewindSession = {
  id: string;
  title: string;
  started_at: string;
  duration_secs: number;
  frame_count: number;
  app_name: string;
};

export type RewindCaptureResult = {
  observation_id: number | null;
  screenshot_path: string | null;
  captured_at: string;
  persisted: boolean;
};

export type Observation = {
  id?: number;
  app_bundle_id?: string;
  app_name?: string;
  window_title?: string;
  ocr_text?: string;
  screenshot_path?: string;
  audio_segment_id?: number;
  start_timestamp: string;
  end_timestamp?: string;
  duration_seconds: number;
};
export type TimelineSegment = {
  id: number;
  app_name?: string;
  preview_text?: string;
  start_timestamp: string;
  end_timestamp?: string;
  duration_seconds: number;
  segment_type: string;
  has_frame: boolean;
};
export type TranscriptionEntry = {
  id?: number;
  observation_id?: number;
  text: string;
  speaker_label?: string;
  confidence?: number;
  language?: string;
  created_at: string;
};
export type ActionItem = {
  id?: number;
  observation_id?: number;
  text: string;
  completed: boolean;
  priority?: string;
  source?: string;
  created_at: string;
};
export type GoalRecord = {
  id?: number;
  name: string;
  target?: number;
  current: number;
  unit?: string;
  deadline?: string;
  completed: boolean;
  created_at: string;
};
export type RewindStats = {
  total_observations: number;
  metadata_indexed_observations: number;
  ocr_indexed_observations: number;
  total_action_items: number;
  completed_action_items: number;
  total_goals: number;
  completed_goals: number;
};

export async function listRewindSessions(): Promise<RewindSession[]> {
  return invoke<RewindSession[]>("list_rewind_sessions");
}

export async function recordRewindSession(title: string, appName: string): Promise<string> {
  return invoke<string>("record_rewind_session", { title, appName });
}

export async function captureRewindFrame(
  appName?: string,
  windowTitle?: string,
  retentionDays?: number,
  appBundleId?: string,
): Promise<RewindCaptureResult> {
  return invoke<RewindCaptureResult>("capture_rewind_frame", {
    appName: appName ?? null,
    windowTitle: windowTitle ?? null,
    retentionDays: retentionDays ?? null,
    appBundleId: appBundleId ?? null,
  });
}

export async function getRewindFrame(observationId: number): Promise<string | null> {
  return invoke<string | null>("get_rewind_frame", { observationId });
}

export async function getRewindAudio(observationId: number): Promise<string | null> {
  return invoke<string | null>("get_rewind_audio", { observationId });
}

// --- Rewind Core ---
export async function insertObservation(obs: Observation): Promise<number> {
  return invoke("insert_observation", { obs });
}
export async function getTimeline(limit?: number, offset?: number): Promise<TimelineSegment[]> {
  return invoke("get_timeline", { limit: limit ?? 50, offset: offset ?? 0 });
}
export async function searchTimeline(query: string): Promise<TimelineSegment[]> {
  return invoke("search_timeline", { query });
}
export async function saveTranscription(entry: TranscriptionEntry): Promise<number> {
  return invoke("save_transcription", { entry });
}
export async function getTranscriptions(observationId: number): Promise<TranscriptionEntry[]> {
  return invoke("get_transcriptions", { observationId });
}
export async function createActionItem(item: ActionItem): Promise<number> {
  return invoke("create_action_item", { item });
}
export async function listActionItems(completed?: boolean): Promise<ActionItem[]> {
  return invoke("list_action_items", { completed: completed ?? null });
}
export async function toggleActionItem(id: number): Promise<void> {
  return invoke("toggle_action_item", { id });
}
export async function createRewindGoal(goal: GoalRecord): Promise<number> {
  return invoke("create_rewind_goal", { goal });
}
export async function listRewindGoals(): Promise<GoalRecord[]> {
  return invoke("list_rewind_goals");
}
export async function updateRewindGoalProgress(id: number, current: number, completed?: boolean): Promise<void> {
  return invoke("update_rewind_goal_progress", { id, current, completed: completed ?? false });
}
export async function getRewindStats(): Promise<RewindStats> {
  return invoke("get_rewind_stats");
}
