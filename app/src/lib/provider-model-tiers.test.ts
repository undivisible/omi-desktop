import { expect, test } from "bun:test";
import { modelTiers, providerModelTiers, resolveProviderModelTier } from "./provider-model-tiers";

test("chooses tiers from the connected provider catalog", () => {
  expect(JSON.stringify(modelTiers(["grok-4.5", "grok-composer-2.5-fast", "grok-3-mini"]))).toBe(JSON.stringify({
    fastest: "grok-composer-2.5-fast",
    balanced: "grok-4.5",
    smartest: "grok-4.5",
    cheapest: "grok-composer-2.5-fast",
  }));
  expect(JSON.stringify(providerModelTiers("gemini", { key: "key", model: "gemini-2.5-pro" }, ["gemini-3.5-flash", "gemini-3.1-flash-lite", "gemini-2.5-flash"]))).toBe(JSON.stringify({
    fastest: "gemini-3.1-flash-lite",
    balanced: "gemini-3.5-flash",
    smartest: "gemini-3.5-flash",
    cheapest: "gemini-3.1-flash-lite",
  }));
});

test("uses Models.dev pricing and falls back through balanced", () => {
  const catalog = {
    "gpt-5-nano": { cost: { input: 0.05, output: 0.4 } },
    "gpt-5": { cost: { input: 1.25, output: 10 } },
  };
  expect(JSON.stringify(modelTiers(["gpt-5", "gpt-5-nano"], catalog))).toBe(JSON.stringify({
    fastest: "gpt-5-nano", balanced: "gpt-5", smartest: "gpt-5", cheapest: "gpt-5-nano",
  }));
  expect(resolveProviderModelTier("smartest", "openai", { key: "key" }, ["gpt-5", "gpt-5-nano"], catalog)).toBe("gpt-5");
  expect(resolveProviderModelTier("balanced", "openai")).toBe("");
});

test("prefers the selected Grok models when they are available", () => {
  expect(JSON.stringify(providerModelTiers("grok", undefined, ["grok-4.5", "grok-composer-2.5-fast", "grok-4.3"]))).toBe(JSON.stringify({
    fastest: "grok-composer-2.5-fast", balanced: "grok-4.5", smartest: "grok-4.5", cheapest: "grok-composer-2.5-fast",
  }));
});
