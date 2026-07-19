use super::*;

fn normalize_note_path(path: &str) -> Result<String, String> {
    let path = path.trim().replace('\\', "/");
    if path.is_empty() || path.starts_with('/') || path.contains('\0') {
        return Err("note path must be a non-empty relative path".to_string());
    }
    let parts = path.split('/').collect::<Vec<_>>();
    if parts
        .iter()
        .any(|part| part.is_empty() || *part == "." || *part == "..")
    {
        return Err("note path cannot contain empty, . or .. segments".to_string());
    }
    if !path.ends_with(".md") {
        return Err("note path must end in .md".to_string());
    }
    Ok(path)
}

fn note_summary(body: &str, summary: Option<&str>) -> String {
    summary
        .filter(|summary| !summary.trim().is_empty())
        .map(str::trim)
        .map(str::to_owned)
        .unwrap_or_else(|| {
            body.split_whitespace()
                .take(48)
                .collect::<Vec<_>>()
                .join(" ")
        })
}

fn row_note(row: &rusqlite::Row<'_>) -> rusqlite::Result<Note> {
    Ok(Note {
        path: row.get(0)?,
        title: row.get(1)?,
        body: row.get(2)?,
        summary: row.get(3)?,
        source: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
    })
}

fn tree_note(note: Note) -> NoteTreeNode {
    NoteTreeNode {
        path: note.path,
        title: note.title,
        summary: note.summary,
        source: note.source,
        created_at: note.created_at,
        updated_at: note.updated_at,
    }
}

fn fts_query(query: &str) -> String {
    query
        .split_whitespace()
        .filter(|term| !term.is_empty())
        .map(|term| format!("\"{}\"*", term.replace('"', "")))
        .collect::<Vec<_>>()
        .join(" AND ")
}

fn unified_diff(old: &str, new: &str) -> String {
    if old == new {
        return String::new();
    }
    let old = old.lines().collect::<Vec<_>>();
    let new = new.lines().collect::<Vec<_>>();
    let prefix = old
        .iter()
        .zip(&new)
        .take_while(|(left, right)| left == right)
        .count();
    let suffix = old[prefix..]
        .iter()
        .rev()
        .zip(new[prefix..].iter().rev())
        .take_while(|(left, right)| left == right)
        .count()
        .min(old.len() - prefix)
        .min(new.len() - prefix);
    let old_changed = &old[prefix..old.len() - suffix];
    let new_changed = &new[prefix..new.len() - suffix];
    let mut diff = format!(
        "--- current\n+++ proposed\n@@ -{},{} +{},{} @@\n",
        prefix + 1,
        old_changed.len(),
        prefix + 1,
        new_changed.len()
    );
    for line in old_changed {
        diff.push('-');
        diff.push_str(line);
        diff.push('\n');
    }
    for line in new_changed {
        diff.push('+');
        diff.push_str(line);
        diff.push('\n');
    }
    diff
}

