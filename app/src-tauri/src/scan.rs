//! Workspace scanning with gbrain persistence, configurable depth, and caching.
//! Same roots as native FileIndexScanPolicy.standardScanRoots.
//! Results stored to memory graph so they survive restarts.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

use crate::embeddings::{document_is_indexable, read_indexable_content, WorkspaceDocument};
use crate::memory::MemoryDb;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSnapshot {
    pub file_count: usize,
    pub project_names: Vec<String>,
    pub applications: Vec<String>,
    pub technologies: Vec<String>,
    pub folders: Vec<String>,
    pub recent_files: Vec<String>,
    pub file_types: HashMap<String, usize>,
    pub depth: usize,
    pub duration_ms: u64,
    pub cached: bool,
    pub status: String,
}

const SKIP: &[&str] = &[
    ".Trash",
    "node_modules",
    ".git",
    "__pycache__",
    ".venv",
    "venv",
    ".cache",
    ".npm",
    ".yarn",
    "Pods",
    "DerivedData",
    ".build",
    "build",
    "dist",
    ".next",
    ".nuxt",
    "target",
    "vendor",
    "Library",
    ".local",
    ".cargo",
    ".rustup",
    ".bun",
    ".hermes",
    ".openclaw",
    ".mypy_cache",
    ".pytest_cache",
    ".terraform",
    ".serverless",
    ".dart_tool",
    "coverage",
];

const PROJECT_MARKERS: &[&str] = &[
    "package.json",
    "Cargo.toml",
    "Podfile",
    "go.mod",
    "requirements.txt",
    "Pipfile",
    "setup.py",
    "pyproject.toml",
    "build.gradle",
    "pom.xml",
    "CMakeLists.txt",
    "Makefile",
    "Package.swift",
    "Gemfile",
    "composer.json",
    "mix.exs",
    "pubspec.yaml",
    "Cargo.lock",
    "yarn.lock",
    "pnpm-lock.yaml",
    "bun.lockb",
    "Gemfile.lock",
    "Podfile.lock",
    "gradlew",
    "go.sum",
    "flake.nix",
    "shell.nix",
    "default.nix",
    "Dockerfile",
    "docker-compose.yml",
];

const TECH_MAP: &[(&str, &str)] = &[
    ("package.json", "JavaScript"),
    ("Cargo.toml", "Rust"),
    ("Cargo.lock", "Rust"),
    ("go.mod", "Go"),
    ("Package.swift", "Swift"),
    ("pyproject.toml", "Python"),
    ("requirements.txt", "Python"),
    ("Podfile", "iOS"),
    ("build.gradle", "Android/Kotlin"),
    ("pom.xml", "Java"),
    ("Gemfile", "Ruby"),
    ("composer.json", "PHP"),
    ("mix.exs", "Elixir"),
    ("pubspec.yaml", "Dart/Flutter"),
    ("flake.nix", "Nix"),
    ("gradlew", "Android/Kotlin"),
    ("Dockerfile", "Docker"),
    ("docker-compose.yml", "Docker"),
];

/// Cache TTL — rescans happen at most every 30s via the same MemoryDb.
const CACHE_TTL: Duration = Duration::from_secs(30);

/// File extensions whose contents are embedded into the knowledge graph.
pub const INDEXABLE_EXTENSIONS: &[&str] = &["md", "markdown", "txt", "org", "rst", "pdf"];

/// Files larger than this are skipped during content indexing (100 KB).
pub const MAX_FILE_SIZE_BYTES: u64 = 102400;

fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// Default scan roots (same as native `FileIndexScanPolicy.standardScanRoots`).
pub fn default_scan_roots() -> Vec<String> {
    vec![
        "Downloads".into(),
        "Documents".into(),
        "Desktop".into(),
        "Developer".into(),
        "Projects".into(),
        "Code".into(),
        "src".into(),
        "repos".into(),
        "Sites".into(),
        "/Applications".into(),
    ]
}

