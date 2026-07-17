import { expect, test } from "bun:test";
import { mainNav, timelineSubNav, workspaceSubNav } from "./mobile-nav";

test("main nav exposes exactly three tabs", () => {
  expect(mainNav.length).toBe(3);
});

test("main nav includes Chat, Timeline, and Workspace", () => {
  expect(mainNav.map((item) => item.label).join(",")).toBe("Chat,Timeline,Workspace");
});

test("timeline sub nav includes four views", () => {
  expect(timelineSubNav.map((item) => item.label).join(",")).toBe("Conversations,Timeline,Memories,Location");
});

test("workspace sub nav includes five views", () => {
  expect(workspaceSubNav.map((item) => item.label).join(",")).toBe("Projects,Companions,Notes,Tasks,Calendar");
});

test("every nav item carries an icon and a non-empty label", () => {
  for (const item of [...mainNav, ...timelineSubNav, ...workspaceSubNav]) {
    expect(Number(item.label.length) > 0).toBe(true);
    expect(Number(item.icon.length) > 0).toBe(true);
  }
});
