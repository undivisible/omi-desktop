import { invoke } from "@tauri-apps/api/core";
import { normalizeKnowledgeGraph, renderedKnowledgeGraph, shouldFetchCloudGraph } from "./knowledge-graph";
import { isMobileUserAgent, microphonePermissionGranted, requestMicrophonePermission } from "./runtime";
import { mobileCaptureActive, mobileCaptureLevel, startMobileCapture, stopMobileCapture } from "./mobile-audio";

export type ChatMessage = {
  sender: string;
  text: string;
  timestamp: string;
};

export type StoredChatThread = {
  id: string;
  title: string;
  updated_at: string;
  messages: ChatMessage[];
  pinned?: boolean;
  project_id?: string | null;
  personality?: string;
  is_companion?: boolean;
};

export type ProjectItem = {
  id: string;
  project_id: string;
  title: string;
  content: string;
  source_type: string;
  context_mode: "automatic" | "always" | "exclude";
  created_at: string;
  updated_at: string;
};

export type Project = {
  id: string;
  name: string;
  instructions?: string;
  created_at: string;
  updated_at: string;
  files: ProjectItem[];
  sources: ProjectItem[];
};

export type MemoryNode = {
  id: string;
  label: string;
  node_type: string;
  created_at?: string;
};

export type MemorySearchHit = {
  id: string;
  title: string;
  score: number;
};

export type MemorySource = {
  id: string;
  title: string;
  source_type: string;
  source: string;
  body: string;
  score: number;
};

export type AskMemoryInput = {
  query: string;
  model: string;
  apiKey: string;
  endpoint?: string;
};

export type AskMemoryResult = {
  answer: string;
  sources: MemorySource[];
  model: string;
};

export type MemoryEdge = {
  source: string;
  target: string;
  label: string;
  confidence?: number;
  created_at?: string;
  origin?: string;
};

export type OAuthStatus = "idle" | "pending" | "connected" | "failed";

export type ReleaseReadiness = {
  version: string;
  automaticUpdatesConfigured: boolean;
  message: string;
  manualDownloadUrl: string;
};

export type PermissionStatus = {
  microphone: boolean;
  screen: boolean;
  accessibility: boolean;
  files: boolean;
};

export type LocalProfile = {
  username: string;
  full_name: string;
  preferred_languages: string[];
  display_names: string[];
  name_suggestions: string[];
  language_suggestions: string[];
  scan: ScanSnapshot | null;
};

export type ScanSnapshot = {
  file_count: number;
  project_names: string[];
  applications: string[];
  technologies: string[];
  folders: string[];
  recent_files: string[];
  status: string;
};

export type SemanticIndexResult = { indexed: number; embedded: number; fallback: boolean; mode: "cloud" | "local" | "keyword"; status: string };
export type SemanticSearchHit = { path: string; snippet: string; score: number };

export type AppShortcut = {
  path: string;
  name: string;
  exists: boolean;
};

export type LangGraphSettings = {
  endpoint?: string;
  apiKey?: string;
  enabled?: boolean;
};

export type Settings = {
  name: string;
  languages: string[];
  provider: string;
  apiKey: string;
  endpoint: string;
  langgraph?: LangGraphSettings;
  notchMode: boolean;
  notchEnabled: boolean;
  overlayStyle?: "full" | "minimal" | "invisible";
  overlayOpacity?: number;
  overlayPosition?: "top-right" | "top-left" | "bottom-right" | "bottom-left";
  oauth: Record<string, OAuthStatus>;
  permissions: PermissionStatus;
  scan?: ScanSnapshot | null;
  providerKeys?: Record<string, { key: string; endpoint?: string; model?: string; embeddingModel?: string }>;
  excludedApps?: string[];
  transcriptionLanguage?: string;
  transcriptionAutoDetect?: boolean;
  transcriptionProvider?: "deepgram" | "mimo" | "whisper-openai" | "whisper-coreml";
  localSttModel?: string;
  localSttModelPath?: string;
  localSttUseGpu?: boolean;
  localSttDiarize?: boolean;
  localSttDiarizeModel?: string;
  listeningEnabled?: boolean;
  captureEnabled?: boolean;
  launchAtLogin?: boolean;
  systemPrompt?: string;
  chatModel?: string;
  recordShortcut?: string;
  recordShortcutMode?: "toggle" | "hold";
  agentShortcut?: string;
  agentShortcutMode?: "toggle" | "hold";
  audioDucking?: boolean;
  dictationAction?: "type" | "copy" | "none";
  mobileSystemPrompt?: string;
  /** manual | budget-auto (pick cheapest capable provider) */
  providerMode?: string;
  modelTiers?: Record<string, "fastest" | "balanced" | "smartest" | "cheapest">;
  taskModelTiers?: Record<string, "fastest" | "balanced" | "smartest" | "cheapest">;
  providerTierModels?: Record<string, Partial<Record<"fastest" | "balanced" | "smartest" | "cheapest", string | null>>>;
  batteryOptimization?: boolean;
  retentionDays?: number;
  vadGate?: boolean;
  customVocabulary?: string;
  dictationDictionary?: string;
  dictationContext?: boolean;
  dictationCleanup?: boolean;
  notificationsEnabled?: boolean;
  notificationFrequency?: string;
  focusNotifications?: boolean;
  taskNotifications?: boolean;
  memoryNotifications?: boolean;
  dailySummary?: boolean;
  summaryTime?: string;
  storeAudio?: boolean;
  privateCloudSync?: boolean;
  cloudMemorySyncEnabled?: boolean;
  workspaceDir?: string;
  onboarded?: boolean;
  aiConsentGiven?: boolean;
  acquisitionSource?: string;
  authToken?: string;
  firebaseEnabled?: boolean;
  firebaseProjectId?: string;
  firestoreEnabled?: boolean;
  /** soul.md-style personal context sections */
  soul?: Record<string, string>;
  customScanRoots?: string[];
  recordingQuality?: string;
  rewindStorageSize?: number;
  rewindCaptureInterval?: number;
  rewindExcludedApps?: string;
  rewindRetentionDays?: number;
  systemAudioCaptureMode?: "always" | "onlyDuringMeetings" | "never";
  computerUseEnabled?: boolean;
  cursorJiggleEnabled?: boolean;
  engine?: "direct" | "rotary";
  rotaryScope?: string;
  companionThreadId?: string;
  sidebarOrder?: string[];
  hiddenSidebarItems?: string[];
};

