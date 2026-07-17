import { expect, test } from "bun:test";
import { desktopNav, mobileNav, mobileMoreItems, navItemsForMobile } from "./mobile-nav";

test("mobile nav exposes exactly five tabs", () => {
  expect(mobileNav.length).toBe(5);
});

test("mobile nav includes Chats, Memories, Research, Notes, and More", () => {
  expect(mobileNav.map((item) => item.label).join(",")).toBe("Chats,Memories,Research,Notes,More");
});

test("mobile nav surfaces More as the last tab", () => {
  expect(mobileNav.at(-1)?.id).toBe("more");
});

test("mobile more menu includes Conversations, Insights, Tasks, Focus, Location, Devices, and Settings", () => {
  expect(mobileMoreItems.map((item) => item.label).join(",")).toBe(
    "Conversations,Insights,Tasks,Focus,Location,Devices,Settings",
  );
});

test("mobile more menu Settings entry has a section", () => {
  const settings = mobileMoreItems.find((item) => item.label === "Settings");
  expect(settings !== undefined).toBe(true);
  expect(settings?.section).toBe("general");
});

test("desktop nav exposes all ten tabs", () => {
  expect(desktopNav.length).toBe(10);
});

test("desktop nav lists Home, Conversations, Memories, Research, Location, Tasks, Rewind, Focus, Insights, and Notes", () => {
  expect(desktopNav.map((item) => item.label).join(",")).toBe(
    "Home,Conversations,Memories,Research,Location,Tasks,Rewind,Focus,Insights,Notes",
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
  expect(navItemsForMobile(false).length).toBe(10);
});

test("every nav item carries an icon and a non-empty label", () => {
  for (const item of [...desktopNav, ...mobileNav, ...mobileMoreItems]) {
    expect(Number(item.label.length) > 0).toBe(true);
    expect(Number(item.icon.length) > 0).toBe(true);
  }
});
