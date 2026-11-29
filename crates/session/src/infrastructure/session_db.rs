//! The session database, `<state dir>/sessions.db`: every saved session of every project and
//! their marks, in one SQLite file the terminal and the desktop app share. WAL mode lets both
//! read while one writes; writers take turns (a busy wait of a few seconds), so the two never
//! corrupt each other. Each session keeps the key it has always had (the path of its old file,
//! `<state>/sessions/<project hash>/<time>-<pid>.json`), so marks and callers carry over, and
//! a revision so a save can tell when someone else has written the session since it was read.
//!
//! The first open imports the JSON files and the marks file the store used to keep, then leaves
//! them where they are as a backup.

use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};

use crate::domain::saved_session::SavedSession;
use crate::domain::session_meta::{Meta, MetaStore};
use crate::infrastructure::saved_session_wire;

/// The database file, in the state folder.
pub const DB_FILE: &str = "sessions.db";

/// The layout this build reads and writes (`PRAGMA user_version`). A newer database is left
/// alone rather than written by an older program.
const SCHEMA: i64 = 1;

/// How long a writer waits for the other program's write to finish.
const BUSY_WAIT: Duration = Duration::from_secs(5);

const CREATE: &str = "
CREATE TABLE IF NOT EXISTS sessions (
    key      TEXT PRIMARY KEY,
    project  TEXT NOT NULL,
    saved_ms INTEGER NOT NULL,
    turns    INTEGER NOT NULL,
    rev      INTEGER NOT NULL,
    body     TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS sessions_by_project ON sessions (project, saved_ms DESC);
CREATE INDEX IF NOT EXISTS sessions_by_time ON sessions (saved_ms DESC);
CREATE TABLE IF NOT EXISTS marks (
    key      TEXT PRIMARY KEY,
    tags     TEXT NOT NULL,
    pinned   INTEGER NOT NULL,
    archived INTEGER NOT NULL
);
CREATE VIRTUAL TABLE IF NOT EXISTS sessions_text USING fts5 (key UNINDEXED, text);
";

/// One stored session.
#[derive(Debug, Clone)]
pub struct Row {
    pub key: PathBuf,
    pub saved: SavedSession,
    /// Bumped by every save.
    pub rev: u64,
    /// Size of the stored session.
    pub bytes: u64,
}

/// Where a save went: the key it was written under (a new one when the session had been
/// written by someone else since it was read) and its new revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    pub key: PathBuf,
    pub rev: u64,
}

fn io(e: rusqlite::Error) -> std::io::Error {
    std::io::Error::other(e)
}

fn key_text(key: &Path) -> String {
    key.to_string_lossy().into_owned()
}

/// The state folder a session key belongs to: the parent of the `sessions` folder it names.
pub fn state_of_key(key: &Path) -> Option<PathBuf> {
    key.ancestors()
        .find(|a| a.file_name().is_some_and(|n| n == "sessions"))
        .and_then(Path::parent)
        .map(Path::to_path_buf)
}

/// Opens (creating, and on first use importing the old files) the database in `state_dir`.
pub fn open(state_dir: &Path) -> std::io::Result<Connection> {
    std::fs::create_dir_all(state_dir)?;
    let path = state_dir.join(DB_FILE);
    let fresh = !path.exists();
    let mut conn = Connection::open(&path).map_err(io)?;
    if fresh {
        restrict(&path);
    }
    conn.busy_timeout(BUSY_WAIT).map_err(io)?;
    conn.pragma_update(None, "journal_mode", "WAL").map_err(io)?;
    conn.pragma_update(None, "synchronous", "NORMAL").map_err(io)?;
    let version: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0)).map_err(io)?;
    if version > SCHEMA {
        return Err(std::io::Error::other(format!(
            "{} was written by a newer version (layout {version}); update to use it",
            path.display()
        )));
    }
    if version < SCHEMA {
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).map_err(io)?;
        // Another program may have set it up while this one waited for the lock.
        let again: i64 = tx.pragma_query_value(None, "user_version", |r| r.get(0)).map_err(io)?;
        if again < SCHEMA {
            tx.execute_batch(CREATE).map_err(io)?;
            import_files(&tx, state_dir)?;
            tx.pragma_update(None, "user_version", SCHEMA).map_err(io)?;
        }
        tx.commit().map_err(io)?;
    }
    Ok(conn)
}