export const defaultSettings = (): Settings => ({
  name: "",
  languages: [],
  provider: "",
  apiKey: "",
  endpoint: "",
  notchMode: false,
  notchEnabled: true,
  overlayStyle: "full",
  overlayOpacity: 0.92,
  overlayPosition: "top-right",
  providerKeys: {},
  excludedApps: [],
  transcriptionLanguage: "English",
  transcriptionAutoDetect: true,
  transcriptionProvider: "deepgram",
  localSttModel: "base.en",
  localSttModelPath: "",
  localSttUseGpu: true,
  localSttDiarize: false,
  localSttDiarizeModel: "small.en-tdrz",
  listeningEnabled: false,
  captureEnabled: false,
  launchAtLogin: false,
  systemPrompt: "",
  chatModel: "gpt-4o-mini",
  recordShortcut: "⌘⇧R",
  recordShortcutMode: "toggle",
  agentShortcut: "⌘⇧A",
  agentShortcutMode: "hold",
  audioDucking: true,
  dictationAction: "type",
  mobileSystemPrompt: "",
  providerMode: "manual",
  batteryOptimization: true,
  retentionDays: 30,
  vadGate: true,
  customVocabulary: "",
  dictationDictionary: "",
  dictationContext: true,
  dictationCleanup: false,
  notificationsEnabled: true,
  notificationFrequency: "daily",
  focusNotifications: true,
  taskNotifications: true,
  memoryNotifications: true,
  dailySummary: false,
  summaryTime: "20:00",
  storeAudio: false,
  privateCloudSync: false,
  cloudMemorySyncEnabled: true,
  workspaceDir: "",
  onboarded: false,
  aiConsentGiven: false,
  acquisitionSource: "",
  authToken: "",
  firebaseEnabled: false,
  firebaseProjectId: "",
  firestoreEnabled: false,
  soul: {},
  customScanRoots: [] as string[],
  rewindCaptureInterval: 3,
  systemAudioCaptureMode: "onlyDuringMeetings",
  computerUseEnabled: false,
  cursorJiggleEnabled: false,
  engine: "direct",
  rotaryScope: "coding",
  langgraph: { endpoint: "http://localhost:8000", apiKey: "", enabled: false },
  sidebarOrder: [],
  hiddenSidebarItems: [],
  oauth: {
    openai: "idle",
    grok: "idle",
    anthropic: "idle",
  },
  permissions: {
    microphone: false,
    screen: false,
    accessibility: false,
    files: false,
  },
  scan: null,
});

function mergeSettings(raw: Partial<Settings>): Settings {
  const base = defaultSettings();
  return {
    ...base,
    ...raw,
    oauth: { ...base.oauth, ...(raw.oauth ?? {}) },
    providerKeys: { ...(base.providerKeys ?? {}), ...(raw.providerKeys ?? {}) },
    permissions: { ...base.permissions, ...(raw.permissions ?? {}) },
    langgraph: { ...base.langgraph, ...(raw.langgraph ?? {}) },
  };
}

export async function getUsername(): Promise<string> {
  return invoke<string>("get_username");
}

export async function getSettings(): Promise<Settings> {
  const raw = await invoke<string>("get_settings");
  try {
    return mergeSettings(JSON.parse(raw || "{}"));
  } catch {
    return defaultSettings();
  }
}

export type AuthSessionStatus = {
  phase: "authenticated" | "recovery_required" | "signed_out";
  uid: string | null;
  email: string | null;
  display_name: string | null;
};

export type UserSubscription = {
  subscription: {
    plan: string;
    status: "active" | "inactive";
    current_period_end?: number | null;
    cancel_at_period_end?: boolean;
  };
  transcription_seconds_used: number;
  transcription_seconds_limit: number;
  words_transcribed_used: number;
  words_transcribed_limit: number;
  insights_gained_used: number;
  insights_gained_limit: number;
  show_subscription_ui: boolean;
  managed_mimo?: boolean;
};

export type TrialMetadata = {
  trial_remaining_seconds: number;
  trial_expired: boolean;
  plan_after_trial: string;
};

export async function restoreAuthSession(): Promise<AuthSessionStatus> {
  return invoke<AuthSessionStatus>("restore_auth_session");
}

export async function firebaseSignInWithEmailPassword(email: string, password: string): Promise<AuthSessionStatus> {
  return invoke<AuthSessionStatus>("firebase_sign_in_with_email_password", { email, password });
}

export async function firebaseSignUpWithEmailPassword(email: string, password: string): Promise<AuthSessionStatus> {
  return invoke<AuthSessionStatus>("firebase_sign_up_with_email_password", { email, password });
}

export async function currentAuthToken(): Promise<string | null> {
  return invoke<string | null>("current_auth_token");
}

export async function readChatAttachment(path: string): Promise<string> {
  return invoke<string>("read_chat_attachment", { path });
}

export async function saveSettings(settings: Settings): Promise<void> {
  await invoke("save_settings", { settings: JSON.stringify(settings) });
}

export async function enableNotchMode(): Promise<void> {
  await invoke("enable_notch_mode");
}

export async function disableNotchMode(): Promise<void> {
  await invoke("disable_notch_mode");
}

export async function showMeetingOverlay(): Promise<void> {
  await invoke("show_meeting_overlay");
}

export async function hideMeetingOverlay(): Promise<void> {
  await invoke("hide_meeting_overlay");
}

export async function toggleMeetingOverlayClickThrough(clickThrough: boolean): Promise<void> {
  await invoke("toggle_meeting_overlay_click_through", { clickThrough });
}

export async function moveMeetingOverlay(dx: number, dy: number): Promise<void> {
  await invoke("move_meeting_overlay", { dx, dy });
}

export async function moveMeetingOverlayToPreset(
  preset: "top-right" | "top-left" | "bottom-right" | "bottom-left",
): Promise<void> {
  await invoke("move_meeting_overlay_to_preset", { preset });
}

export async function emergencyErase(quit = false): Promise<void> {
  await invoke("emergency_erase", { quit });
}

export async function getMeetingProfile(): Promise<string> {
  return invoke<string>("get_meeting_profile");
}

export async function setMeetingProfile(profile: string): Promise<string> {
  return invoke<string>("set_meeting_profile", { profile });
}

export type LocalSttModel = {
  name: string;
  size: number;
  downloaded: boolean;
};

export async function listLocalSttModels(): Promise<LocalSttModel[]> {
  return invoke<LocalSttModel[]>("list_local_stt_models");
}

export async function downloadLocalSttModel(name: string): Promise<string> {
  return invoke<string>("download_local_stt_model", { name });
}

export async function deleteLocalSttModel(name: string): Promise<void> {
  await invoke("delete_local_stt_model", { name });
}

