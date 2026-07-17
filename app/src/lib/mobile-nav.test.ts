import { expect, test } from "bun:test";
import { mobileNav, mobileMoreItems, navItemsForMobile } from "./mobile-nav";

test("mobile nav exposes exactly five tabs", () => {
  expect(mobileNav.length).toBe(5);
});

test("mobile nav includes Home, Chat, Timeline, Workspace, and More", () => {
  expect(mobileNav.map((item) => item.label).join(",")).toBe("Home,Chat,Timeline,Workspace,More");
});

test("mobile nav surfaces More as the last tab", () => {
  expect(mobileNav.at(-1)?.id).toBe("more");
});

test("mobile more menu includes Settings, Devices, Account, and Diagnostics", () => {
  expect(mobileMoreItems.map((item) => item.label).join(",")).toBe(
    "Settings,Devices,Account,Diagnostics",
  );
});

test("mobile more menu Settings entry has a section", () => {
  const settings = mobileMoreItems.find((item) => item.label === "Settings");
  expect(settings !== undefined).toBe(true);
  expect(settings?.section).toBe("general");
});

test("navItemsForMobile always returns the mobile set", () => {
  expect(navItemsForMobile(true)).toBe(mobileNav);
  expect(navItemsForMobile(false)).toBe(mobileNav);
  expect(navItemsForMobile(true).length).toBe(5);
});

test("every nav item carries an icon and a non-empty label", () => {
  for (const item of [...mobileNav, ...mobileMoreItems]) {
    expect(Number(item.label.length) > 0).toBe(true);
    expect(Number(item.icon.length) > 0).toBe(true);
  }
});
