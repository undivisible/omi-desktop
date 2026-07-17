// KV helper functions — rate limiting (sliding window) + Firebase key cache.

const RATE_LIMIT_WINDOW_SECS = 60;
const RATE_LIMIT_MAX_REQUESTS = 120;

type RateLimitState = {
  count: number;
  windowStart: number;
};

export async function checkRateLimit(
  kv: KVNamespace,
  uid: string,
): Promise<{ allowed: boolean; remaining: number }> {
  return checkRateLimitWithMax(kv, `rl:${uid}`, RATE_LIMIT_MAX_REQUESTS);
}

export async function checkMimoRateLimit(
  kv: KVNamespace,
): Promise<{ allowed: boolean; remaining: number }> {
  return checkRateLimitWithMax(kv, "rl:mimo", 100);
}

export async function checkMimoTranslateRateLimit(
  kv: KVNamespace,
): Promise<{ allowed: boolean; remaining: number }> {
  return checkRateLimitWithMax(kv, "rl:mimo-translate", 60);
}

export async function checkGeocodeRateLimit(
  kv: KVNamespace,
  uid: string,
): Promise<{ allowed: boolean; remaining: number }> {
  return checkRateLimitWithMax(kv, `rl:geocode:${uid}`, 30);
}

async function checkRateLimitWithMax(
  kv: KVNamespace,
  key: string,
  maxRequests: number,
): Promise<{ allowed: boolean; remaining: number }> {
  const now = Date.now();
  const raw = await kv.get(key);
  let state: RateLimitState;
  if (raw) {
    try {
      state = JSON.parse(raw) as RateLimitState;
    } catch {
      state = { count: 0, windowStart: now };
    }
  } else {
    state = { count: 0, windowStart: now };
  }

  // Reset window if expired.
  if (now - state.windowStart > RATE_LIMIT_WINDOW_SECS * 1000) {
    state = { count: 0, windowStart: now };
  }

  state.count += 1;
  const allowed = state.count <= maxRequests;
  const remaining = Math.max(0, maxRequests - state.count);

  // Store with TTL slightly longer than the window.
  await kv.put(key, JSON.stringify(state), {
    expirationTtl: RATE_LIMIT_WINDOW_SECS + 10,
  });

  return { allowed, remaining };
}

// --- Firebase public key cache ---

const FIREBASE_KEYS_CACHE_KEY = "firebase:public-keys";
const FIREBASE_KEYS_TTL = 3600; // 1 hour

export async function getCachedFirebaseKeys(kv: KVNamespace): Promise<string | null> {
  return kv.get(FIREBASE_KEYS_CACHE_KEY);
}

export async function setCachedFirebaseKeys(kv: KVNamespace, keys: string): Promise<void> {
  await kv.put(FIREBASE_KEYS_CACHE_KEY, keys, {
    expirationTtl: FIREBASE_KEYS_TTL,
  });
}
