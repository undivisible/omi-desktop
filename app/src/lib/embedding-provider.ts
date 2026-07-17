import type { Settings } from "./tauri";
import type { ProviderCredential } from "./provider-models";

export type EmbeddingProviderConfig = {
  provider: string;
  apiKey?: string;
  endpoint?: string;
  model?: string;
};

export function embeddingProviderConfig(
  settings: Settings,
  credentials: Record<string, ProviderCredential>,
): EmbeddingProviderConfig {
  const provider = settings.provider;
  const credential = credentials[provider];
  const apiKey = credential?.key?.trim() || settings.apiKey?.trim();
  if (provider === "grok" && settings.oauth?.grok === "connected") {
    return { provider, endpoint: "https://api.x.ai/v1", model: "grok-embedding-small" };
  }
  if (!apiKey) return { provider: "" };
  if (provider === "gemini" || provider === "openai") return { provider, apiKey };
  if (provider === "custom" && credential?.endpoint?.trim() && credential.embeddingModel?.trim()) {
    return { provider, apiKey, endpoint: credential.endpoint, model: credential.embeddingModel };
  }
  return { provider: "" };
}