export async function prepareLocalDiarization(name?: string): Promise<string> {
  return invoke<string>("prepare_local_diarization", { name: name ?? null });
}

export async function disableLocalDiarization(name?: string): Promise<void> {
  await invoke("disable_local_diarization", { name: name ?? null });
}

export async function isLocalDiarizationReady(name?: string): Promise<boolean> {
  return invoke<boolean>("is_local_diarization_ready", { name: name ?? null });
}

export async function getPermissionStatus(fallback?: PermissionStatus): Promise<PermissionStatus> {
  if (isMobileUserAgent()) {
    const microphone = await microphonePermissionGranted();
    return {
      microphone: microphone ?? fallback?.microphone ?? false,
      screen: false,
      accessibility: false,
      files: false,
    };
  }
  return invoke<PermissionStatus>("get_permission_status");
}

export async function openPermissionPane(kind: keyof PermissionStatus | string): Promise<void> {
  await invoke("open_permission_pane", { kind });
}

export async function requestPermissionPrompt(
  kind: keyof PermissionStatus | string,
): Promise<PermissionStatus> {
  if (isMobileUserAgent() && kind === "microphone") {
    return {
      microphone: await requestMicrophonePermission(),
      screen: false,
      accessibility: false,
      files: false,
    };
  }
  return invoke<PermissionStatus>("request_permission_prompt", { kind });
}

export async function getAppShortcut(): Promise<AppShortcut> {
  return invoke<AppShortcut>("get_app_shortcut");
}

export async function revealAppInFinder(): Promise<AppShortcut> {
  return invoke<AppShortcut>("reveal_app_in_finder");
}

export async function makeSettingsDragAlias(): Promise<AppShortcut> {
  return invoke<AppShortcut>("make_settings_drag_alias");
}

export async function verifyApiKey(provider: string, key: string): Promise<boolean> {
  // optional key path under OAuth step
  try {
    return await invoke<boolean>("verify_api_key", { provider, key });
  } catch {
    return key.trim().length > 8;
  }
}

export async function listProviderModels(provider: string, apiKey?: string, endpoint?: string): Promise<string[]> {
  return invoke<string[]>("list_provider_models", { provider, apiKey, endpoint });
}

export async function scanFiles(): Promise<ScanSnapshot> {
  return invoke<ScanSnapshot>("scan_files");
}

export async function indexFiles(): Promise<number> {
  return invoke<number>("index_files");
}

export async function indexWorkspaceEmbeddings(provider: string, apiKey?: string, endpoint?: string, model?: string): Promise<SemanticIndexResult> {
  return invoke<SemanticIndexResult>("index_workspace_embeddings", { provider, apiKey, endpoint, model });
}

export async function searchWorkspaceEmbeddings(query: string, provider: string, apiKey?: string, endpoint?: string, model?: string): Promise<SemanticSearchHit[]> {
  return invoke<SemanticSearchHit[]>("search_workspace_embeddings", { query, provider, apiKey, endpoint, model });
}

export async function getLastScan(): Promise<ScanSnapshot | null> {
  return invoke<ScanSnapshot | null>("get_last_scan");
}

export async function scanWorkspaceDepth(depth: number): Promise<ScanSnapshot> {
  return invoke<ScanSnapshot>("get_scan_depth", { depth });
}

export async function getCachedScan(): Promise<ScanSnapshot> {
  return invoke<ScanSnapshot>("get_cached_scan");
}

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
): Promise<RewindCaptureResult> {
  return invoke<RewindCaptureResult>("capture_rewind_frame", {
    appName: appName ?? null,
    windowTitle: windowTitle ?? null,
    retentionDays: retentionDays ?? null,
  });
}

export async function getRewindFrame(observationId: number): Promise<string | null> {
  return invoke<string | null>("get_rewind_frame", { observationId });
}

export async function getRewindAudio(observationId: number): Promise<string | null> {
  return invoke<string | null>("get_rewind_audio", { observationId });
}

export async function startOAuth(provider: string): Promise<string> {
  return invoke<string>("start_oauth", { provider });
}

export async function disconnectOAuth(provider: string): Promise<void> {
  await invoke("disconnect_oauth", { provider });
}

export async function pollOAuth(provider: string): Promise<OAuthStatus> {
  const s = await invoke<string>("poll_oauth", { provider });
  return (String(s).toLowerCase() as OAuthStatus) || "idle";
}

export async function getOAuthStatus(): Promise<Record<string, OAuthStatus>> {
  const raw = await invoke<Record<string, string>>("get_oauth_status");
  const out: Record<string, OAuthStatus> = {};
  for (const [k, v] of Object.entries(raw || {})) {
    out[k] = String(v).toLowerCase() as OAuthStatus;
  }
  return out;
}

export async function markOAuthConnected(provider: string): Promise<OAuthStatus> {
  const s = await invoke<string>("mark_oauth_connected", { provider });
  return String(s).toLowerCase() as OAuthStatus;
}

export async function getOAuthError(provider: string): Promise<string | null> {
  return invoke<string | null>("get_oauth_error", { provider });
}

export async function oauthHasTokens(provider: string): Promise<boolean> {
  return invoke<boolean>("oauth_has_tokens", { provider });
}

/** Claude: paste setup-token / API key when browser OAuth is not available. */
export async function connectAnthropicSetupToken(token: string): Promise<OAuthStatus> {
  const s = await invoke<string>("connect_anthropic_setup_token", { token });
  return String(s).toLowerCase() as OAuthStatus;
}

/** Paste Grok/OpenAI auth code when provider shows a finish-sign-in code. */
export async function submitOAuthCode(provider: string, code: string): Promise<OAuthStatus> {
  const s = await invoke<string>("submit_oauth_code", { provider, code });
  return String(s).toLowerCase() as OAuthStatus;
}


export async function getChatThreads(): Promise<StoredChatThread[]> {
  return invoke<StoredChatThread[]>("get_chat_threads");
}

export async function createChatThread(id: string, title: string, isCompanion = false): Promise<void> {
  await invoke("create_chat_thread", { id, title, isCompanion });
}

export async function renameChatThread(id: string, title: string): Promise<void> {
  await invoke("rename_chat_thread", { id, title });
}

export async function archiveChatThread(id: string): Promise<void> {
  await invoke("archive_chat_thread", { id });
}

export async function deleteChatThread(id: string): Promise<void> {
  await invoke("delete_chat_thread", { id });
}

export async function setChatThreadPinned(id: string, pinned: boolean): Promise<void> {
  await invoke("set_chat_thread_pinned", { id, pinned });
}

export async function setChatThreadPersonality(id: string, personality: string): Promise<void> {
  await invoke("set_chat_thread_personality", { id, personality });
}

