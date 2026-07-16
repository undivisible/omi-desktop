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

export function modelTiers(models: string[], catalog: ModelsDevCatalog = {}): ProviderModelTiers {
  const unique = [...new Set(models.map((model) => model.trim()).filter(Boolean))];
  const cheapest = byCost(unique, catalog) || unique.find((model) => signals.cheapest.test(model.toLowerCase())) || unique[0] || null;
  const reasoning = unique.filter((model) => catalog[model]?.reasoning);
  const smartest = byCost(reasoning, catalog, true) || byCost(unique, catalog, true) || unique.find((model) => signals.smartest.test(model.toLowerCase())) || unique[0] || null;
  const fastest = unique.find((model) => signals.fastest.test(model.toLowerCase())) || cheapest;
  const balanced = unique.find((model) => signals.balanced.test(model.toLowerCase())) || unique.find((model) => model !== fastest && model !== cheapest) || cheapest;
  return { fastest, balanced, smartest, cheapest };
}

export function providerModelTiers(
  provider: string,
  credential?: ProviderCredential,
  discovered: string[] = [],
  catalog: ModelsDevCatalog = {},
): ProviderModelTiers {
  return modelTiers(availableProviderModels(provider, credential, discovered), catalog);
}

export function resolveProviderModelTier(
  tier: ModelTier,
  provider: string,
  credential?: ProviderCredential,
  discovered: string[] = [],
  catalog: ModelsDevCatalog = {},
): string {
  const models = availableProviderModels(provider, credential, discovered);
  const tiers = modelTiers(models, catalog);
  return tiers[tier] || tiers.balanced || credential?.model?.trim() || models[0] || "";
}
