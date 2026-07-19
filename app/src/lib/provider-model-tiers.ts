import { availableProviderModels, type ProviderCredential } from "./provider-models";

export const modelTierNames = ["fastest", "balanced", "smartest", "cheapest"] as const;
export type ModelTier = (typeof modelTierNames)[number];
export type ProviderModelTiers = Record<ModelTier, string | null>;
export type ModelsDevModel = { cost?: { input?: number; output?: number }; reasoning?: boolean };
export type ModelsDevCatalog = Record<string, ModelsDevModel>;

const signals: Record<ModelTier, RegExp> = {
  fastest: /(?:^|[-_/])(?:flash|fast|instant|mini|nano|haiku|lite|small|8b)(?:$|[-_/.])/,
  balanced: /(?:^|[-_/])(?:sonnet|medium|standard|chat|instruct|turbo)(?:$|[-_/.])/,
  smartest: /(?:^|[-_/])(?:opus|pro|max|reasoning|think|r1|o3|o4|large|70b)(?:$|[-_/.])|4\.5/,
  cheapest: /(?:^|[-_/])(?:nano|mini|haiku|lite|small|8b|flash|fast|instant)(?:$|[-_/.])/,
};

const curated: Record<string, Partial<Record<ModelTier, string[]>>> = {
  openai: { fastest: ["gpt-5-nano", "gpt-4.1-nano"], balanced: ["gpt-5-mini", "gpt-4.1"], smartest: ["gpt-5.4", "gpt-5-pro", "o3"], cheapest: ["gpt-5-nano", "gpt-4.1-nano", "gpt-4o-mini"] },
  grok: { fastest: ["grok-composer-2.5-fast", "grok-4.3"], balanced: ["grok-4.5", "grok-4.3"], smartest: ["grok-4.5"], cheapest: ["grok-composer-2.5-fast", "grok-4.3"] },
  gemini: { fastest: ["gemini-3.1-flash-lite", "gemini-2.5-flash-lite", "gemini-2.0-flash-lite"], balanced: ["gemini-3.5-flash", "gemini-2.5-flash", "gemini-2.0-flash"], smartest: ["gemini-3.5-flash", "gemini-2.5-pro", "gemini-3-pro-preview"], cheapest: ["gemini-3.1-flash-lite", "gemini-2.5-flash-lite", "gemini-2.0-flash-lite"] },
  deepseek: { fastest: ["deepseek-v4-flash"], balanced: ["deepseek-chat"], smartest: ["deepseek-v4-pro", "deepseek-reasoner"], cheapest: ["deepseek-v4-flash"] },
  mistral: { fastest: ["ministral-3b-latest", "ministral-8b-latest"], balanced: ["mistral-small-latest", "mistral-medium-latest"], smartest: ["mistral-large-latest", "magistral-medium-latest"], cheapest: ["ministral-3b-latest"] },
  groq: { fastest: ["llama-3.1-8b-instant"], balanced: ["llama-3.3-70b-versatile"], smartest: ["openai/gpt-oss-120b", "qwen/qwen3-32b"], cheapest: ["llama-3.1-8b-instant"] },
  perplexity: { fastest: ["sonar"], balanced: ["sonar-pro"], smartest: ["sonar-reasoning-pro", "sonar-deep-research"], cheapest: ["sonar"] },
  cohere: { fastest: ["command-r7b-12-2024"], balanced: ["command-a-03-2025"], smartest: ["command-a-plus-05-2026", "command-a-reasoning-08-2025"], cheapest: ["command-r7b-12-2024"] },
  cerebras: { fastest: ["gemma-4-31b"], balanced: ["zai-glm-4.7"], smartest: ["gpt-oss-120b"], cheapest: ["gemma-4-31b"] },
  mimo: { fastest: ["mimo-v2.5-pro-ultraspeed"], balanced: ["mimo-v2.5"], smartest: ["mimo-v2.5-pro"], cheapest: ["mimo-v2.5-pro-ultraspeed"] },
};

function selected(models: string[], choices: string[] = []): string | null {
  return choices.find((choice) => models.includes(choice)) || null;
}

function publishedCost(model: string, catalog: ModelsDevCatalog): number | null {
  const cost = catalog[model]?.cost;
  const total = (cost?.input ?? NaN) + (cost?.output ?? NaN);
  return Number.isFinite(total) ? total : null;
}

function byCost(models: string[], catalog: ModelsDevCatalog, descending = false): string | null {
  return models
    .map((model) => ({ model, cost: publishedCost(model, catalog) }))
    .filter((entry): entry is { model: string; cost: number } => entry.cost !== null)
    .sort((left, right) => descending ? right.cost - left.cost : left.cost - right.cost)[0]?.model || null;
}

export function modelTiers(models: string[], catalog: ModelsDevCatalog = {}, provider = ""): ProviderModelTiers {
  const unique = [...new Set(models.map((model) => model.trim()).filter(Boolean))];
  const choices = curated[provider] || {};
  const cheapest = selected(unique, choices.cheapest) || byCost(unique, catalog) || unique.find((model) => signals.cheapest.test(model.toLowerCase())) || unique[0] || null;
  const reasoning = unique.filter((model) => catalog[model]?.reasoning);
  const smartest = selected(unique, choices.smartest) || byCost(reasoning, catalog, true) || byCost(unique, catalog, true) || unique.find((model) => signals.smartest.test(model.toLowerCase())) || unique[0] || null;
  const fastest = selected(unique, choices.fastest) || unique.find((model) => signals.fastest.test(model.toLowerCase())) || cheapest;
  const balanced = selected(unique, choices.balanced) || unique.find((model) => signals.balanced.test(model.toLowerCase())) || unique.find((model) => model !== fastest && model !== cheapest) || cheapest;
  return { fastest, balanced, smartest, cheapest };
}

export function providerModelTiers(
  provider: string,
  credential?: ProviderCredential,
  discovered: string[] = [],
  catalog: ModelsDevCatalog = {},
): ProviderModelTiers {
  return modelTiers(availableProviderModels(provider, credential, discovered), catalog, provider);
}

export function resolveProviderModelTier(
  tier: ModelTier,
  provider: string,
  credential?: ProviderCredential,
  discovered: string[] = [],
  catalog: ModelsDevCatalog = {},
): string {
  const models = availableProviderModels(provider, credential, discovered);
  const tiers = modelTiers(models, catalog, provider);
  return tiers[tier] || tiers.balanced || credential?.model?.trim() || models[0] || "";
}