export async function listProjects(): Promise<Project[]> {
  return invoke<Project[]>("list_projects");
}

export async function createProject(id: string, name: string, instructions = ""): Promise<void> {
  await invoke("create_project", { id, name, instructions });
}

export async function linkProjectChat(projectId: string, threadId: string): Promise<void> {
  await invoke("link_project_chat", { projectId, threadId });
}

export async function setProjectInstructions(projectId: string, instructions: string): Promise<void> {
  await invoke("set_project_instructions", { id: projectId, instructions });
}

export async function setProjectItemContextMode(id: string, contextMode: ProjectItem["context_mode"]): Promise<void> {
  await invoke("set_project_item_context_mode", { id, contextMode });
}

export async function addProjectFiles(projectId: string, files: Array<{ id: string; name: string; content: string }>): Promise<void> {
  await invoke("add_project_files", { projectId, files });
}

export async function searchMemories(query: string, limit = 24): Promise<MemorySearchHit[]> {
  return invoke<MemorySearchHit[]>("search_memories", { query, limit });
}

export async function searchMemorySources(query: string, limit = 16): Promise<MemorySource[]> {
  return invoke<MemorySource[]>("search_memory_sources", { query, limit });
}

export async function askMemory(input: AskMemoryInput): Promise<AskMemoryResult> {
  return invoke<AskMemoryResult>("ask_memory", { input });
}

export async function searchLocalEmails(query: string, limit = 16): Promise<MemorySource[]> {
  return invoke<MemorySource[]>("search_local_emails", { query, limit });
}

export async function searchWorkspaceFiles(query: string, limit = 16): Promise<MemorySource[]> {
  return invoke<MemorySource[]>("search_workspace_files", { query, limit });
}

export async function researchGraph(query: string, limit = 32): Promise<[MemoryNode[], MemoryEdge[]]> {
  return invoke<[MemoryNode[], MemoryEdge[]]>("research_graph", { query, limit });
}

export async function getMemoryGraph(authToken?: string): Promise<[MemoryNode[], MemoryEdge[]]> {
  const graph = await invoke<[MemoryNode[], MemoryEdge[]]>("get_memory_graph");
  if (!shouldFetchCloudGraph(graph[0], authToken)) return renderedKnowledgeGraph(graph[0], graph[1]);
  try {
    return normalizeKnowledgeGraph(await omiApiGet("v1/knowledge-graph", authToken));
  } catch {
    return renderedKnowledgeGraph(graph[0], graph[1]);
  }
}

export async function getGraphPagerank(): Promise<Array<[string, number]>> {
  return invoke<Array<[string, number]>>("get_graph_pagerank");
}

export async function getGraphCommunities(): Promise<Array<[string, number]>> {
  return invoke<Array<[string, number]>>("get_graph_communities");
}


export async function getLocalProfile(includeScan = false): Promise<LocalProfile> {
  return invoke<LocalProfile>("get_local_profile", { includeScan });
}


export async function setNotchExpanded(expanded: boolean): Promise<void> {
  try {
    await invoke("set_notch_expanded", { expanded });
  } catch {
    /* optional during browser preview */
  }
}

export async function setNotchComposing(composing: boolean): Promise<void> {
  // Compatibility command: native path keeps the open size fixed while typing.
  try {
    await invoke("set_notch_composing", { composing });
  } catch {}
}


export async function getMemoryPath(): Promise<string> {
  return invoke<string>("get_memory_path");
}


export async function getInstalledApps(): Promise<string[]> {
  return invoke<string[]>("get_installed_apps");
}


export type ChatCompletionRequest = {
  threadId: string;
  messages: { role: string; content: string }[];
  model: string;
  apiKey: string;
  endpoint?: string;
  stream?: boolean;
  engine?: "direct" | "rotary";
  computerUse?: boolean;
  systemPrompt?: string;
  projectId?: string;
};

export async function chatCompletion(req: ChatCompletionRequest): Promise<{ content: string; model: string }> {
  return invoke("chat_completion", { input: req });
}

export type LangGraphChatRequest = {
  messages: { role: string; content: string }[];
  threadId?: string;
};

export type LangGraphChatResponse = { status: string; content?: string };

export async function langgraphChat(req: LangGraphChatRequest): Promise<LangGraphChatResponse> {
  return invoke<LangGraphChatResponse>("langgraph_chat", req);
}

export async function checkScreenPermission(): Promise<boolean> {
  return invoke("check_screen_permission");
}

export async function requestScreenPermission(): Promise<boolean> {
  return invoke("request_screen_permission");
}

export async function getAudioLevel(): Promise<number> {
  if (isMobileUserAgent()) return mobileCaptureLevel();
  return invoke("get_audio_level");
}

export type CaptureStatus = {
  microphone: boolean;
  system_audio_requested: boolean;
  system_audio_capturing: boolean;
  system_audio_message: string | null;
};

export async function getCaptureStatus(): Promise<CaptureStatus> {
  if (isMobileUserAgent()) {
    return { microphone: mobileCaptureActive(), system_audio_requested: false, system_audio_capturing: false, system_audio_message: null };
  }
  return invoke("get_capture_status");
}

export async function startCapture(): Promise<void> {
  if (isMobileUserAgent()) return startMobileCapture();
  return invoke("start_capture");
}

export async function stopCapture(): Promise<void> {
  if (isMobileUserAgent()) return stopMobileCapture();
  return invoke("stop_capture");
}

export async function isRecording(): Promise<boolean> {
  if (isMobileUserAgent()) return mobileCaptureActive();
  return invoke("is_recording");
}

export async function checkBackendHealth(url: string): Promise<boolean> {
  return invoke("check_backend_health", { url });
}

export async function setLaunchAtLogin(enable: boolean): Promise<void> {
  return invoke("set_launch_at_login", { enable });
}

export type ConnectorImportResult = { source_count: number; memory_count: number; message: string };

export async function importMemoryLog(source: string, rawText: string): Promise<ConnectorImportResult> {
  return invoke<ConnectorImportResult>("import_memory_log", { source, rawText });
}

export async function importCalendarEvents(daysBack = 365, daysForward = 30): Promise<ConnectorImportResult> {
  return invoke<ConnectorImportResult>("import_calendar_events", { daysBack, daysForward });
}

export async function listCalendarEvents(daysBack?: number, daysForward?: number): Promise<CalendarEvent[]> {
  return invoke<CalendarEvent[]>("list_calendar_events", { daysBack: daysBack ?? null, daysForward: daysForward ?? null });
}

