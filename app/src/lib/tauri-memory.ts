import { normalizeKnowledgeGraph, renderedKnowledgeGraph, shouldFetchCloudGraph } from "./knowledge-graph";
import { invoke } from "./tauri-core";

export type MemoryNode = { id: string; label: string; node_type: string; created_at?: string };
export type MemoryEdge = { source: string; target: string; label: string; confidence?: number; created_at?: string; origin?: string };
export type MemorySearchHit = { id: string; title: string; score: number };
export type MemorySource = { id: string; title: string; source_type: string; source: string; body: string; score: number };
export type AskMemoryInput = { query: string; model: string; apiKey: string; endpoint?: string };
export type AskMemoryResult = { answer: string; sources: MemorySource[]; model: string };

export const searchMemories = (query: string, limit = 24) => invoke<MemorySearchHit[]>("search_memories", { query, limit });
export const searchMemorySources = (query: string, limit = 16) => invoke<MemorySource[]>("search_memory_sources", { query, limit });
export const askMemory = (input: AskMemoryInput) => invoke<AskMemoryResult>("ask_memory", { input });
export const searchLocalEmails = (query: string, limit = 16) => invoke<MemorySource[]>("search_local_emails", { query, limit });
export const searchWorkspaceFiles = (query: string, limit = 16) => invoke<MemorySource[]>("search_workspace_files", { query, limit });
export const researchGraph = (query: string, limit = 32) => invoke<[MemoryNode[], MemoryEdge[]]>("research_graph", { query, limit });
export async function getMemoryGraph(authToken?: string): Promise<[MemoryNode[], MemoryEdge[]]> {
  const graph = await invoke<[MemoryNode[], MemoryEdge[]]>("get_memory_graph");
  if (!shouldFetchCloudGraph(graph[0], authToken)) return renderedKnowledgeGraph(graph[0], graph[1]);
  try {
    return normalizeKnowledgeGraph(await invoke("omi_api_get", { endpoint: "v1/knowledge-graph", authToken }));
  } catch {
    return renderedKnowledgeGraph(graph[0], graph[1]);
  }
}
export const getGraphPagerank = () => invoke<Array<[string, number]>>("get_graph_pagerank");
export const getGraphCommunities = () => invoke<Array<[string, number]>>("get_graph_communities");