#[cfg(unix)]
fn restrict(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict(_path: &Path) {}

/// Every session file and the marks file of the old store, taken in as they are. A file
/// that can't be read is skipped (it stays on disk).
fn import_files(conn: &Connection, state_dir: &Path) -> std::io::Result<()> {
    let root = state_dir.join("sessions");
    let entries = std::fs::read_dir(&root).into_iter().flatten().filter_map(|e| e.ok().map(|e| e.path()));
    let files = entries.flat_map(|p| {
        if p.is_dir() {
            std::fs::read_dir(p).into_iter().flatten().filter_map(|e| e.ok().map(|e| e.path())).collect()
        } else {
            vec![p]
        }
    });
    for path in files.filter(|p| p.extension().is_some_and(|x| x == "json")) {
        let Some(saved) = std::fs::read_to_string(&path).ok().and_then(|t| saved_session_wire::parse(&t).ok()) else {
            continue;
        };
        insert(conn, &path, &saved, 1)?;
    }
    for (key, meta) in crate::infrastructure::session_meta::load_file(state_dir).entries() {
        put_mark(conn, key, meta)?;
    }
    Ok(())
}

/// Everything searchable about a session, one line per piece.
fn search_text(saved: &SavedSession) -> String {
    let mut lines = vec![saved.sessions.title().unwrap_or_default()];
    for turn in saved.sessions.log() {
        lines.push(turn.prompt.clone());
        lines.push(turn.reply.clone());
        lines.extend(turn.tools.iter().cloned());
    }
    lines.join("\n")
}

fn insert(conn: &Connection, key: &Path, saved: &SavedSession, rev: u64) -> std::io::Result<()> {
    let key = key_text(key);
    let body = saved_session_wire::render_full(saved);
    conn.execute(
        "INSERT INTO sessions (key, project, saved_ms, turns, rev, body) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT (key) DO UPDATE SET project = excluded.project, saved_ms = excluded.saved_ms,
             turns = excluded.turns, rev = excluded.rev, body = excluded.body",
        params![key, saved.project, to_i64(saved.saved_ms), to_i64(saved.sessions.turns() as u64), to_i64(rev), body],
    )
    .map_err(io)?;
    conn.execute("DELETE FROM sessions_text WHERE key = ?1", params![key]).map_err(io)?;
    conn.execute("INSERT INTO sessions_text (key, text) VALUES (?1, ?2)", params![key, search_text(saved)]).map_err(io)?;
    Ok(())
}

fn to_i64(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn to_u64(n: i64) -> u64 {
    u64::try_from(n).unwrap_or(0)
}

/// Saves `saved` under `key`. `base` is the revision the caller read (`None` for a new
/// session). When the stored session has moved on since (another program saved it), the
/// save goes to `fork_key()` instead, so neither side's turns are lost.
pub fn save(conn: &mut Connection, key: &Path, saved: &SavedSession, base: Option<u64>, fork_key: impl Fn(&Connection) -> PathBuf) -> std::io::Result<Written> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).map_err(io)?;
    let stored: Option<i64> = tx
        .query_row("SELECT rev FROM sessions WHERE key = ?1", params![key_text(key)], |r| r.get(0))
        .optional()
        .map_err(io)?;
    let written = match (stored.map(to_u64), base) {
        (None, _) => Written { key: key.to_path_buf(), rev: 1 },
        (Some(now), Some(read)) if now == read => Written { key: key.to_path_buf(), rev: now + 1 },
        _ => Written { key: fork_key(&tx), rev: 1 },
    };
    insert(&tx, &written.key, saved, written.rev)?;
    tx.commit().map_err(io)?;
    Ok(written)
}

fn row_of(key: String, body: String, rev: i64) -> Option<Row> {
    let saved = saved_session_wire::parse(&body).ok()?;
    Some(Row { key: PathBuf::from(key), bytes: body.len() as u64, saved, rev: to_u64(rev) })
}

/// The session stored under `key`.
pub fn get(conn: &Connection, key: &Path) -> std::io::Result<Option<Row>> {
    let found: Option<(String, String, i64)> = conn
        .query_row("SELECT key, body, rev FROM sessions WHERE key = ?1", params![key_text(key)], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .optional()
        .map_err(io)?;
    Ok(found.and_then(|(k, b, r)| row_of(k, b, r)))
}

/// Whether a session is stored under `key`.
pub fn exists(conn: &Connection, key: &Path) -> bool {
    conn.query_row("SELECT 1 FROM sessions WHERE key = ?1", params![key_text(key)], |_| Ok(()))
        .optional()
        .ok()
        .flatten()
        .is_some()
}

fn rows(conn: &Connection, sql: &str, args: &[&dyn rusqlite::ToSql]) -> std::io::Result<Vec<Row>> {
    let mut stmt = conn.prepare(sql).map_err(io)?;
    let found = stmt
        .query_map(args, |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))
        .map_err(io)?
        .filter_map(Result::ok)
        .filter_map(|(k, b, r)| row_of(k, b, r))
        .collect();
    Ok(found)
}

