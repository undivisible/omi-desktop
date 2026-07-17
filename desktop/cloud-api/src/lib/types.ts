// Shared TypeScript types for the Omi Cloud API.
// These mirror the response shapes the desktop frontend expects
// (see desktop/tauri-app/src/lib/tauri.ts and knowledge-graph.ts).

// --- Knowledge graph ---

export type GraphNode = {
  id: string;
  label: string;
  node_type: string;
  aliases?: string[];
  memory_ids?: string[];
};

export type GraphEdge = {
  id: string;
  source_id: string;
  target_id: string;
  label: string;
  memory_ids?: string[];
};

export type KnowledgeGraphResponse = {
  nodes: GraphNode[];
  edges: GraphEdge[];
};

export type KnowledgeGraphSyncRequest = {
  nodes: Array<{ id: string; label: string; node_type?: string; aliases?: string[]; memory_ids?: string[] }>;
  edges: Array<{ id?: string; source_id: string; target_id: string; label: string; memory_ids?: string[] }>;
};

export type KnowledgeGraphSyncResponse = {
  nodes_synced: number;
  edges_synced: number;
};

// --- Users / subscription / trial ---

export type UserSubscriptionResponse = {
  subscription: {
    plan: string;
    status: "active" | "inactive";
    current_period_end: number | null;
    cancel_at_period_end: boolean;
  };
  transcription_seconds_used: number;
  transcription_seconds_limit: number;
  words_transcribed_used: number;
  words_transcribed_limit: number;
  insights_gained_used: number;
  insights_gained_limit: number;
  show_subscription_ui: boolean;
  managed_mimo: boolean;
};

export type TrialMetadataResponse = {
  trial_remaining_seconds: number;
  trial_expired: boolean;
  plan_after_trial: string;
};

// --- Apps ---

export type AppRecord = {
  id: string;
  name: string;
  description: string;
  image_url: string;
  image: string; // alias for frontend marketplaceApps parser
  category: string;
  author: string;
  rating: number;
  reviews_count: number;
  is_paid: boolean;
  price: number;
  is_enabled: boolean;
  enabled: boolean; // alias for frontend marketplaceApps parser
  installed_count: number;
  capabilities: string[];
  deleted: boolean;
};

export type AppsListResponse = {
  groups: Array<{
    capability: { title: string };
    data: AppRecord[];
  }>;
  total: number;
  apps: AppRecord[];
};

// --- Payments ---

export type CustomerPortalResponse = {
  url: string;
};

// --- Sync ---

export type SyncUploadResponse = {
  job_id: string;
  status: "completed" | "queued";
};

export type SyncJobStatus = {
  job_id: string;
  status: string;
  total_segments: number;
  processed_segments: number;
  successful_segments: number;
  failed_segments: number;
  error: string | null;
};

export type ConversationDetail = {
  id: string;
  conversation_id: string;
  title: string;
  transcript: string;
  segments: unknown[];
  segment_count: number;
  source: string;
  created_at: number;
};

export type ConversationListItem = {
  conversation_id: string;
  title: string;
  created_at: number;
  segment_count: number;
  status: string;
};

export type ConversationListResponse = {
  conversations: ConversationListItem[];
};

// --- Speech profile ---

export type UploadAudioResponse = {
  status: "ok";
  url: string;
};

// --- Desktop updates ---

export type DesktopReleaseResponse = {
  version: string;
  download_url: string;
  manual_download_url: string;
  release_notes: string;
  channel: string;
  created_at: number;
};

// --- Crisp ---

export type CrispOperatorMessage = {
  text: string;
  timestamp: number;
  from: string;
};

export type CrispUnreadResponse = {
  unread_count: number;
  messages: CrispOperatorMessage[];
};

// --- Memories ---

export type MemorySearchHit = {
  id: string;
  title: string;
  score: number;
  source_type: string;
};

export type MemorySearchResponse = {
  hits: MemorySearchHit[];
};

export type MemoryExtractRequest = {
  text: string;
  model?: string;
  api_key?: string;
  endpoint?: string;
};

export type MemoryExtractResponse = {
  entities_added: number;
  relationships_added: number;
  skipped: number;
};

// --- LLM extraction ---

export type ExtractedEntity = {
  label: string;
  entity_type: string;
  aliases: string[];
};

export type ExtractedRelationship = {
  source: string;
  target: string;
  label: string;
};

export type ExtractionResult = {
  entities: ExtractedEntity[];
  relationships: ExtractedRelationship[];
};

// --- MiMo translation ---

export type TranslateResponse = {
  translation: string;
  model: string;
};

// --- Location-aware memory ---

export type ReverseGeocodeResponse = {
  place_label: string;
  place_category: string | null;
  geohash: string;
  source: "maptiler" | "cache";
  attribution: string;
};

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

export type LocationMemoryListResponse = {
  memories: LocationMemory[];
  total: number;
};

export type StoreLocationMemoryResponse = {
  id: string;
  status: "ok";
};

// --- Auth ---

export type AuthContext = {
  uid: string;
  email: string | null;
};

// --- Bindings ---

export type Bindings = {
  DB: D1Database;
  BUCKET: R2Bucket;
  KV: KVNamespace;
  FIREBASE_PROJECT_ID: string;
  OPENAI_API_KEY?: string;
  OPENAI_BASE_URL?: string;
  STRIPE_SECRET_KEY?: string;
  STRIPE_PRO_PRICE_ID?: string;
  STRIPE_WEBHOOK_SECRET?: string;
  MIMO_API_KEY?: string;
  MAPTILER_API_KEY?: string;
};