/// Resolve scan roots: use custom if provided, else fall back to defaults.
/// Custom paths may be absolute or resolved relative to home.
fn scan_roots(home: &Path, custom: Option<&[String]>) -> Vec<(String, PathBuf)> {
    let names = custom.unwrap_or(&[]);
    if names.is_empty() {
        // Fall back to defaults
        let defs = default_scan_roots();
        let mut roots: Vec<(String, PathBuf)> = defs
            .iter()
            .map(|n| {
                let p = resolve_scan_root(home, n);
                (n.clone(), p)
            })
            .filter(|(_, p)| p.is_dir())
            .collect();
        let apps = PathBuf::from("/Applications");
        if apps.is_dir() && !roots.iter().any(|(n, _)| n == "/Applications") {
            roots.push(("/Applications".into(), apps));
        }
        roots
    } else {
        names
            .iter()
            .filter_map(|n| {
                let p = resolve_scan_root(home, n);
                if validate_scan_root(&p).is_err() {
                    None
                } else if p.is_dir() {
                    Some((n.clone(), p))
                } else {
                    None
                }
            })
            .collect()
    }
}

fn resolve_scan_root(home: &Path, root: &str) -> PathBuf {
    if root == "~" {
        home.to_path_buf()
    } else if let Some(relative) = root.strip_prefix("~/") {
        home.join(relative)
    } else if root.starts_with('/') {
        PathBuf::from(root)
    } else {
        home.join(root)
    }
}

/// Reject scan roots that contain `..` components or are not absolute after expansion.
fn validate_scan_root(path: &Path) -> Result<(), String> {
    if path
        .components()
        .any(|c| c == std::path::Component::ParentDir)
    {
        return Err("Scan root cannot contain '..' components".into());
    }
    if !path.is_absolute() {
        return Err("Scan root must resolve to an absolute path".into());
    }
    Ok(())
}

struct Hit {
    #[allow(dead_code)]
    folder: String,
    filename: String,
    path: PathBuf,
    modified: SystemTime,
    is_app: bool,
    is_project_marker: bool,
    ext: String,
}

pub fn scan_workspace_with_roots(custom: Option<&[String]>) -> ScanSnapshot {
    scan_workspace_depth(3, custom)
}

