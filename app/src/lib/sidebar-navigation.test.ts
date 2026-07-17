import { expect, test } from "bun:test";
import { moveSidebarItem, sidebarItemIds, visibleSidebarItems } from "./sidebar-navigation";

test("sidebar keeps valid items in a saved order and ignores stale entries", () => {
  expect(visibleSidebarItems(["chat", "missing"], []).map((item) => item.id).join(",")).toBe(["chat", ...sidebarItemIds.filter((id) => id !== "chat")].join(","));
  expect(sidebarItemIds.includes("settings")).toBe(false);
  expect(sidebarItemIds.includes("home")).toBe(false);
  expect(sidebarItemIds.includes("chat")).toBe(true);
  expect(sidebarItemIds.includes("timeline")).toBe(true);
  expect(sidebarItemIds.includes("workspace")).toBe(true);
});

test("sidebar reordering moves one item before another", () => {
  expect(moveSidebarItem([], "chat", "workspace").slice(0, 2).join(",")).toBe("timeline,workspace");
});
