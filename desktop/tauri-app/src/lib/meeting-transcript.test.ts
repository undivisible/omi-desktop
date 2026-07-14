import { expect, test } from "bun:test";
import {
  applyMeetingTranscript,
  emptyMeetingTranscript,
  meetingTranscriptText,
} from "./meeting-transcript";

test("meeting transcript replaces interim text and appends finalized text", () => {
  let transcript = emptyMeetingTranscript();
  transcript = applyMeetingTranscript(transcript, { transcript: "good morning", is_final: false });
  transcript = applyMeetingTranscript(transcript, { transcript: "good morning everyone", is_final: false });
  transcript = applyMeetingTranscript(transcript, { transcript: "good morning everyone", is_final: true });

  expect(JSON.stringify(transcript)).toBe('{"finalText":"good morning everyone","interimText":""}');
  expect(meetingTranscriptText(transcript)).toBe("good morning everyone");
});

test("meeting transcript resets without retaining the prior meeting", () => {
  const transcript = applyMeetingTranscript(emptyMeetingTranscript(), {
    transcript: "next topic",
    is_final: false,
  });

  expect(JSON.stringify(emptyMeetingTranscript())).toBe('{"finalText":"","interimText":""}');
  expect(meetingTranscriptText(transcript)).toBe("next topic");
});