export async function createNoteFromCalendarEvent(slug: string): Promise<VaultNote> {
  return invoke<VaultNote>("create_note_from_calendar_event", { slug });
}

export async function importAppleNotes(selectedFolder?: string, limit = 200): Promise<ConnectorImportResult> {
  return invoke<ConnectorImportResult>("import_apple_notes", { selectedFolder: selectedFolder || null, limit });
}

export async function importGmailAtom(
  maxResults = 50,
  allowBrowserCookieAccess = false,
): Promise<ConnectorImportResult> {
  return invoke<ConnectorImportResult>("import_gmail_atom", {
    maxResults,
    allowBrowserCookieAccess,
  });
}

export async function omiApiGet<T = unknown>(endpoint: string, authToken?: string): Promise<T> {
  return invoke<T>("omi_api_get", { endpoint, authToken: authToken || null });
}

export type TranslateTextParams = {
  text: string;
  targetLang: string;
  sourceLang?: string;
  authToken?: string;
  providerApiKey?: string;
  providerEndpoint?: string;
  providerModel?: string;
};

export async function translateText(params: TranslateTextParams): Promise<string> {
  return invoke<string>("translate_text", {
    text: params.text,
    targetLang: params.targetLang,
    sourceLang: params.sourceLang ?? null,
    authToken: params.authToken ?? null,
    providerApiKey: params.providerApiKey ?? null,
    providerEndpoint: params.providerEndpoint ?? null,
    providerModel: params.providerModel ?? null,
  });
}

export async function setAppEnabled(appId: string, enabled: boolean, authToken: string): Promise<void> {
  await invoke("set_app_enabled", { appId, enabled, authToken });
}

export async function getUserSubscription(authToken: string): Promise<UserSubscription> {
  return omiApiGet<UserSubscription>("v1/users/me/subscription", authToken);
}

export async function getTrialMetadata(authToken: string): Promise<TrialMetadata> {
  return omiApiGet<TrialMetadata>("v1/users/me/trial", authToken);
}

export async function createCustomerPortalSession(authToken: string): Promise<string> {
  return invoke<string>("create_customer_portal_session", { authToken });
}

export type CrispOperatorMessage = { text: string; timestamp: number; from: string };
export type CrispUnreadResponse = { unread_count: number; messages: CrispOperatorMessage[] };

export async function getCrispUnread(authToken: string, since?: number): Promise<CrispUnreadResponse> {
  return invoke("get_crisp_unread", { authToken, since });
}

export type CloudSyncJobStatus = {
  job_id: string;
  status: string;
  total_segments: number;
  processed_segments: number;
  successful_segments: number;
  failed_segments: number;
  error: string | null;
};

export async function getCloudSyncJobStatus(jobId: string, authToken: string): Promise<CloudSyncJobStatus> {
  return invoke("get_cloud_sync_job_status", { jobId, authToken });
}

export type LocalWalStatus = "pending" | "synced" | "failed";

export type LocalWalEntry = {
  id: string;
  conversation_id: string | null;
  title: string;
  transcript: string;
  segments: string;
  segment_count: number;
  source: string;
  status: LocalWalStatus;
  job_id: string | null;
  created_at: number;
  synced_at: number | null;
};

export function stageLocalTranscript(
  title: string,
  transcript: string,
  segments: string,
  segmentCount: number,
  conversationId?: string,
): Promise<LocalWalEntry> {
  return invoke("stage_local_transcript", {
    title,
    transcript,
    segments,
    segmentCount,
    conversationId: conversationId || null,
  });
}

export function listLocalWalEntries(): Promise<LocalWalEntry[]> {
  return invoke("list_local_wal_entries");
}

export function syncLocalWal(): Promise<LocalWalEntry[]> {
  return invoke("sync_local_wal");
}

export function reconcileLocalWal(): Promise<LocalWalEntry[]> {
  return invoke("reconcile_local_wal");
}


export type Conversation = {
  id: string;
  title: string;
  started_at: string;
  ended_at: string | null;
  duration_secs: number;
  speaker_count: number;
  status: string;
  source: string;
  snippet?: string;
  score?: number;
};

export type ConversationSegment = {
  id: number;
  speaker_index: number;
  speaker_label: string | null;
  text: string;
  start_secs: number;
  end_secs: number | null;
  is_user: boolean;
  person_id: string | null;
};

export async function listConversations(limit = 50): Promise<Conversation[]> {
  return invoke<Conversation[]>("list_conversations", { limit });
}

export async function searchConversations(query: string, startedOn?: string, limit = 50): Promise<Conversation[]> {
  return invoke<Conversation[]>("search_conversations", { query, startedOn: startedOn || null, limit });
}

export async function getConversation(id: string): Promise<Conversation | null> {
  return invoke<Conversation | null>("get_conversation", { id });
}

export async function getConversationSegments(id: string): Promise<ConversationSegment[]> {
  return invoke<ConversationSegment[]>("get_conversation_segments", { id });
}

export async function finalizeConversation(id: string, title: string): Promise<void> {
  return invoke("finalize_conversation", { id, title });
}

export async function deleteConversation(id: string): Promise<void> {
  return invoke("delete_conversation", { id });
}

export async function updateConversationSegment(conversationId: string, segmentId: number, text: string): Promise<void> {
  return invoke("update_conversation_segment", { conversationId, segmentId, text });
}

export async function renameConversationSpeaker(conversationId: string, speakerIndex: number, label: string): Promise<void> {
  return invoke("rename_conversation_speaker", { conversationId, speakerIndex, label });
}

export async function startNewConversation(source?: string): Promise<Conversation> {
  return invoke<Conversation>("start_new_conversation", { source: source || null });
}

// --- Focus ---

export type FocusSession = {
  id: number;
  name: string;
  started_at: string;
  ended_at: string | null;
  duration_secs: number | null;
  app_tracked: string[];
  note: string;
};

export type FocusActivity = {
  name: string;
  window_title: string | null;
};

export function openFocusSession(sessions: FocusSession[]): FocusSession | undefined {
  return sessions.find((session) => session.ended_at === null);
}

export async function listFocusSessions(limit?: number): Promise<FocusSession[]> {
  return invoke<FocusSession[]>("list_focus_sessions", { limit: limit ?? null });
}
export async function startFocusSession(name: string, appTracked?: string[]): Promise<FocusSession> {
  return invoke<FocusSession>("start_focus_session", { name, app_tracked: appTracked || [] });
}
export async function endFocusSession(id: number): Promise<FocusSession> {
  return invoke<FocusSession>("end_focus_session", { id });
}
export async function getFocusStats(): Promise<[number, number]> {
  return invoke<[number, number]>("get_focus_stats");
}
export async function pollFocusActivity(id: number): Promise<FocusActivity | null> {
  return invoke<FocusActivity | null>("poll_focus_activity", { id });
}

