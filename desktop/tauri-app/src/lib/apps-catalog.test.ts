import { expect, test } from "bun:test";
import { marketplaceApps } from "./apps-catalog";

test("reads app catalog groups and excludes deleted entries", () => {
  expect(JSON.stringify(marketplaceApps({
    groups: [{ capability: { title: "Integrations" }, data: [
      { id: "calendar", name: "Calendar", description: "Events", category: "Productivity", image: "https://example.com/calendar.png", enabled: true },
      { id: "deleted", name: "Deleted", deleted: true },
    ] }],
  }))).toBe(JSON.stringify([{ id: "calendar", name: "Calendar", description: "Events", category: "Productivity", group: "Integrations", image: "https://example.com/calendar.png", enabled: true }]));
});