pub fn scan_workspace_depth(max_depth: usize, custom_roots: Option<&[String]>) -> ScanSnapshot {
    let start = std::time::Instant::now();
    let home = home_dir();
    let mut hits: Vec<Hit> = Vec::new();
    let mut folder_counts: HashMap<String, usize> = HashMap::new();

    for (folder, root) in scan_roots(&home, custom_roots) {
        walk(&root, &folder, 0, max_depth, &mut hits, &mut folder_counts);
    }

    let file_count = hits.len();
    let mut file_types: HashMap<String, usize> = HashMap::new();
    for h in &hits {
        if !h.is_app {
            *file_types.entry(h.ext.clone()).or_default() += 1;
        }
    }

    let mut project_names: Vec<String> = hits
        .iter()
        .filter(|h| h.is_project_marker)
        .filter_map(|h| h.path.parent())
        .filter_map(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    let n_projects = project_names.len();
    project_names.sort();
    project_names.truncate(200);

    let mut applications: Vec<String> = hits
        .iter()
        .filter(|h| h.is_app)
        .map(|h| h.filename.trim_end_matches(".app").to_string())
        .collect::<HashSet<_>>()
        .into_iter()
        .collect();
    applications.sort();
    applications.truncate(80);

    let mut tech_set: HashSet<String> = HashSet::new();
    for h in &hits {
        if h.is_project_marker {
            for (marker, tech) in TECH_MAP {
                if h.filename == *marker {
                    tech_set.insert((*tech).into());
                }
            }
        }
    }
    let mut technologies: Vec<String> = tech_set.into_iter().collect();
    technologies.sort();

    let mut folders: Vec<(String, usize)> = folder_counts.into_iter().collect();
    folders.sort_by_key(|entry| std::cmp::Reverse(entry.1));
    let folders: Vec<String> = folders
        .into_iter()
        .take(8)
        .map(|(n, c)| format!("{n} ({c})"))
        .collect();

    let mut recent = hits;
    recent.sort_by_key(|entry| std::cmp::Reverse(entry.modified));
    let recent_files: Vec<String> = recent
        .into_iter()
        .filter(|h| !h.filename.starts_with("CleanShot ") && h.filename != ".DS_Store" && !h.is_app)
        .take(10)
        .map(|h| h.filename)
        .collect();

    let duration_ms = start.elapsed().as_millis() as u64;

    ScanSnapshot {
        file_count,
        project_names,
        applications,
        technologies,
        folders,
        recent_files,
        file_types,
        depth: max_depth,
        duration_ms,
        cached: false,
        status: if file_count == 0 {
            "No readable files yet — grant Full Disk Access and rescan.".into()
        } else {
            format!("Mapped {file_count} files across {} projects", n_projects)
        },
    }
}

pub fn workspace_documents(
    custom_roots: Option<&[String]>,
    limit: usize,
    max_bytes: usize,
) -> Vec<WorkspaceDocument> {
    let home = home_dir();
    let mut documents = Vec::new();
    for (_, root) in scan_roots(&home, custom_roots) {
        collect_documents(&root, 0, 3, limit, max_bytes, &mut documents);
        if documents.len() >= limit {
            break;
        }
    }
    documents
}

/// Persist scan results to gbrain memory graph so they survive restarts.
pub fn persist_scan(memory: &MemoryDb, snap: &ScanSnapshot) -> Result<(), String> {
    let json = serde_json::to_string(snap).unwrap_or_default();
    memory
        .brain()
        .put_page("scan-meta", "Workspace Scan", "scan", &json, "scan")
        .map_err(|e| format!("save scan meta: {e}"))?;

    // Store each project as a page node linked from 'scan'
    for name in &snap.project_names {
        let slug = format!("project-{}", slugify(name));
        let _ = memory.brain().put_page(&slug, name, "project", "", "scan");
        let _ = memory.brain().add_link("scan-meta", &slug, "contains");
    }

    for app_name in &snap.applications {
        let slug = format!("app-{}", slugify(app_name));
        let _ = memory
            .brain()
            .put_page(&slug, app_name, "application", "", "scan");
        let _ = memory.brain().add_link("scan-meta", &slug, "found_app");
    }

    for tech in &snap.technologies {
        let _ = memory.brain().add_tag("scan-meta", tech);
    }

    Ok(())
}

/// Read markdown/text files under the scan roots and embed their contents into
/// the knowledge graph as `document` pages. Returns the number of files indexed.
pub fn index_file_contents(memory: &MemoryDb, roots: &[String]) -> Result<usize, String> {
    let home = home_dir();
    let resolved = scan_roots(&home, Some(roots));
    let mut count = 0usize;
    for (_, root) in resolved {
        index_contents_dir(&root, 0, 3, memory, &mut count);
    }
    Ok(count)
}

fn index_contents_dir(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    memory: &MemoryDb,
    count: &mut usize,
) {
    if depth > max_depth {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();

        if name.starts_with('.') {
            if SKIP.iter().any(|s| *s == name) {
                continue;
            }
            if depth == 0 {
                continue;
            }
        }
        if SKIP.iter().any(|s| *s == name) {
            continue;
        }

        let meta = match entry.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };

        if meta.is_dir() {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            if ext == "app" {
                continue;
            }
            index_contents_dir(&path, depth + 1, max_depth, memory, count);
            continue;
        }

        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !INDEXABLE_EXTENSIONS.iter().any(|e| *e == ext) {
            continue;
        }
        if meta.len() > MAX_FILE_SIZE_BYTES {
            continue;
        }

        let Ok(content) = read_indexable_content(&path) else {
            continue;
        };
        let content = content.trim();
        if content.is_empty() {
            continue;
        }

        let id = path.to_string_lossy().into_owned();
        let label = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| id.clone());
        let _ = memory
            .brain()
            .put_page(&id, &label, "document", content, "file_scan");
        *count += 1;
    }
}

/// Cached scan: avoids rescans within CACHE_TTL.
pub fn cached_scan(memory: &MemoryDb, custom_roots: Option<&[String]>) -> ScanSnapshot {
    let cache_key = scan_cache_key(custom_roots);
    let mut last_scan = CACHED_SCAN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((ref cached_key, ref cached, ref time)) = *last_scan {
        if cached_key == &cache_key && time.elapsed().ok().map(|d| d < CACHE_TTL).unwrap_or(false) {
            let mut s = cached.clone();
            s.cached = true;
            return s;
        }
    }
    let snap = scan_workspace_with_roots(custom_roots);
    let _ = persist_scan(memory, &snap);
    *last_scan = Some((cache_key, snap.clone(), SystemTime::now()));
    snap
}

fn scan_cache_key(custom_roots: Option<&[String]>) -> Vec<String> {
    custom_roots.unwrap_or(&[]).to_vec()
}

pub fn slugify(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .chars()
        .take(48)
        .collect()
}

type CachedScan = (Vec<String>, ScanSnapshot, SystemTime);

static CACHED_SCAN: std::sync::LazyLock<Mutex<Option<CachedScan>>> =
    std::sync::LazyLock::new(|| Mutex::new(None));

