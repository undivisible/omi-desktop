export type MeetingTranscript = {
  finalText: string;
  interimText: string;
};

export type TranscriptChunk = {
  transcript: string;
  is_final: boolean;
};

export const emptyMeetingTranscript = (): MeetingTranscript => ({ finalText: "", interimText: "" });

export function applyMeetingTranscript(
  current: MeetingTranscript,
  { transcript, is_final }: TranscriptChunk,
): MeetingTranscript {
  const text = transcript.trim();
  if (!text) return current;
  return is_final
    ? { finalText: [current.finalText, text].filter(Boolean).join(" "), interimText: "" }
    : { ...current, interimText: text };
}

export function meetingTranscriptText({ finalText, interimText }: MeetingTranscript): string {
  return [finalText, interimText].filter(Boolean).join(" ");
}
