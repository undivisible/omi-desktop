export interface SettingSearchItem {
  sectionId: string;
  sectionLabel: string;
  settingLabel: string;
  keywords: string[];
}

export const SETTINGS_INDEX: SettingSearchItem[] = [
  {
    sectionId: "profile",
    sectionLabel: "Profile",
    settingLabel: "Name",
    keywords: ["name", "user", "identity", "display name", "username"],
  },
  {
    sectionId: "profile",
    sectionLabel: "Profile",
    settingLabel: "Languages",
    keywords: ["language", "languages", "locale", "custom language", "speak", "translation"],
  },
  {
    sectionId: "help",
    sectionLabel: "Help",
    settingLabel: "Support",
    keywords: ["help", "support", "faq", "docs", "documentation", "troubleshoot", "contact"],
  },
  {
    sectionId: "providers",
    sectionLabel: "Providers",
    settingLabel: "Active provider",
    keywords: ["provider", "active provider", "openai", "anthropic", "claude", "gemini", "google", "ollama", "groq", "deepseek", "mistral", "together", "fireworks", "openrouter", "mimo", "xiaomi", "byok", "api", "key", "endpoint"],
  },
  {
    sectionId: "providers",
    sectionLabel: "Providers",
    settingLabel: "Default model",
    keywords: ["model", "default model", "fallback model", "chat model", "llm", "gpt", "gpt-4", "gpt-4o", "claude", "sonnet", "opus", "haiku", "gemini", "pro", "flash"],
  },
  {
    sectionId: "providers",
    sectionLabel: "Providers",
    settingLabel: "API keys",
    keywords: ["api key", "api keys", "secret", "token", "credential", "bearer", "authentication", "auth", "login", "oauth"],
  },
  {
    sectionId: "providers",
    sectionLabel: "Providers",
    settingLabel: "Endpoint",
    keywords: ["endpoint", "url", "base url", "server", "proxy", "custom endpoint", "api url"],
  },
  {
    sectionId: "providers",
    sectionLabel: "Providers",
    settingLabel: "Embedding model",
    keywords: ["embedding", "embedding model", "file search", "vector", "rag", "index"],
  },
  {
    sectionId: "providers",
    sectionLabel: "Providers",
    settingLabel: "On-device model",
    keywords: ["device", "local model", "apple intelligence", "foundation models", "phi silica", "gemini nano"],
  },
  {
    sectionId: "memory",
    sectionLabel: "Memory",
    settingLabel: "Database",
    keywords: ["memory", "database", "db", "graph", "nodes", "edges", "knowledge", "semantic", "index"],
  },
  {
    sectionId: "memory",
    sectionLabel: "Memory",
    settingLabel: "Semantic file index",
    keywords: ["semantic", "file index", "scan", "workspace", "files", "rescan", "scan roots", "embeddings"],
  },
  {
    sectionId: "memory",
    sectionLabel: "Memory",
    settingLabel: "Dream cycle",
    keywords: ["dream", "cycle", "assistants", "background", "reviewer", "curator", "loops", "stale"],
  },
  {
    sectionId: "connect",
    sectionLabel: "Connect data",
    settingLabel: "Core context",
    keywords: ["connect", "core context", "data", "import", "sync", "integration"],
  },
  {
    sectionId: "connect",
    sectionLabel: "Connect data",
    settingLabel: "Memory import",
    keywords: ["memory import", "import", "log", "export", "memory log", "paste"],
  },
  {
    sectionId: "apps",
    sectionLabel: "Apps",
    settingLabel: "Apps",
    keywords: ["apps", "applications", "extensions", "plugins", "integrations", "app store", "install app"],
  },
  {
    sectionId: "devices",
    sectionLabel: "Devices",
    settingLabel: "Bluetooth",
    keywords: ["devices", "bluetooth", "omi device", "wearable", "pair", "connect device", "hardware", "sensor"],
  },
  {
    sectionId: "rewind",
    sectionLabel: "Rewind",
    settingLabel: "Screen capture",
    keywords: ["rewind", "screen capture", "screenshot", "capture", "recording", "screen", "display", "timeline", "history"],
  },
  {
    sectionId: "rewind",
    sectionLabel: "Rewind",
    settingLabel: "Audio recording",
    keywords: ["audio", "audio recording", "system audio", "sound", "microphone", "mic", "capture audio"],
  },
  {
    sectionId: "rewind",
    sectionLabel: "Rewind",
    settingLabel: "Storage",
    keywords: ["storage", "disk", "space", "retention", "auto delete", "delete", "cleanup", "recording quality"],
  },
  {
    sectionId: "rewind",
    sectionLabel: "Rewind",
    settingLabel: "Excluded apps",
    keywords: ["excluded", "exclude", "apps", "bundle id", "ignore", "filter", "battery", "optimization"],
  },
  {
    sectionId: "transcription",
    sectionLabel: "Transcription",
    settingLabel: "Transcription provider",
    keywords: ["transcription", "transcribe", "stt", "speech to text", "whisper", "provider", "local", "cloud", "subtitle"],
  },
  {
    sectionId: "transcription",
    sectionLabel: "Transcription",
    settingLabel: "Local Whisper model",
    keywords: ["whisper", "local whisper", "model", "stt model", "ggml", "turbo", "large", "small", "base", "download model"],
  },
  {
    sectionId: "transcription",
    sectionLabel: "Transcription",
    settingLabel: "Language mode",
    keywords: ["language", "language mode", "primary language", "bilingual", "locale", "translation"],
  },
  {
    sectionId: "transcription",
    sectionLabel: "Transcription",
    settingLabel: "Speaker diarization",
    keywords: ["diarization", "speaker", "speakers", "who spoke", "identify speaker", "diarization model"],
  },
  {
    sectionId: "transcription",
    sectionLabel: "Transcription",
    settingLabel: "Local VAD gate",
    keywords: ["vad", "voice activity", "gate", "silence", "noise", "threshold"],
  },
  {
    sectionId: "transcription",
    sectionLabel: "Transcription",
    settingLabel: "Custom vocabulary",
    keywords: ["vocabulary", "custom", "names", "brands", "terms", "replacement", "dictionary", "glossary"],
  },
  {
    sectionId: "transcription",
    sectionLabel: "Transcription",
    settingLabel: "Capture context for dictation",
    keywords: ["dictation", "capture context", "llm cleanup", "dictate", "voice typing", "speech"],
  },
  {
    sectionId: "location",
    sectionLabel: "Location",
    settingLabel: "Location capture",
    keywords: ["location", "gps", "location capture", "precise location", "geolocation", "maps", "place", "where", "privacy", "tracking"],
  },
  {
    sectionId: "overlay",
    sectionLabel: "Overlay",
    settingLabel: "Overlay style",
    keywords: ["overlay", "style", "opacity", "background", "position", "preset", "keyboard move", "meeting", "live"],
  },
  {
    sectionId: "notifications",
    sectionLabel: "Notifications",
    settingLabel: "Enabled",
    keywords: ["notifications", "notify", "alert", "enabled", "frequency", "focus", "task", "memory", "daily summary", "reminder"],
  },
  {
    sectionId: "privacy",
    sectionLabel: "Privacy",
    settingLabel: "Store audio recordings",
    keywords: ["privacy", "audio", "recordings", "store", "private", "cloud", "sync", "encryption", "secure"],
  },
  {
    sectionId: "privacy",
    sectionLabel: "Privacy",
    settingLabel: "Microphone",
    keywords: ["permission", "permissions", "microphone", "mic", "screen recording", "accessibility", "files", "grant", "tcc", "macos permission"],
  },
  {
    sectionId: "floatingBar",
    sectionLabel: "Floating Bar",
    settingLabel: "Notch overlay",
    keywords: ["notch", "floating", "bar", "floating bar", "overlay", "capture", "listening", "menu bar", "dock"],
  },
  {
    sectionId: "aiChat",
    sectionLabel: "AI Chat",
    settingLabel: "Agent engine",
    keywords: ["ai", "chat", "agent", "engine", "rotary", "direct", "rx4", "computer use", "scope", "tools", "session"],
  },
  {
    sectionId: "aiChat",
    sectionLabel: "AI Chat",
    settingLabel: "Provider mode",
    keywords: ["provider", "mode", "model", "preference", "fastest", "balanced", "smartest", "cheapest", "model preference"],
  },
  {
    sectionId: "aiChat",
    sectionLabel: "AI Chat",
    settingLabel: "System prompt",
    keywords: ["system prompt", "prompt", "instructions", "assistant", "custom instructions", "mobile instructions"],
  },
  {
    sectionId: "aiChat",
    sectionLabel: "AI Chat",
    settingLabel: "Backend auth token",
    keywords: ["backend", "auth", "token", "firebase", "firestore", "project", "api.omi.me", "id token"],
  },
  {
    sectionId: "agents",
    sectionLabel: "Agent Tools",
    settingLabel: "Agent engine",
    keywords: ["agents", "agent tools", "rotary", "direct", "engine", "rx4", "computer use"],
  },
  {
    sectionId: "agents",
    sectionLabel: "Agent Tools",
    settingLabel: "Rotary scope",
    keywords: ["scope", "coding", "computer-use", "research", "general"],
  },
  {
    sectionId: "agents",
    sectionLabel: "Agent Tools",
    settingLabel: "Skills and sessions",
    keywords: ["skill", "session", "subagent", "mcp", "relay", "browser extension"],
  },
  {
    sectionId: "advanced",
    sectionLabel: "Advanced",
    settingLabel: "Browser extension",
    keywords: ["advanced", "browser", "extension", "computer use", "install", "chrome", "firefox", "native messaging"],
  },
  {
    sectionId: "account",
    sectionLabel: "Account",
    settingLabel: "Plan usage",
    keywords: ["account", "plan", "usage", "subscription", "billing", "quota", "limits"],
  },
  {
    sectionId: "shortcuts",
    sectionLabel: "Shortcuts",
    settingLabel: "Record shortcut",
    keywords: ["shortcut", "shortcuts", "record", "hotkey", "keybinding", "keyboard", "agent shortcut", "dictation", "toggle notch", "open omi", "ask ai"],
  },
  {
    sectionId: "diagnostics",
    sectionLabel: "Diagnostics",
    settingLabel: "App version",
    keywords: ["diagnostics", "version", "os", "cpu", "memory", "disk", "uptime", "db size", "bluetooth", "system info", "debug"],
  },
  {
    sectionId: "general",
    sectionLabel: "General",
    settingLabel: "Notch overlay",
    keywords: ["general", "notch", "overlay", "launch at login", "startup", "autostart", "onboarding", "reset", "wipe", "sidebar", "tauri data"],
  },
  {
    sectionId: "about",
    sectionLabel: "About",
    settingLabel: "Download latest",
    keywords: ["about", "version", "download", "update", "release", "changelog", "latest"],
  },
];

