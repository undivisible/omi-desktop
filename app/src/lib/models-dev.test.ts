import { expect, test } from "bun:test";
import { modelsDevCatalogFor } from "./models-dev";

test("uses the models.dev provider alias for Grok", () => {
  expect(JSON.stringify(modelsDevCatalogFor("grok", { xai: { models: { "grok-4.5": { cost: { input: 1, output: 2 } } } } }))).toBe(JSON.stringify({ "grok-4.5": { cost: { input: 1, output: 2 } } }));
});
