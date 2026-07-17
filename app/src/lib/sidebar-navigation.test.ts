import { expect, test } from "bun:test";
import { moveSidebarItem, sidebarItemIds, visibleSidebarItems } from "./sidebar-navigation";

test("sidebar keeps valid items in a saved order and ignores stale entries", () => {
  expect(visibleSidebarItems(["chat", "missing"], []).map((item) => item.id).join(",")).toBe(["chat", ...sidebarItemIds.filter((id) => id !== "chat")].join(","));
  expect(sidebarItemIds.includes("settings")).toBe(false);
  expect(sidebarItemIds.includes("chats")).toBe(false);
  expect(sidebarItemIds.includes("devices")).toBe(false);
  expect(sidebarItemIds.includes("companion")).toBe(false);
  expect(sidebarItemIds.includes("conversations")).toBe(false);
});

test("sidebar reordering moves one item before another", () => {
  expect(moveSidebarItem([], "chat", "home").slice(0, 2).join(",")).toBe("chat,home");
});
