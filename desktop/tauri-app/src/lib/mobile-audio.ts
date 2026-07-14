import { invoke } from "@tauri-apps/api/core";

type MobileCapture = {
  stream: MediaStream;
  context: AudioContext;
  source: MediaStreamAudioSourceNode;
  processor: ScriptProcessorNode;
};

const targetSampleRate = 16_000;
let capture: MobileCapture | undefined;
let level = 0;

export function downsampleToTargetRate(samples: Float32Array, sourceSampleRate: number): number[] {
  if (sourceSampleRate === targetSampleRate) return Array.from(samples);
  const outputLength = Math.floor((samples.length * targetSampleRate) / sourceSampleRate);
  return Array.from({ length: outputLength }, (_, index) => {
    const start = Math.floor((index * sourceSampleRate) / targetSampleRate);
    const end = Math.min(samples.length, Math.floor(((index + 1) * sourceSampleRate) / targetSampleRate));
    let total = 0;
    for (let sampleIndex = start; sampleIndex < end; sampleIndex += 1) total += samples[sampleIndex];
    return total / Math.max(1, end - start);
  });
}

export function mobileCaptureActive(): boolean {
  return capture !== undefined;
}

export function mobileCaptureLevel(): number {
  return level;
}

export async function startMobileCapture(): Promise<void> {
  if (capture) return;
  const AudioContextClass = window.AudioContext || (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
  if (!AudioContextClass || !navigator.mediaDevices?.getUserMedia) throw new Error("Microphone capture is unavailable");
  const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
  const context = new AudioContextClass();
  const source = context.createMediaStreamSource(stream);
  const processor = context.createScriptProcessor(4096, 1, 1);
  processor.onaudioprocess = ({ inputBuffer }) => {
    const samples = inputBuffer.getChannelData(0);
    level = Math.sqrt(samples.reduce((sum, sample) => sum + sample * sample, 0) / samples.length);
    void invoke<void>("stt_push_audio", { samples: downsampleToTargetRate(samples, context.sampleRate) }).catch(() => undefined);
  };
  source.connect(processor);
  processor.connect(context.destination);
  await context.resume();
  capture = { stream, context, source, processor };
}

export async function stopMobileCapture(): Promise<void> {
  const active = capture;
  capture = undefined;
  level = 0;
  if (!active) return;
  active.processor.disconnect();
  active.source.disconnect();
  active.stream.getTracks().forEach((track) => track.stop());
  await active.context.close();
}
