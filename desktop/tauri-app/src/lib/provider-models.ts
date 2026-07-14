import type { Settings } from "./tauri";

export type ProviderCredential = { key: string; endpoint?: string; model?: string };

const CHAT_PROVIDERS = new Set([
  "openai", "gemini", "grok", "deepseek", "mistral", "groq", "openrouter", "together", "fireworks",
  "perplexity", "cerebras", "sambanova", "lmstudio", "custom", "custom-openai",
]);

export function connectedProviders(settings: Settings, keys: Record<string, ProviderCredential>): string[] {
  return Object.entries(keys)
    .filter(([provider, credential]) => CHAT_PROVIDERS.has(provider) && Boolean(credential?.key?.trim()))
    .map(([provider]) => provider)
    .concat(settings.oauth?.grok === "connected" && !keys.grok?.key?.trim() ? ["grok"] : []);
}

export function configuredModels(provider: string, credential?: ProviderCredential): string[] {
  return credential?.model?.trim() ? [credential.model.trim()] : [];
}