// --- Insights ---

export type Insight = {
  id: string;
  insight: string;
  headline?: string;
  reasoning?: string;
  category: string;
  source_app: string;
  confidence: number;
  context_summary: string;
  current_activity: string;
  created_at: string;
  is_read: boolean;
  is_dismissed: boolean;
};

export type ProactiveEvent = {
  id: string;
  kind: "task" | "memory" | "appointment" | "note" | "email" | "reminder";
  title: string;
  detail: string;
};

export async function listInsights(): Promise<Insight[]> {
  return invoke<Insight[]>("list_insights");
}
export async function dismissInsight(id: string): Promise<void> {
  return invoke("dismiss_insight", { id });
}
export async function markInsightRead(id: string): Promise<void> {
  return invoke("mark_insight_read", { id });
}
export async function markAllInsightsRead(): Promise<void> {
  return invoke("mark_all_insights_read");
}
export async function deleteInsight(id: string): Promise<void> {
  return invoke("delete_insight", { id });
}
export async function clearAllInsights(): Promise<void> {
  return invoke("clear_all_insights");
}
export async function getInsightStats(): Promise<[number, number]> {
  return invoke<[number, number]>("insight_stats");
}

// --- Live Notes ---

export type LiveNote = {
  id: number;
  text: string;
  source: string;
  created_at: string;
};

export async function listLiveNotes(limit?: number): Promise<LiveNote[]> {
  return invoke<LiveNote[]>("list_live_notes", { limit });
}
export async function createLiveNote(text: string, source?: string): Promise<LiveNote> {
  return invoke<LiveNote>("create_live_note", { text, source });
}
export async function deleteLiveNote(id: number): Promise<void> {
  return invoke("delete_live_note", { id });
}

export async function updateLiveNote(id: number, text: string): Promise<void> {
  return invoke("update_live_note", { id, text });
}
export async function searchLiveNotes(query: string, limit?: number): Promise<LiveNote[]> {
  return invoke<LiveNote[]>("search_live_notes", { query, limit });
}

export type NoteTreeItem = {
  path: string;
  title: string;
  summary: string;
  source: string;
  created_at: string;
  updated_at: string;
};

export type VaultNote = {
  path: string;
  title: string;
  body: string;
  summary: string;
  source: string;
  created_at: string;
  updated_at: string;
};

export type NoteOverwriteProposal = {
  path: string;
  title: string;
  expected_old_body: string;
  proposed_body: string;
  summary: string;
  diff: string;
};

export type NoteSearchHit = {
  note: NoteTreeItem;
  score: number;
};

export type CalendarEvent = {
  slug: string;
  title: string;
  start: string;
  end: string;
  body: string;
};

export async function listNotesTree(): Promise<NoteTreeItem[]> {
  return invoke<NoteTreeItem[]>("list_notes_tree");
}

export async function getNote(path: string): Promise<VaultNote> {
  return invoke<VaultNote>("get_note", { path });
}

export async function createNote(path: string, title: string, body = "", summary?: string): Promise<VaultNote> {
  return invoke<VaultNote>("create_note", { path, title, body, summary, source: "manual" });
}

export async function renameNote(path: string, title: string): Promise<VaultNote> {
  return invoke<VaultNote>("rename_note", { path, title });
}

export async function moveNote(oldPath: string, newPath: string): Promise<VaultNote> {
  return invoke<VaultNote>("move_note", { oldPath, newPath });
}

export async function summarizeNote(path: string): Promise<string> {
  return invoke<string>("summarize_note", { path });
}

export async function extractNoteTasks(path: string): Promise<string[]> {
  return invoke<string[]>("extract_note_tasks", { path });
}

export async function proposeNoteOverwrite(path: string, body: string, summary?: string): Promise<NoteOverwriteProposal> {
  return invoke<NoteOverwriteProposal>("propose_note_overwrite", { path, body, summary });
}

export async function applyNoteOverwrite(path: string, expectedOldBody: string, body: string, summary?: string): Promise<VaultNote> {
  return invoke<VaultNote>("apply_note_overwrite", { path, expectedOldBody, body, summary });
}

export async function searchNotes(query: string, limit?: number): Promise<NoteSearchHit[]> {
  return invoke<NoteSearchHit[]>("search_notes", { query, limit });
}

