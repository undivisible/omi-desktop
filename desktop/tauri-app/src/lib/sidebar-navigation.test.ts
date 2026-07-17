import { expect, test } from "bun:test";
import { moveSidebarItem, sidebarItemIds, visibleSidebarItems } from "./sidebar-navigation";

test("sidebar keeps valid items in a saved order and ignores stale entries", () => {
  expect(visibleSidebarItems(["notes", "missing"], []).map((item) => item.id).join(",")).toBe(["notes", ...sidebarItemIds.filter((id) => id !== "notes")].join(","));
  expect(sidebarItemIds.includes("settings")).toBe(false);
  expect(sidebarItemIds.includes("chats")).toBe(false);
  expect(sidebarItemIds.includes("devices")).toBe(false);
  expect(sidebarItemIds.includes("companion")).toBe(false);
  expect(sidebarItemIds.includes("conversations")).toBe(false);
  expect(sidebarItemIds.includes("home")).toBe(false);
});

test("sidebar reordering moves one item before another", () => {
  expect(moveSidebarItem([], "projects", "notes").slice(0, 2).join(",")).toBe("projects,notes");
});