function normalize(value: string): string {
  return value.trim().toLowerCase();
}

function wordMatch(haystack: string, needle: string): boolean {
  const words = haystack.split(/[\s,/_-]+/).filter(Boolean);
  return words.some((word) => word === needle);
}

function subsequenceMatch(haystack: string, needle: string): boolean {
  let index = 0;
  for (const character of haystack) {
    if (character === needle[index]) index += 1;
    if (index === needle.length) return true;
  }
  return false;
}

export function searchSettings(query: string): SettingSearchItem[] {
  const needle = normalize(query);
  if (!needle) return [];
  const tokens = needle.split(/\s+/).filter(Boolean);
  const scored: { item: SettingSearchItem; score: number }[] = [];

  for (const item of SETTINGS_INDEX) {
    const haystacks = [
      normalize(item.sectionLabel),
      normalize(item.settingLabel),
      ...item.keywords.map(normalize),
    ];

    let score = 0;
    for (const token of tokens) {
      let tokenScore = 0;
      for (const haystack of haystacks) {
        if (wordMatch(haystack, token)) {
          tokenScore = Math.max(tokenScore, 3);
        } else if (haystack.includes(token)) {
          tokenScore = Math.max(tokenScore, 2);
        } else if (subsequenceMatch(haystack, token)) {
          tokenScore = Math.max(tokenScore, 1);
        }
      }
      if (tokenScore === 0) {
        score = 0;
        break;
      }
      score += tokenScore;
    }

    if (score > 0) {
      scored.push({ item, score });
    }
  }

  scored.sort((a, b) => b.score - a.score);
  return scored.map((entry) => entry.item);
}