/// Every session of the project keyed `project`, newest first.
pub fn of_project(conn: &Connection, project: &str) -> std::io::Result<Vec<Row>> {
    rows(conn, "SELECT key, body, rev FROM sessions WHERE project = ?1 ORDER BY saved_ms DESC, key DESC", &[&project])
}

/// Every session, newest first.
pub fn all(conn: &Connection) -> std::io::Result<Vec<Row>> {
    rows(conn, "SELECT key, body, rev FROM sessions ORDER BY saved_ms DESC, key DESC", &[])
}

/// The keys of the sessions whose text matches every word of `query`, best first.
pub fn search(conn: &Connection, query: &str) -> std::io::Result<Vec<PathBuf>> {
    // Each word as a quoted prefix term, so punctuation in what was typed is never syntax.
    let terms: Vec<String> = query
        .split_whitespace()
        .map(|w| format!("\"{}\"*", w.replace('"', "\"\"")))
        .collect();
    if terms.is_empty() {
        return Ok(Vec::new());
    }
    let mut stmt = conn
        .prepare("SELECT key FROM sessions_text WHERE sessions_text MATCH ?1 ORDER BY rank")
        .map_err(io)?;
    let keys = stmt
        .query_map(params![terms.join(" AND ")], |r| r.get::<_, String>(0))
        .map_err(io)?
        .filter_map(Result::ok)
        .map(PathBuf::from)
        .collect();
    Ok(keys)
}

/// Deletes the session stored under `key` (and its marks). True when there was one.
pub fn delete(conn: &Connection, key: &Path) -> std::io::Result<bool> {
    let key = key_text(key);
    let n = conn.execute("DELETE FROM sessions WHERE key = ?1", params![key]).map_err(io)?;
    conn.execute("DELETE FROM sessions_text WHERE key = ?1", params![key]).map_err(io)?;
    conn.execute("DELETE FROM marks WHERE key = ?1", params![crate::domain::session_meta::key_of(Path::new(&key))]).map_err(io)?;
    Ok(n > 0)
}

fn put_mark(conn: &Connection, key: &str, meta: &Meta) -> std::io::Result<()> {
    let tags = serde_json::to_string(&meta.tags).map_err(std::io::Error::other)?;
    conn.execute(
        "INSERT INTO marks (key, tags, pinned, archived) VALUES (?1, ?2, ?3, ?4)
         ON CONFLICT (key) DO UPDATE SET tags = excluded.tags, pinned = excluded.pinned, archived = excluded.archived",
        params![key, tags, meta.pinned, meta.archived],
    )
    .map_err(io)?;
    Ok(())
}

/// Every session's marks.
pub fn marks(conn: &Connection) -> std::io::Result<MetaStore> {
    let mut stmt = conn.prepare("SELECT key, tags, pinned, archived FROM marks").map_err(io)?;
    let entries = stmt
        .query_map([], |r| {
            let tags: String = r.get(1)?;
            Ok((
                r.get::<_, String>(0)?,
                Meta { tags: serde_json::from_str(&tags).unwrap_or_default(), pinned: r.get(2)?, archived: r.get(3)? },
            ))
        })
        .map_err(io)?
        .filter_map(Result::ok)
        .collect();
    Ok(MetaStore::from_entries(entries))
}

