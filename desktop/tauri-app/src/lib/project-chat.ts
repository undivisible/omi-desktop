import { invoke } from "@tauri-apps/api/core";

export type ProjectChatSource = {
  id: string;
  title: string;
  source_type: string;
  content: string;
  context_mode: "automatic" | "always" | "exclude";
  used: boolean;
};

export type ProjectChatSourcesRequest = {
  projectId: string;
  query?: string;
  limit?: number;
};

export async function getProjectChatSources(
  projectId: string,
  query?: string,
  limit?: number,
): Promise<ProjectChatSource[]> {
  return invoke<ProjectChatSource[]>("project_chat_sources", { projectId, query, limit });
}

export async function listProjectItems(projectId: string): Promise<ProjectChatSource[]> {
  return invoke<ProjectChatSource[]>("project_items_all", { projectId });
}