impl MemoryDb {
    pub fn list_note_notebooks(&self) -> Result<Vec<NoteNotebook>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut statement = conn
            .prepare("SELECT name, color FROM note_notebooks ORDER BY name")
            .map_err(|e| e.to_string())?;
        let notebooks = statement
            .query_map([], |row| {
                Ok(NoteNotebook {
                    name: row.get(0)?,
                    color: row.get(1)?,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(notebooks)
    }

    pub fn create_note_notebook(&self, name: &str, color: &str) -> Result<NoteNotebook, String> {
        let name = name.trim();
        if name.is_empty()
            || name.contains('/')
            || name.contains('\\')
            || name == "."
            || name == ".."
        {
            return Err("notebook name must be a single non-empty folder name".to_string());
        }
        let color = color.trim();
        if !color.starts_with('#')
            || color.len() != 7
            || !color[1..]
                .chars()
                .all(|character| character.is_ascii_hexdigit())
        {
            return Err("notebook color must be a hex color".to_string());
        }
        let notebook = NoteNotebook {
            name: name.to_string(),
            color: color.to_string(),
        };
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO note_notebooks (name, color) VALUES (?1, ?2) ON CONFLICT(name) DO UPDATE SET color = excluded.color",
            params![notebook.name, notebook.color],
        )
        .map_err(|e| e.to_string())?;
        Ok(notebook)
    }

    pub fn list_notes_tree(&self) -> Result<Vec<NoteTreeNode>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut statement = conn
            .prepare("SELECT path, title, body, summary, source, created_at, updated_at FROM notes ORDER BY path")
            .map_err(|e| e.to_string())?;
        let notes = statement
            .query_map([], row_note)
            .map_err(|e| e.to_string())?
            .map(|row| row.map(tree_note))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(notes)
    }

    pub fn get_note(&self, path: &str) -> Result<Note, String> {
        let path = normalize_note_path(path)?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.query_row(
            "SELECT path, title, body, summary, source, created_at, updated_at FROM notes WHERE path = ?1",
            [path],
            row_note,
        )
        .map_err(|error| match error {
            rusqlite::Error::QueryReturnedNoRows => "note not found".to_string(),
            _ => error.to_string(),
        })
    }

    pub fn create_note(
        &self,
        path: &str,
        title: &str,
        body: &str,
        summary: Option<&str>,
        source: &str,
    ) -> Result<Note, String> {
        let path = normalize_note_path(path)?;
        let title = title.trim();
        if title.is_empty() {
            return Err("note title is required".to_string());
        }
        let source = source.trim();
        if source.is_empty() {
            return Err("note source is required".to_string());
        }
        let summary = note_summary(body, summary);
        let now = chrono::Utc::now().to_rfc3339();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        match conn.execute(
            "INSERT INTO notes (path, title, body, summary, source, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
            params![path, title, body, summary, source, now],
        ) {
            Ok(_) => Ok(Note {
                path,
                title: title.to_string(),
                body: body.to_string(),
                summary,
                source: source.to_string(),
                created_at: now.clone(),
                updated_at: now,
            }),
            Err(rusqlite::Error::SqliteFailure(error, _))
                if error.code == rusqlite::ErrorCode::ConstraintViolation =>
            {
                Err("note already exists; propose an overwrite instead".to_string())
            }
            Err(error) => Err(error.to_string()),
        }
    }

    pub fn rename_note(&self, path: &str, title: &str) -> Result<Note, String> {
        let path = normalize_note_path(path)?;
        let title = title.trim();
        if title.is_empty() {
            return Err("note title is required".to_string());
        }
        let updated_at = chrono::Utc::now().to_rfc3339();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let changed = conn
            .execute(
                "UPDATE notes SET title = ?1, updated_at = ?2 WHERE path = ?3",
                params![title, updated_at, path],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err("note not found".to_string());
        }
        conn.query_row(
            "SELECT path, title, body, summary, source, created_at, updated_at FROM notes WHERE path = ?1",
            [path],
            row_note,
        )
        .map_err(|e| e.to_string())
    }

    pub fn move_note(&self, old_path: &str, new_path: &str) -> Result<Note, String> {
        let old_path = normalize_note_path(old_path)?;
        let new_path = normalize_note_path(new_path)?;
        let updated_at = chrono::Utc::now().to_rfc3339();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let exists: bool = conn
            .query_row("SELECT 1 FROM notes WHERE path = ?1", [&new_path], |_| {
                Ok(())
            })
            .is_ok();
        if exists {
            return Err("A note already exists at the destination path".to_string());
        }
        let changed = conn
            .execute(
                "UPDATE notes SET path = ?1, updated_at = ?2 WHERE path = ?3",
                params![new_path, updated_at, old_path],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err("note not found".to_string());
        }
        conn.query_row(
            "SELECT path, title, body, summary, source, created_at, updated_at FROM notes WHERE path = ?1",
            [new_path],
            row_note,
        )
        .map_err(|e| e.to_string())
    }

    pub fn delete_note(&self, path: &str) -> Result<(), String> {
        let path = normalize_note_path(path)?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let changed = conn
            .execute("DELETE FROM notes WHERE path = ?1", [path])
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err("note not found".to_string());
        }
        Ok(())
    }

    pub fn propose_note_overwrite(
        &self,
        path: &str,
        body: &str,
        summary: Option<&str>,
    ) -> Result<NoteOverwriteProposal, String> {
        let current = self.get_note(path)?;
        let summary = note_summary(body, summary);
        Ok(NoteOverwriteProposal {
            path: current.path,
            title: current.title,
            expected_old_body: current.body.clone(),
            proposed_body: body.to_string(),
            summary,
            diff: unified_diff(&current.body, body),
        })
    }

    pub fn apply_note_overwrite(
        &self,
        path: &str,
        expected_old_body: &str,
        body: &str,
        summary: Option<&str>,
    ) -> Result<Note, String> {
        let path = normalize_note_path(path)?;
        let summary = note_summary(body, summary);
        let updated_at = chrono::Utc::now().to_rfc3339();
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let changed = conn
            .execute(
                "UPDATE notes SET body = ?1, summary = ?2, updated_at = ?3 WHERE path = ?4 AND body = ?5",
                params![body, summary, updated_at, path, expected_old_body],
            )
            .map_err(|e| e.to_string())?;
        if changed == 0 {
            return Err("note changed or was not found; request a new review diff".to_string());
        }
        conn.query_row(
            "SELECT path, title, body, summary, source, created_at, updated_at FROM notes WHERE path = ?1",
            [path],
            row_note,
        )
        .map_err(|e| e.to_string())
    }