/// Replaces every session's marks with `store` (an empty mark is dropped).
pub fn save_marks(conn: &mut Connection, store: &MetaStore) -> std::io::Result<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).map_err(io)?;
    tx.execute("DELETE FROM marks", []).map_err(io)?;
    for (key, meta) in store.entries() {
        if meta.pinned || meta.archived || !meta.tags.is_empty() {
            put_mark(&tx, key, meta)?;
        }
    }
    tx.commit().map_err(io)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::session::Sessions;
    use crate::domain::turn_record::TurnRecord;
    use jev_shared::ProviderId;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("jev-sessdb-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn saved(project: &str, prompt: &str, reply: &str, at: u64) -> SavedSession {
        let mut sessions = Sessions::new();
        let tools = if prompt.contains("lexer") { vec!["Edit src/lexer.rs".to_string()] } else { Vec::new() };
        sessions.record(TurnRecord {
            prompt: prompt.into(),
            provider: ProviderId::Claude,
            model: "m".into(),
            reply: reply.into(),
            tools,
            ok: true,
        });
        SavedSession { project: project.into(), saved_ms: at, sessions, current: None }
    }

    #[test]
    fn a_session_round_trips_with_its_whole_reply() {
        let state = temp("roundtrip");
        let mut db = open(&state).unwrap();
        let key = state.join("sessions/abc/1-1.json");
        let long = "r".repeat(20_000);
        let w = save(&mut db, &key, &saved("/p", "hi", &long, 5), None, |_| unreachable!()).unwrap();
        assert_eq!(w, Written { key: key.clone(), rev: 1 });
        let row = get(&db, &key).unwrap().unwrap();
        assert_eq!(row.saved.sessions.log()[0].reply.len(), 20_000, "nothing cut off");
        assert_eq!(row.rev, 1);
        assert_eq!(state_of_key(&key), Some(state.clone()));
        assert_eq!(of_project(&db, "/p").unwrap().len(), 1);
        assert!(exists(&db, &key));
        assert!(delete(&db, &key).unwrap());
        assert!(get(&db, &key).unwrap().is_none());
    }

    #[test]
    fn a_save_over_someone_else_s_write_goes_to_a_new_key() {
        let state = temp("conflict");
        let mut a = open(&state).unwrap();
        let mut b = open(&state).unwrap();
        let key = state.join("sessions/abc/1-1.json");
        let fork = state.join("sessions/abc/2-1.json");
        save(&mut a, &key, &saved("/p", "one", "x", 1), None, |_| unreachable!()).unwrap();
        // Both read revision 1; b saves first, so a's save may not overwrite it.
        let w = save(&mut b, &key, &saved("/p", "one + b", "x", 2), Some(1), |_| unreachable!()).unwrap();
        assert_eq!(w.rev, 2);
        let w = save(&mut a, &key, &saved("/p", "one + a", "x", 3), Some(1), |_| fork.clone()).unwrap();
        assert_eq!(w, Written { key: fork.clone(), rev: 1 });
        assert_eq!(get(&a, &key).unwrap().unwrap().saved.sessions.log()[0].prompt, "one + b");
        assert_eq!(get(&a, &fork).unwrap().unwrap().saved.sessions.log()[0].prompt, "one + a");
    }

    #[test]
    fn the_first_open_takes_in_the_old_files_and_marks_and_leaves_them() {
        let state = temp("import");
        let dir = state.join("sessions/abc");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("10-1.json");
        std::fs::write(&file, saved_session_wire::render(&saved("/p", "fix the lexer", "done", 10))).unwrap();
        std::fs::write(dir.join("11-1.json"), "{ broken").unwrap();
        let legacy = state.join("sessions/def.json");
        std::fs::write(&legacy, saved_session_wire::render(&saved("/q", "old one", "ok", 9))).unwrap();
        std::fs::write(
            state.join("session-meta.json"),
            "{\"10-1\": {\"tags\": [\"x\"], \"pinned\": true}}",
        )
        .unwrap();
        let db = open(&state).unwrap();
        let everything = all(&db).unwrap();
        assert_eq!(everything.len(), 2, "the broken file is skipped");
        assert_eq!(everything[0].key, file);
        assert!(marks(&db).unwrap().is_pinned(&file));
        assert!(file.exists() && legacy.exists(), "the files stay as a backup");
        // A second open imports nothing again.
        std::fs::write(dir.join("12-1.json"), saved_session_wire::render(&saved("/p", "late", "x", 12))).unwrap();
        drop(db);
        assert_eq!(all(&open(&state).unwrap()).unwrap().len(), 2);
    }

    #[test]
    fn search_finds_words_in_any_turn() {
        let state = temp("search");
        let mut db = open(&state).unwrap();
        let (a, b) = (state.join("sessions/x/1-1.json"), state.join("sessions/x/2-1.json"));
        save(&mut db, &a, &saved("/p", "fix the lexer", "Done, lexer fixed.", 1), None, |_| unreachable!()).unwrap();
        save(&mut db, &b, &saved("/p", "write docs", "Docs about the parser.", 2), None, |_| unreachable!()).unwrap();
        assert_eq!(search(&db, "lex").unwrap(), vec![a.clone()]);
        assert_eq!(search(&db, "parser docs").unwrap(), vec![b.clone()]);
        assert!(search(&db, "\"quoted\" (odd) *").unwrap().is_empty(), "punctuation is not syntax");
        assert_eq!(search(&db, "lexer.rs").unwrap(), vec![a], "tools are searched too");
    }

    #[test]
    fn marks_replace_and_drop_empty_ones() {
        let state = temp("marks");
        let mut db = open(&state).unwrap();
        let key = state.join("sessions/x/1-1.json");
        let mut m = MetaStore::default();
        m.update(&key, |meta| meta.pinned = true);
        save_marks(&mut db, &m).unwrap();
        assert!(marks(&db).unwrap().is_pinned(&key));
        m.update(&key, |meta| meta.pinned = false);
        save_marks(&mut db, &m).unwrap();
        assert!(marks(&db).unwrap().entries().is_empty());
    }

    #[test]
    fn a_newer_layout_is_left_alone() {
        let state = temp("newer");
        let db = open(&state).unwrap();
        db.pragma_update(None, "user_version", SCHEMA + 1).unwrap();
        drop(db);
        let err = open(&state).unwrap_err().to_string();
        assert!(err.contains("newer version"), "{err}");
    }
}
