import { expect, test } from "bun:test";
import { desktopNav, mobileNav, navItemsForMobile } from "./mobile-nav";

test("mobile nav exposes exactly five tabs", () => {
  expect(mobileNav.length).toBe(5);
});

test("mobile nav includes Home, Memories, Tasks, Notes, and Settings", () => {
  expect(mobileNav.map((item) => item.label).join(",")).toBe("Home,Memories,Tasks,Notes,Settings");
});

test("mobile nav surfaces Settings as the last tab", () => {
  expect(mobileNav.at(-1)?.id).toBe("settings");
});

test("desktop nav exposes all nine tabs", () => {
  expect(desktopNav.length).toBe(9);
});

test("desktop nav lists Home, Conversations, Memories, Research, Tasks, Rewind, Focus, Insights, and Notes", () => {
  expect(desktopNav.map((item) => item.label).join(",")).toBe(
    "Home,Conversations,Memories,Research,Tasks,Rewind,Focus,Insights,Notes",
  );
});

test("desktop nav does not duplicate Settings as a sidebar entry", () => {
  expect(desktopNav.some((item) => item.id === "settings")).toBe(false);
});

test("navItemsForMobile returns the mobile set when mobile is true", () => {
  expect(navItemsForMobile(true)).toBe(mobileNav);
  expect(navItemsForMobile(true).length).toBe(5);
});

test("navItemsForMobile returns the desktop set when mobile is false", () => {
  expect(navItemsForMobile(false)).toBe(desktopNav);
  expect(navItemsForMobile(false).length).toBe(9);
});

test("every nav item carries an icon and a non-empty label", () => {
  for (const item of [...desktopNav, ...mobileNav]) {
    expect(Number(item.label.length) > 0).toBe(true);
    expect(Number(item.icon.length) > 0).toBe(true);
  }
});