    pub fn search_notes(&self, query: &str, limit: usize) -> Result<Vec<NoteSearchHit>, String> {
        let query = fts_query(query);
        if query.is_empty() {
            return Ok(Vec::new());
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut statement = conn
            .prepare(
                "SELECT n.path, n.title, n.body, n.summary, n.source, n.created_at, n.updated_at, bm25(notes_fts)
                 FROM notes_fts JOIN notes n ON n.path = notes_fts.path
                 WHERE notes_fts MATCH ?1 ORDER BY bm25(notes_fts), n.path LIMIT ?2",
            )
            .map_err(|e| e.to_string())?;
        let hits = statement
            .query_map(params![query, limit.min(100) as i64], |row| {
                let note = row_note(row)?;
                let score = row.get::<_, f64>(7)? as f32;
                Ok(NoteSearchHit {
                    note: tree_note(note),
                    score,
                })
            })
            .map_err(|e| e.to_string())?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string())?;
        Ok(hits)
    }

    pub fn note_context(&self, query: &str, limit: usize) -> Result<String, String> {
        const MAX_NOTE_CHARS: usize = 1_600;
        let hits = self.search_notes(query, limit)?;
        if hits.is_empty() {
            return Ok(String::new());
        }
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut context = String::from("Relevant local notes:\n");
        for hit in hits {
            let body = conn
                .query_row(
                    "SELECT body FROM notes WHERE path = ?1",
                    [&hit.note.path],
                    |row| row.get::<_, String>(0),
                )
                .map_err(|e| e.to_string())?;
            context.push_str(&format!(
                "\n{} ({})\n{}\n",
                hit.note.title,
                hit.note.path,
                body.chars().take(MAX_NOTE_CHARS).collect::<String>()
            ));
        }
        Ok(context)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn note_overwrites_require_a_matching_reviewed_body() {
        let dir = TempDir::new().expect("temp dir");
        let db = MemoryDb::open_at(dir.path().join("memory.db")).expect("db");
        db.create_note("work/plan.md", "Plan", "one\ntwo", None, "manual")
            .expect("create");
        let proposal = db
            .propose_note_overwrite("work/plan.md", "one\nthree", None)
            .expect("proposal");
        assert_eq!(proposal.expected_old_body, "one\ntwo");
        assert_eq!(
            proposal.diff,
            "--- current\n+++ proposed\n@@ -2,1 +2,1 @@\n-two\n+three\n"
        );
        assert!(db
            .apply_note_overwrite("work/plan.md", "stale", "one\nthree", None)
            .is_err());
        let note = db
            .apply_note_overwrite(
                "work/plan.md",
                &proposal.expected_old_body,
                &proposal.proposed_body,
                Some(&proposal.summary),
            )
            .expect("apply");
        assert_eq!(note.body, "one\nthree");
    }

    #[test]
    fn notes_are_searchable_and_paths_stay_inside_the_vault() {
        let dir = TempDir::new().expect("temp dir");
        let db = MemoryDb::open_at(dir.path().join("memory.db")).expect("db");
        db.create_note(
            "people/ada.md",
            "Ada",
            "Ada plans the launch.",
            None,
            "manual",
        )
        .expect("create");
        assert_eq!(db.search_notes("launch", 5).expect("search").len(), 1);
        assert!(db
            .create_note("../outside.md", "No", "", None, "manual")
            .is_err());
        assert!(db.get_note("/absolute.md").is_err());
    }

    #[test]
    fn note_titles_can_be_renamed_without_moving_the_file() {
        let dir = TempDir::new().expect("temp dir");
        let db = MemoryDb::open_at(dir.path().join("memory.db")).expect("db");
        db.create_note(
            "people/ada.md",
            "Ada",
            "Ada plans the launch.",
            None,
            "manual",
        )
        .expect("create");
        let note = db
            .rename_note("people/ada.md", "Ada Lovelace")
            .expect("rename");
        assert_eq!(note.path, "people/ada.md");
        assert_eq!(note.title, "Ada Lovelace");
        assert!(db.rename_note("people/ada.md", " ").is_err());
    }

    #[test]
    fn deleting_a_note_removes_it_from_the_vault_and_search() {
        let dir = TempDir::new().expect("temp dir");
        let db = MemoryDb::open_at(dir.path().join("memory.db")).expect("db");
        db.create_note(
            "people/ada.md",
            "Ada",
            "Ada plans the launch.",
            None,
            "manual",
        )
        .expect("create");
        db.delete_note("people/ada.md").expect("delete");
        assert!(db.get_note("people/ada.md").is_err());
        assert!(db.search_notes("launch", 5).expect("search").is_empty());
        assert!(db.delete_note("people/ada.md").is_err());
    }
}
