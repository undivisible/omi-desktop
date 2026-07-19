import type { Settings } from "./tauri";
import { availableProviderModels, type ProviderCredential } from "./provider-models";
import { resolveProviderModelTier, type ModelTier } from "./provider-model-tiers";

export type ChatProviderConfig = {
  provider: string;
  key: string;
  endpoint: string;
  model: string;
};

export type ModelTask = "chat" | "notes" | "conversations" | "meetings" | "memory" | "insights";

export function chatProviderConfig(
  settings: Settings,
  keys: Record<string, ProviderCredential>,
  models: Record<string, string[]> = {},
  task: ModelTask = "chat",
): ChatProviderConfig {
  const provider = settings.provider;
  if (provider === "device") {
    return { provider: "device", key: "", endpoint: "", model: "device" };
  }
  const credential = keys[provider];
  const tier = (settings.taskModelTiers?.[task] || settings.modelTiers?.[provider] || "balanced") as ModelTier;
  const preferredModel = task === "chat"
    ? selectedChatModel(provider, settings.chatModel, credential, models)
    : "";
  return {
    provider,
    key: credential?.key || settings.apiKey || "",
    endpoint: chatEndpoint(provider, credential?.endpoint || settings.endpoint),
    model: preferredModel
      || settings.providerTierModels?.[provider]?.[tier]
      || resolveProviderModelTier(tier, provider, credential, models[provider]),
  };
}

export function selectedChatModel(
  provider: string,
  selected: string | undefined,
  credential: ProviderCredential | undefined,
  models: Record<string, string[]> = {},
): string {
  const available = availableProviderModels(provider, credential, models[provider]);
  if (selected && available.includes(selected)) return selected;
  return credential?.model?.trim() || available[0] || (provider === "device" ? "device" : "");
}

export function chatEndpoint(provider: string, custom?: string): string {
  if (custom?.trim()) return custom.trim();
  return {
    openai: "https://api.openai.com/v1",
    anthropic: "https://api.anthropic.com/v1",
    grok: "https://api.x.ai/v1",
    deepseek: "https://api.deepseek.com/v1",
    gemini: "https://generativelanguage.googleapis.com/v1beta",
    mistral: "https://api.mistral.ai/v1",
    groq: "https://api.groq.com/openai/v1",
    openrouter: "https://openrouter.ai/api/v1",
    together: "https://api.together.xyz/v1",
    fireworks: "https://api.fireworks.ai/inference/v1",
    perplexity: "https://api.perplexity.ai",
    cohere: "https://api.cohere.com/v2",
    cerebras: "https://api.cerebras.ai/v1",
    sambanova: "https://api.sambanova.ai/v1",
    lmstudio: "http://127.0.0.1:1234/v1",
    mimo: "https://api.xiaomimimo.com/v1",
  }[provider] || "";
}
