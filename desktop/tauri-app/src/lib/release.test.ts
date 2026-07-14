import { expect, test } from "bun:test";
import { latestDesktopDownloadUrl } from "./release";

test("uses the native desktop release endpoint", () => {
  expect(latestDesktopDownloadUrl()).toBe("https://api.omi.me/v2/desktop/download/latest?channel=stable");
  expect(latestDesktopDownloadUrl("beta")).toBe("https://api.omi.me/v2/desktop/download/latest?channel=beta");
});