fn walk(
    dir: &Path,
    folder: &str,
    depth: usize,
    max_depth: usize,
    hits: &mut Vec<Hit>,
    folder_counts: &mut HashMap<String, usize>,
) {
    if depth > max_depth {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();

        // Skip hidden dirs/files (including .env files)
        if name.starts_with('.') {
            if SKIP.iter().any(|s| *s == name) {
                continue;
            }
            // At depth 0 skip all dotdirs; deeper allow .config/ etc
            if depth == 0 {
                continue;
            }
        }
        if SKIP.iter().any(|s| *s == name) {
            continue;
        }

        let meta = entry.metadata().ok();
        let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
        let modified = meta
            .as_ref()
            .and_then(|m| m.modified().ok())
            .unwrap_or(SystemTime::UNIX_EPOCH);

        if is_dir {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_lowercase();
            if ext == "app" {
                hits.push(Hit {
                    folder: folder.into(),
                    filename: name,
                    path: path.clone(),
                    modified,
                    is_app: true,
                    is_project_marker: false,
                    ext: String::new(),
                });
                *folder_counts.entry(folder.into()).or_default() += 1;
                continue;
            }
            walk(&path, folder, depth + 1, max_depth, hits, folder_counts);
            continue;
        }

        let is_project_marker = PROJECT_MARKERS.iter().any(|m| *m == name);
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();

        if !document_is_indexable(&path) && !is_project_marker {
            continue;
        }

        hits.push(Hit {
            folder: folder.into(),
            filename: name,
            path,
            modified,
            is_app: false,
            is_project_marker,
            ext,
        });
        *folder_counts.entry(folder.into()).or_default() += 1;

        if hits.len() > 50_000 {
            return;
        }
    }
}

fn collect_documents(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    limit: usize,
    max_bytes: usize,
    documents: &mut Vec<WorkspaceDocument>,
) {
    if depth > max_depth || documents.len() >= limit {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if documents.len() >= limit {
            return;
        }
        let path = entry.path();
        if path
            .file_name()
            .is_some_and(|name| SKIP.contains(&name.to_string_lossy().as_ref()))
        {
            continue;
        }
        if path.is_dir() {
            collect_documents(&path, depth + 1, max_depth, limit, max_bytes, documents);
        } else if document_is_indexable(&path)
            && path
                .metadata()
                .map(|metadata| metadata.len() <= max_bytes as u64)
                .unwrap_or(false)
        {
            if let Ok(content) = read_indexable_content(&path) {
                let content = content.trim();
                if !content.is_empty() {
                    documents.push(WorkspaceDocument {
                        path: path.to_string_lossy().into_owned(),
                        content: content.chars().take(max_bytes).collect(),
                    });
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_returns_status() {
        let snap = scan_workspace_depth(3, None);
        assert!(!snap.status.is_empty());
    }

    #[test]
    fn depth_changes_results() {
        let s3 = scan_workspace_depth(3, None);
        let s1 = scan_workspace_depth(1, None);
        // Depth 3 should find at least as many as depth 1
        assert!(s3.file_count >= s1.file_count);
    }

    #[test]
    fn cache_key_keeps_root_configurations_separate() {
        assert_ne!(
            scan_cache_key(Some(&["Projects".to_string()])),
            scan_cache_key(Some(&["Documents".to_string()]))
        );
    }

    #[test]
    fn expands_home_shorthand_in_custom_roots() {
        let home = Path::new("/Users/omi");
        assert_eq!(resolve_scan_root(home, "~"), PathBuf::from("/Users/omi"));
        assert_eq!(
            resolve_scan_root(home, "~/Code"),
            PathBuf::from("/Users/omi/Code")
        );
        assert_eq!(
            resolve_scan_root(home, "/tmp/work"),
            PathBuf::from("/tmp/work")
        );
    }

    #[test]
    fn validate_scan_root_rejects_parent_dir_components() {
        assert!(validate_scan_root(Path::new("/Users/omi/../etc")).is_err());
        assert!(validate_scan_root(Path::new("/Users/omi/Projects/../etc")).is_err());
    }

    #[test]
    fn validate_scan_root_accepts_clean_absolute_paths() {
        assert!(validate_scan_root(Path::new("/Users/omi/Projects")).is_ok());
        assert!(validate_scan_root(Path::new("/Applications")).is_ok());
    }
}
