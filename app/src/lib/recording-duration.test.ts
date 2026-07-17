import { expect, test } from "bun:test";
import { formatRecordingDuration } from "./recording-duration";

test("formats elapsed recording time", () => {
  expect(formatRecordingDuration(0)).toBe("00:00");
  expect(formatRecordingDuration(61.9)).toBe("01:01");
  expect(formatRecordingDuration(-1)).toBe("00:00");
});