export type AssistantConfig = {
  name: string;
  enabled: boolean;
  schedule_seconds: number | null;
  config_json: string | null;
  last_run_at: string | null;
  run_count: number;
};
export type AssistantResult = {
  assistant: string;
  output_json: string | null;
  error: string | null;
  duration_ms: number;
  created_at: string;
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
export type MeetingBrief = {
  title: string;
  context: string[];
  people: string[];
  research?: string[];
  summary?: string;
};
export type MeetingRecord = { id?: number; observation_id: number; kind: "note" | "decision"; text: string; created_at: string };
export type MeetingInsight = { kind: "response" | "action" | "decision"; text: string; source_text: string };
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

export type BtDevice = {
  id: string;
  name: string;
  type: string;
  rssi: number;
  model_number?: string;
  firmware_revision?: string;
  hardware_revision?: string;
  manufacturer_name?: string;
  connected: boolean;
};
export type BleScanState = {
  is_scanning: boolean;
  devices: BtDevice[];
  bluetooth_state: string;
};
export type CharacteristicRead = {
  service_uuid: string;
  characteristic_uuid: string;
  data?: string;
  error?: string;
};
export type StorageTransferChunk = { device_id: string; data: string };
export type WifiSyncSetupResult = { success: boolean; errorCode?: number; errorMessage?: string };
export type WifiSyncStatus = { device_id: string; status: number };
// --- Keychain ---
export async function kcSet(service: string, account: string, password: string): Promise<void> {
  return invoke("kc_set", { service, account, password });
}
export async function kcGet(service: string, account: string): Promise<string | null> {
  return invoke("kc_get", { service, account });
}
export async function kcDel(service: string, account: string): Promise<void> {
  return invoke("kc_del", { service, account });
}

export async function wipeTauriData(): Promise<void> {
  return invoke("wipe_tauri_data");
}

// --- Tasks ---
export type Task = {
  id: string;
  title: string;
  description: string;
  category: string;
  status: string;
  priority: string;
  due_date: string | null;
  tags: string[];
  created_at: string;
  updated_at: string;
  source?: string;
};

export async function listTasks(filter?: "incomplete" | "complete"): Promise<Task[]> {
  return invoke("list_tasks", { filter: filter || null });
}
export async function listProactiveEvents(): Promise<ProactiveEvent[]> {
  return invoke("list_proactive_events");
}
export async function createTask(
  title: string,
  category?: string,
  priority?: string,
  dueDate?: string,
  tags?: string[]
): Promise<Task> {
  return invoke("create_task", { title, category, priority, dueDate, tags });
}
export async function toggleTask(id: string): Promise<Task> {
  return invoke("toggle_task", { id });
}
export async function updateTask(
  id: string,
  title?: string,
  description?: string,
  category?: string,
  priority?: string,
  dueDate?: string
): Promise<Task> {
  return invoke("update_task", { id, title, description, category, priority, dueDate });
}
export async function deleteTask(id: string): Promise<void> {
  return invoke("delete_task", { id });
}
export async function getTaskStats(): Promise<[number, number, number]> {
  return invoke("task_stats");
}

// --- Chat Drafts ---
export async function saveChatDraft(threadId: string, text: string): Promise<void> {
  return invoke("save_chat_draft", { threadId, text });
}
export async function loadChatDraft(threadId: string): Promise<string | null> {
  return invoke("load_chat_draft", { threadId });
}
export async function listChatDrafts(): Promise<[string, string, string][]> {
  return invoke("list_chat_drafts");
}
export async function deleteChatDraft(threadId: string): Promise<void> {
  return invoke("delete_chat_draft", { threadId });
}

// --- Dream cycle ---
export async function runDreamCycle(): Promise<string> {
  return invoke("run_dream_cycle");
}

export async function startBrowserExtensionRelay(): Promise<void> {
  return invoke("start_browser_extension_relay");
}

export async function stopBrowserExtensionRelay(): Promise<void> {
  return invoke("stop_browser_extension_relay");
}

export async function browserExtensionRelayStatus(): Promise<boolean> {
  return invoke("browser_extension_relay_status");
}

// --- Computer use (rs_peekaboo) ---

export type ScreenshotResult = { path: string; bytes: number; mime_type: string; mode: string };

export async function computerUseScreenshot(mode?: string, path?: string): Promise<ScreenshotResult> {
  return invoke<ScreenshotResult>("computer_use_screenshot", { mode: mode ?? "screen", path });
}

export async function computerUseDoctor(): Promise<unknown> {
  return invoke("computer_use_doctor");
}

// --- Meeting screen capture (vision) ---

export type CapturableWindow = {
  id: number;
  owner: string;
  title: string | null;
  x: number;
  y: number;
  width: number;
  height: number;
};

export type ScreenInsight = { kind: string; text: string };

export async function captureMeetingScreen(): Promise<string> {
  return invoke<string>("capture_meeting_screen");
}

export async function captureWindowById(windowId: number): Promise<string> {
  return invoke<string>("capture_window_by_id", { windowId });
}

export async function listCapturableWindows(): Promise<CapturableWindow[]> {
  return invoke<CapturableWindow[]>("list_capturable_windows");
}

export async function analyzeMeetingScreen(base64: string, profile: string): Promise<ScreenInsight[]> {
  return invoke<ScreenInsight[]>("analyze_meeting_screen", { base64, profile });
}

export async function startMeetingScreenCapture(intervalSecs?: number, profile?: string): Promise<void> {
  await invoke("start_meeting_screen_capture", { intervalSecs: intervalSecs ?? null, profile: profile ?? null });
}

export async function stopMeetingScreenCapture(): Promise<void> {
  await invoke("stop_meeting_screen_capture");
}

export async function meetingScreenCaptureStatus(): Promise<boolean> {
  return invoke<boolean>("meeting_screen_capture_status");
}

// --- Rotary (rx4) ---

export async function rotaryPrompt(apiKey: string, model: string, prompt: string): Promise<string> {
  return invoke("rotary_prompt", { apiKey, model, prompt });
}

export async function rotaryTools(): Promise<unknown> {
  return invoke("rotary_tools");
}

export type ExtractionReport = { entities_added: number; relationships_added: number; skipped: number };

export async function extractKnowledge(text: string): Promise<ExtractionReport> {
  return invoke<ExtractionReport>("extract_knowledge", { text });
}

// --- Insight ML ---
export async function analyzeInsights(): Promise<number> {
  return invoke("analyze_insights");
}

export async function analyzeInsightsAi(): Promise<number> {
  return invoke("analyze_insights_ai");
}

// --- STT ---
export async function sttStart(apiKey: string, vadGate?: boolean): Promise<void> {
  return invoke("stt_start", { apiKey, vadGate });
}

export async function sttTranscript(): Promise<string> {
  return invoke("stt_transcript");
}

export async function sttStop(): Promise<void> {
  return invoke("stt_stop");
}

export async function listeningStart(apiKey: string, systemAudioCaptureMode?: Settings["systemAudioCaptureMode"], vadGate?: boolean): Promise<void> {
  if (isMobileUserAgent()) {
    await startMobileCapture();
    try {
      await sttStart(apiKey, vadGate);
    } catch (error) {
      await stopMobileCapture();
      throw error;
    }
    return;
  }
  return invoke("listening_start", { apiKey, systemAudioCaptureMode, vadGate });
}

export async function listeningStop(): Promise<void> {
  if (isMobileUserAgent()) {
    await sttStop();
    return stopMobileCapture();
  }
  return invoke("listening_stop");
}

export async function dictationStart(apiKey: string, vadGate?: boolean, audioDucking?: boolean, context?: boolean): Promise<void> {
  return invoke("dictation_start", { apiKey, vadGate, audioDucking, context });
}

export async function dictationStop(cleanup = true): Promise<string> {
  return invoke<string>("dictation_stop", { cleanup });
}

export async function typeText(text: string): Promise<void> {
  return invoke("type_text", { text });
}

export async function meetingStart(apiKey: string, title: string, systemAudioCaptureMode?: Settings["systemAudioCaptureMode"], vadGate?: boolean): Promise<void> {
  if (isMobileUserAgent()) await startMobileCapture();
  try {
    await invoke("meeting_start", { apiKey, title, systemAudioCaptureMode, vadGate });
  } catch (error) {
    if (isMobileUserAgent()) await stopMobileCapture();
    throw error;
  }
}

export async function meetingStop(): Promise<void> {
  await invoke("meeting_stop");
  if (isMobileUserAgent()) await stopMobileCapture();
}

export async function meetingCaptureFrame(title: string, retentionDays?: number): Promise<RewindCaptureResult> {
  return invoke<RewindCaptureResult>("meeting_capture_frame", { title, retentionDays: retentionDays ?? null });
}
export async function meetingBrief(title: string): Promise<MeetingBrief> {
  return invoke("meeting_brief", { title });
}
export async function createActiveMeetingRecord(kind: "note" | "decision", text: string): Promise<number> {
  return invoke("create_active_meeting_record", { kind, text });
}
export async function createActiveMeetingAction(text: string): Promise<number> {
  return invoke("create_active_meeting_action", { text });
}

// --- Scan roots ---
export async function getScanRoots(): Promise<string[]> {
  return invoke("get_scan_roots");
}
export async function setScanRoots(roots: string[]): Promise<void> {
  return invoke("set_scan_roots", { roots });
}

// --- Firestore CRUD ---
export async function firestoreGet(path: string, projectId?: string, authToken?: string, enabled?: boolean): Promise<any> {
  return invoke("firestore_get", { path, projectId, authToken, enabled });
}

export async function setFirebaseProjectId(id: string): Promise<void> {
  return invoke("set_firebase_project_id", { id });
}

export async function getFirebaseProjectId(): Promise<string | null> {
  return invoke<string | null>("get_firebase_project_id");
}

// --- Export ---
export async function exportConversationsJson(ids?: string[], destination?: string): Promise<[string, number]> {
  return invoke("export_conversations_json", { ids, destination });
}
export async function exportConversationsMarkdown(destination?: string): Promise<[string, number]> {
  return invoke("export_conversations_markdown", { destination });
}
export async function exportInsightsCsv(destination?: string): Promise<[string, number]> {
  return invoke("export_insights_csv", { destination });
}

export async function exportView(format: string): Promise<string> {
  return invoke<string>("export_view", { format });
}

// --- Proactive Assistants ---
export async function listAssistants(): Promise<AssistantConfig[]> {
  return invoke("list_assistants");
}
export async function upsertAssistant(config: AssistantConfig): Promise<void> {
  return invoke("upsert_assistant", { config });
}
export async function deleteAssistant(name: string): Promise<void> {
  return invoke("delete_assistant", { name });
}
export async function listAssistantResults(limit?: number): Promise<AssistantResult[]> {
  return invoke("list_assistant_results", { limit: limit ?? 50 });
}

// --- Rewind Core ---
export async function getTimeline(limit?: number, offset?: number): Promise<TimelineSegment[]> {
  return invoke("get_timeline", { limit: limit ?? 50, offset: offset ?? 0 });
}
export async function searchTimeline(query: string): Promise<TimelineSegment[]> {
  return invoke("search_timeline", { query });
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
export async function listMeetingRecords(observationId: number): Promise<MeetingRecord[]> {
  return invoke("list_meeting_records", { observationId });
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

// --- BLE ---
export async function bleGetState(): Promise<BleScanState> {
  return invoke("ble_get_state");
}
export async function bleStartScan(): Promise<void> {
  return invoke("ble_start_scan");
}
export async function bleStopScan(): Promise<void> {
  return invoke("ble_stop_scan");
}
export async function bleConnect(deviceId: string): Promise<void> {
  return invoke("ble_connect", { deviceId });
}
export async function bleDisconnect(deviceId: string): Promise<void> {
  return invoke("ble_disconnect", { deviceId });
}
export async function bleReadCharacteristic(deviceId: string, serviceUuid: string, characteristicUuid: string): Promise<CharacteristicRead> {
  return invoke("ble_read_characteristic", { deviceId, serviceUuid, characteristicUuid });
}
export async function bleListDevices(): Promise<BtDevice[]> {
  return invoke("ble_list_devices");
}
export async function bleSetupWifiSync(deviceId: string, ssid: string, password: string): Promise<WifiSyncSetupResult> {
  return invoke("ble_setup_wifi_sync", { deviceId, ssid, password });
}

// --- Firebase Auth ---
export async function getReleaseReadiness(): Promise<ReleaseReadiness> {
  return invoke("get_release_readiness");
}

// --- Location ---
export type LocationMemory = {
  id: string;
  memory_id: string | null;
  lat: number;
  lng: number;
  accuracy: number | null;
  place_label: string | null;
  place_category: string | null;
  timestamp: number;
};

export type ReverseGeocodeResult = {
  place_label: string;
  place_category: string | null;
  geohash: string;
  attribution: string;
};

export type LocationConfig = {
  enabled: boolean;
  precise: boolean;
  captureMode: "significant" | "continuous";
};

export async function reverseGeocodeLocation(
  authToken: string,
  lat: number,
  lng: number,
  accuracy?: number,
): Promise<ReverseGeocodeResult> {
  return invoke<ReverseGeocodeResult>("reverse_geocode_location", {
    authToken,
    lat,
    lng,
    accuracy: accuracy ?? null,
  });
}

export async function storeLocationMemory(params: {
  authToken: string;
  memoryId?: string;
  lat: number;
  lng: number;
  accuracy?: number;
  placeLabel?: string;
  placeCategory?: string;
  timestamp: number;
}): Promise<string> {
  return invoke<string>("store_location_memory", {
    authToken: params.authToken,
    memoryId: params.memoryId ?? null,
    lat: params.lat,
    lng: params.lng,
    accuracy: params.accuracy ?? null,
    placeLabel: params.placeLabel ?? null,
    placeCategory: params.placeCategory ?? null,
    timestamp: params.timestamp,
  });
}

export async function listLocationMemories(
  authToken: string,
  since?: number,
  limit?: number,
): Promise<{ memories: LocationMemory[]; total: number }> {
  return invoke<{ memories: LocationMemory[]; total: number }>("list_location_memories", {
    authToken,
    since: since ?? null,
    limit: limit ?? null,
  });
}

export async function deleteLocationMemory(authToken: string, id: string): Promise<void> {
  await invoke("delete_location_memory", { authToken, id });
}

export async function getLocationConfig(): Promise<LocationConfig> {
  return invoke<LocationConfig>("get_location_config");
}

export async function setLocationConfig(
  enabled: boolean,
  precise: boolean,
  captureMode: "significant" | "continuous",
): Promise<void> {
  await invoke("set_location_config", { enabled, precise, captureMode });
}

export async function recordLocation(lat: number, lon: number): Promise<void> {
  await invoke("record_location", { lat, lon });
}

export async function startCursorJiggleDetection(): Promise<void> {
  await invoke("start_cursor_jiggle_detection");
}

export async function stopCursorJiggleDetection(): Promise<void> {
  await invoke("stop_cursor_jiggle_detection");
}

export async function simulateCursorJiggle(): Promise<void> {
  await invoke("simulate_cursor_jiggle");
}
