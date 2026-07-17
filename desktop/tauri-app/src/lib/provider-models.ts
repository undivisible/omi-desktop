import type { Settings } from "./tauri";

export type ProviderCredential = { key: string; endpoint?: string; model?: string; embeddingModel?: string };

const CHAT_PROVIDERS = new Set([
  "openai", "gemini", "grok", "deepseek", "mistral", "groq", "openrouter", "together", "fireworks",
  "perplexity", "cerebras", "sambanova", "lmstudio", "mimo", "custom", "custom-openai", "langgraph",
]);

export function connectedProviders(settings: Settings, keys: Record<string, ProviderCredential>): string[] {
  const connected = Object.entries(keys)
    .filter(([provider, credential]) => CHAT_PROVIDERS.has(provider) && Boolean(credential?.key?.trim()))
    .map(([provider]) => provider)
    .concat(settings.oauth?.grok === "connected" && !keys.grok?.key?.trim() ? ["grok"] : []);
  if (settings.langgraph?.enabled && !connected.includes("langgraph")) {
    connected.push("langgraph");
  }
  return connected;
}

export function configuredModels(provider: string, credential?: ProviderCredential): string[] {
  return credential?.model?.trim() ? [credential.model.trim()] : [];
}

export function availableProviderModels(
  provider: string,
  credential?: ProviderCredential,
  discovered: string[] = [],
): string[] {
  return [...new Set([...configuredModels(provider, credential), ...discovered])];
}

export type ProviderModelOption = { provider: string; model: string; label: string; value: string };

export function providerModelOptions(
  providers: string[],
  credentials: Record<string, ProviderCredential>,
  discovered: Record<string, string[]> = {},
): ProviderModelOption[] {
  return providers.flatMap((provider) =>
    availableProviderModels(provider, credentials[provider], discovered[provider]).map((model) => ({
      provider,
      model,
      label: `${provider} · ${model}`,
      value: `${provider}\u0000${model}`,
    })),
  );
}
