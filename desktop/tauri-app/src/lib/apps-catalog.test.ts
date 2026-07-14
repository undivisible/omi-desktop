import { expect, test } from "bun:test";
import { marketplaceApps } from "./apps-catalog";

test("reads app catalog groups and excludes deleted entries", () => {
  expect(JSON.stringify(marketplaceApps({
    groups: [{ data: [
      { id: "calendar", name: "Calendar", description: "Events", category: "Productivity", enabled: true },
      { id: "deleted", name: "Deleted", deleted: true },
    ] }],
  }))).toBe(JSON.stringify([{ id: "calendar", name: "Calendar", description: "Events", category: "Productivity", enabled: true }]));
});
