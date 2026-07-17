// Firebase ID token verification via Web Crypto API.
// Verifies RS256 JWT signatures against Google's public keys, checks
// iss, aud, exp, iat claims, and extracts the uid.

import type { AuthContext, Bindings } from "./lib/types";
import { getCachedFirebaseKeys, setCachedFirebaseKeys } from "./lib/kv";

const FIREBASE_KEY_URL =
  "https://www.googleapis.com/robot/v1/metadata/x509/securetoken@system.gserviceaccount.com";

type JwtHeader = {
  alg: string;
  kid: string;
  typ?: string;
};

type JwtPayload = {
  iss: string;
  aud: string;
  exp: number;
  iat: number;
  sub: string;
  user_id?: string;
  email?: string;
  name?: string;
  display_name?: string;
};

export type VerifyResult =
  | { ok: true; context: AuthContext }
  | { ok: false; error: string };

// Base64url decode (no padding) into a Uint8Array.
function base64UrlDecode(input: string): Uint8Array {
  const padded = input.replace(/-/g, "+").replace(/_/g, "/");
  const pad = padded.length % 4;
  const full = pad === 0 ? padded : padded + "=".repeat(4 - pad);
  const binary = atob(full);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    bytes[i] = binary.charCodeAt(i);
  }
  return bytes;
}

function base64UrlDecodeStr(input: string): string {
  return new TextDecoder().decode(base64UrlDecode(input));
}

function parseJwt(token: string): { header: JwtHeader; payload: JwtPayload; signature: Uint8Array; signingInput: Uint8Array } | null {
  const parts = token.split(".");
  if (parts.length !== 3) return null;
  try {
    const header = JSON.parse(base64UrlDecodeStr(parts[0])) as JwtHeader;
    const payload = JSON.parse(base64UrlDecodeStr(parts[1])) as JwtPayload;
    const signingInput = new TextEncoder().encode(`${parts[0]}.${parts[1]}`);
    const signature = base64UrlDecode(parts[2]);
    return { header, payload, signature, signingInput };
  } catch {
    return null;
  }
}

// Fetch Firebase public keys (PEM certs keyed by kid), with KV caching.
async function fetchFirebaseKeys(bindings: Bindings): Promise<Record<string, string>> {
  const cached = await getCachedFirebaseKeys(bindings.KV);
  if (cached) {
    try {
      return JSON.parse(cached) as Record<string, string>;
    } catch {
      // fall through to fresh fetch
    }
  }
  const response = await fetch(FIREBASE_KEY_URL);
  if (!response.ok) {
    throw new Error(`Failed to fetch Firebase public keys (${response.status})`);
  }
  const keys = (await response.json()) as Record<string, string>;
  await setCachedFirebaseKeys(bindings.KV, JSON.stringify(keys));
  return keys;
}

// Import an X.509 PEM certificate into a CryptoKey for RS256 verification.
async function importPublicKey(pem: string): Promise<CryptoKey> {
  // Extract the base64 body from the PEM.
  const pemContents = pem
    .replace(/-----BEGIN CERTIFICATE-----/g, "")
    .replace(/-----END CERTIFICATE-----/g, "")
    .replace(/\s+/g, "");
  const der = base64UrlDecodeStr(pemContents);
  const derBytes = new Uint8Array(der.length);
  for (let i = 0; i < der.length; i++) {
    derBytes[i] = der.charCodeAt(i);
  }
  return crypto.subtle.importKey(
    "spki",
    derBytes,
    { name: "RSASSA-PKCS1-v1_5", hash: "SHA-256" },
    false,
    ["verify"],
  );
}

export async function verifyFirebaseToken(token: string, bindings: Bindings): Promise<VerifyResult> {
  const trimmed = token.trim();
  if (!trimmed) return { ok: false, error: "Missing auth token" };

  const parsed = parseJwt(trimmed);
  if (!parsed) return { ok: false, error: "Invalid token format" };

  const { header, payload, signature, signingInput } = parsed;
  if (header.alg !== "RS256") {
    return { ok: false, error: `Unsupported algorithm: ${header.alg}` };
  }

  const projectId = bindings.FIREBASE_PROJECT_ID || "based-hardware";
  const expectedIss = `https://securetoken.google.com/${projectId}`;

  if (payload.iss !== expectedIss) {
    return { ok: false, error: "Invalid token issuer" };
  }
  if (payload.aud !== projectId) {
    return { ok: false, error: "Invalid token audience" };
  }

  const now = Math.floor(Date.now() / 1000);
  if (typeof payload.exp !== "number" || payload.exp <= now) {
    return { ok: false, error: "Token expired" };
  }
  if (typeof payload.iat !== "number" || payload.iat > now + 60) {
    return { ok: false, error: "Token issued in the future" };
  }

  const uid = payload.user_id ?? payload.sub;
  if (!uid) return { ok: false, error: "Token missing uid" };

  // Verify signature.
  try {
    const keys = await fetchFirebaseKeys(bindings);
    const pem = keys[header.kid];
    if (!pem) return { ok: false, error: "Unknown signing key" };

    const cryptoKey = await importPublicKey(pem);
    const valid = await crypto.subtle.verify(
      "RSASSA-PKCS1-v1_5",
      cryptoKey,
      signature,
      signingInput,
    );
    if (!valid) return { ok: false, error: "Invalid token signature" };
  } catch (err) {
    return { ok: false, error: `Signature verification failed: ${String(err)}` };
  }

  return {
    ok: true,
    context: {
      uid,
      email: payload.email ?? null,
    },
  };
}

// Decode JWT claims without signature verification — used for testing and
// lightweight checks where the caller has already validated the token.
export function decodeJwtClaims(token: string): Record<string, string> {
  const parts = token.split(".");
  if (parts.length !== 3) return {};
  try {
    const payload = JSON.parse(base64UrlDecodeStr(parts[1])) as Record<string, unknown>;
    const result: Record<string, string> = {};
    for (const [key, value] of Object.entries(payload)) {
      if (typeof value === "string") {
        result[key] = value;
      } else if (typeof value === "number") {
        result[key] = String(value);
      }
    }
    return result;
  } catch {
    return {};
  }
}
