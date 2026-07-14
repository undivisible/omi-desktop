import type { Settings } from "./tauri";

export type ProviderCredential = { key: string; endpoint?: string; model?: string };

const CHAT_PROVIDERS = new Set([
  "openai", "gemini", "grok", "deepseek", "mistral", "groq", "openrouter", "together", "fireworks",
  "perplexity", "cerebras", "sambanova", "lmstudio", "custom", "custom-openai",
]);

const DEFAULT_MODELS: Record<string, string[]> = {
  openai: ["gpt-4.1", "gpt-4.1-mini"],
  gemini: ["gemini-2.5-pro", "gemini-2.5-flash"],
  grok: ["grok-4.3", "grok-4.5"],
  deepseek: ["deepseek-chat", "deepseek-reasoner"],
  mistral: ["mistral-large-latest", "mistral-small-latest"],
  groq: ["llama-3.3-70b-versatile", "openai/gpt-oss-120b"],
  openrouter: ["openrouter/auto", "openai/gpt-4.1"],
  together: ["meta-llama/Llama-3.3-70B-Instruct-Turbo", "Qwen/Qwen3-235B-A22B-Instruct-2507"],
  fireworks: ["accounts/fireworks/models/llama-v3p3-70b-instruct", "accounts/fireworks/models/qwen3-235b-a22b-instruct-2507"],
  perplexity: ["sonar-pro", "sonar"],
  cerebras: ["llama-3.3-70b", "qwen-3-235b-a22b-instruct-2507"],
  sambanova: ["Meta-Llama-3.3-70B-Instruct", "DeepSeek-R1"],
};

export function connectedProviders(settings: Settings, keys: Record<string, ProviderCredential>): string[] {
  return Object.entries(keys)
    .filter(([provider, credential]) => CHAT_PROVIDERS.has(provider) && Boolean(credential?.key?.trim()))
    .map(([provider]) => provider)
    .concat(settings.oauth?.grok === "connected" && !keys.grok?.key?.trim() ? ["grok"] : []);
}

export function configuredModels(provider: string, credential?: ProviderCredential): string[] {
  return credential?.model?.trim() ? [credential.model.trim()] : [];
}

export function availableProviderModels(
  provider: string,
  credential?: ProviderCredential,
  discovered: string[] = [],
): string[] {
  return [...new Set([...configuredModels(provider, credential), ...(DEFAULT_MODELS[provider] || []), ...discovered])];
}
