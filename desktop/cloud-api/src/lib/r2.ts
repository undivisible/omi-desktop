// R2 helper functions for audio file storage.

export function audioKey(uid: string, conversationId: string, filename: string): string {
  const safeConv = conversationId.replace(/[^a-zA-Z0-9_-]/g, "");
  const safeName = filename.replace(/[^a-zA-Z0-9._-]/g, "");
  return `audio/${uid}/${safeConv}/${safeName}`;
}

export function speechProfileKey(uid: string, filename: string): string {
  const safeName = filename.replace(/[^a-zA-Z0-9._-]/g, "");
  return `speech-profiles/${uid}/${safeName}`;
}

export async function putAudio(
  bucket: R2Bucket,
  key: string,
  data: ArrayBuffer | ReadableStream,
  contentType: string,
): Promise<void> {
  await bucket.put(key, data, {
    customMetadata: { uploadedAt: new Date().toISOString() },
    httpMetadata: { contentType },
  });
}
