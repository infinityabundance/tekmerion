//! Native Rust port of `dev/todo_tracker/storage.py` (T11.131.7e).
//!
//! SQLite state for the standalone TODO tracker, using the system libsqlite3 C
//! API (same schema and database format as the Python prototype).

use std::collections::BTreeMap;
use std::ffi::{CStr, CString};
use std::fs;
use std::os::raw::{c_char, c_int, c_void};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::tools::dev_todo_tracker_parser::Row;
use crate::tools::py_json::{self, ParseOptions, J};

pub const STATUSES: &[&str] = &[
    "unaudited",
    "open",
    "in_progress",
    "partial",
    "blocked",
    "completed_with_evidence",
    "historically_complete_unverified",
    "stale",
    "regressed",
    "duplicate",
    "superseded",
    "standing",
];
pub const COMPLETED_STATUSES: &[&str] = &["completed_with_evidence"];
pub const HISTORICAL_UNVERIFIED: &[&str] = &["historically_complete_unverified"];
pub const OUTSTANDING_STATUSES: &[&str] = &[
    "unaudited",
    "open",
    "in_progress",
    "partial",
    "blocked",
    "stale",
    "regressed",
    "historically_complete_unverified",
];
pub const EXECUTABLE_STATUSES: &[&str] = &[
    "open",
    "in_progress",
    "partial",
    "stale",
    "regressed",
    "historically_complete_unverified",
];
pub const HISTORICAL_STATES: &[&str] = &[
    "HISTORICALLY_MARKED_COMPLETE",
    "SUPPORTING_EVIDENCE_LOCATED",
    "ACCEPTANCE_CRITERIA_VERIFIED",
];
pub const PROSE_CLASSES: &[&str] = &["informational", "actionable", "uncertain-actionable"];
pub const STATE_SCHEMA_VERSION: i64 = 2;

pub const FIELDS: &[&str] = &[
    "id",
    "original_id",
    "kind",
    "section_slug",
    "section_path",
    "heading",
    "document_order",
    "line_start",
    "line_end",
    "indent",
    "checkbox",
    "text",
    "title",
    "acceptance",
    "requirement_digest",
    "status",
    "disposition",
    "dependencies",
    "parent_id",
    "duplicate_of",
    "uncertain",
    "removed",
    "evidence",
    "blocker",
    "next_action",
    "status_locked",
    "audited",
    "audit_note",
    "audit_revision",
    "audited_at_revision",
    "created_revision",
    "updated_revision",
    "historical_marked_complete",
    "evidence_located",
    "acceptance_verified",
    "verification_note",
];

const SCHEMA: &str = r#"
PRAGMA journal_mode = WAL;
PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS sections (
    slug TEXT PRIMARY KEY, heading TEXT NOT NULL, path TEXT NOT NULL,
    level INTEGER NOT NULL, line INTEGER NOT NULL, document_order INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS requirements (
    id TEXT PRIMARY KEY, original_id TEXT, kind TEXT NOT NULL,
    section_slug TEXT NOT NULL, section_path TEXT NOT NULL, heading TEXT NOT NULL,
    document_order INTEGER NOT NULL, line_start INTEGER NOT NULL, line_end INTEGER NOT NULL,
    indent INTEGER NOT NULL, checkbox TEXT, text TEXT NOT NULL, title TEXT NOT NULL,
    acceptance TEXT NOT NULL, requirement_digest TEXT NOT NULL, status TEXT NOT NULL,
    disposition TEXT NOT NULL, dependencies TEXT NOT NULL DEFAULT '[]', parent_id TEXT,
    duplicate_of TEXT, uncertain INTEGER NOT NULL DEFAULT 0, removed INTEGER NOT NULL DEFAULT 0,
    evidence TEXT NOT NULL DEFAULT '[]', blocker TEXT NOT NULL DEFAULT '',
    next_action TEXT NOT NULL DEFAULT '', status_locked INTEGER NOT NULL DEFAULT 0,
    audited INTEGER NOT NULL DEFAULT 0, audit_note TEXT NOT NULL DEFAULT '',
    audit_revision TEXT, audited_at_revision TEXT, created_revision TEXT,
    updated_revision TEXT,
    historical_marked_complete INTEGER NOT NULL DEFAULT 0,
    evidence_located INTEGER NOT NULL DEFAULT 0,
    acceptance_verified INTEGER NOT NULL DEFAULT 0,
    verification_note TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS history (
    seq INTEGER PRIMARY KEY AUTOINCREMENT, requirement_id TEXT NOT NULL, revision TEXT,
    classification TEXT NOT NULL, snapshot TEXT NOT NULL, at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS attempts (
    seq INTEGER PRIMARY KEY AUTOINCREMENT, requirement_id TEXT NOT NULL,
    attempt_no INTEGER NOT NULL, start_revision TEXT, end_revision TEXT,
    action TEXT NOT NULL DEFAULT '', result TEXT NOT NULL DEFAULT '',
    tests TEXT NOT NULL DEFAULT '', evidence TEXT NOT NULL DEFAULT '[]',
    remaining TEXT NOT NULL DEFAULT '', blocker TEXT NOT NULL DEFAULT '',
    next_action TEXT NOT NULL DEFAULT '', opened_at TEXT NOT NULL,
    closed_at TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS deferrals (
    seq INTEGER PRIMARY KEY AUTOINCREMENT, requirement_id TEXT NOT NULL,
    reason TEXT NOT NULL, revision TEXT, resolved INTEGER NOT NULL DEFAULT 0,
    at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS audit_log (
    seq INTEGER PRIMARY KEY AUTOINCREMENT, requirement_id TEXT NOT NULL,
    status_before TEXT, status_after TEXT NOT NULL, note TEXT NOT NULL DEFAULT '',
    revision TEXT, at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS prose_review (
    id TEXT PRIMARY KEY, section_slug TEXT NOT NULL, section_path TEXT NOT NULL,
    line_start INTEGER NOT NULL, line_end INTEGER NOT NULL, digest TEXT NOT NULL,
    classification TEXT NOT NULL, rationale TEXT NOT NULL, cue INTEGER NOT NULL DEFAULT 0,
    captured_item_id TEXT, reviewed INTEGER NOT NULL DEFAULT 0, text_excerpt TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS duplicate_review (
    requirement_id TEXT PRIMARY KEY, base_id TEXT NOT NULL, verdict TEXT NOT NULL,
    rationale TEXT NOT NULL, final_id TEXT NOT NULL, reviewed INTEGER NOT NULL DEFAULT 0);
"#;

#[repr(C)]
struct Sqlite3 {
    _private: [u8; 0],
}
#[repr(C)]
struct Sqlite3Stmt {
    _private: [u8; 0],
}

#[link(name = "sqlite3")]
extern "C" {
    fn sqlite3_open_v2(
        filename: *const c_char,
        db: *mut *mut Sqlite3,
        flags: c_int,
        zvfs: *const c_char,
    ) -> c_int;
    fn sqlite3_close(db: *mut Sqlite3) -> c_int;
    fn sqlite3_exec(
        db: *mut Sqlite3,
        sql: *const c_char,
        callback: *const c_void,
        arg: *mut c_void,
        errmsg: *mut *mut c_char,
    ) -> c_int;
    fn sqlite3_free(ptr: *mut c_void);
    fn sqlite3_errmsg(db: *mut Sqlite3) -> *const c_char;
    fn sqlite3_prepare_v2(
        db: *mut Sqlite3,
        sql: *const c_char,
        n_byte: c_int,
        stmt: *mut *mut Sqlite3Stmt,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_step(stmt: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_finalize(stmt: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_bind_text(
        stmt: *mut Sqlite3Stmt,
        idx: c_int,
        value: *const c_char,
        n: c_int,
        destructor: *const c_void,
    ) -> c_int;
    fn sqlite3_bind_int64(stmt: *mut Sqlite3Stmt, idx: c_int, value: i64) -> c_int;
    fn sqlite3_bind_null(stmt: *mut Sqlite3Stmt, idx: c_int) -> c_int;
    fn sqlite3_column_type(stmt: *mut Sqlite3Stmt, col: c_int) -> c_int;
    fn sqlite3_column_text(stmt: *mut Sqlite3Stmt, col: c_int) -> *const u8;
    fn sqlite3_column_bytes(stmt: *mut Sqlite3Stmt, col: c_int) -> c_int;
    fn sqlite3_column_int64(stmt: *mut Sqlite3Stmt, col: c_int) -> i64;
    fn sqlite3_column_count(stmt: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_column_name(stmt: *mut Sqlite3Stmt, col: c_int) -> *const c_char;
    fn sqlite3_last_insert_rowid(db: *mut Sqlite3) -> i64;
    fn sqlite3_busy_timeout(db: *mut Sqlite3, ms: c_int) -> c_int;
}

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_OPEN_READWRITE: c_int = 2;
const SQLITE_OPEN_CREATE: c_int = 4;
const SQLITE_NULL: c_int = 5;
const SQLITE_INTEGER: c_int = 1;
const SQLITE_TRANSIENT: *const c_void = !0usize as *const c_void;

#[derive(Debug, Clone)]
pub enum SqlVal {
    Text(String),
    Int(i64),
    Null,
}

pub struct Db {
    db: *mut Sqlite3,
}

impl Drop for Db {
    fn drop(&mut self) {
        if !self.db.is_null() {
            unsafe {
                sqlite3_close(self.db);
            }
        }
    }
}

impl Db {
    pub fn open(path: &Path) -> Result<Db, String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)
                    .map_err(|error| format!("cannot create {}: {error}", parent.display()))?;
            }
        }
        let c_path = CString::new(path.to_string_lossy().as_bytes())
            .map_err(|_| "path contains NUL".to_string())?;
        let mut db: *mut Sqlite3 = std::ptr::null_mut();
        let rc = unsafe {
            sqlite3_open_v2(
                c_path.as_ptr(),
                &mut db,
                SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE,
                std::ptr::null(),
            )
        };
        if rc != SQLITE_OK {
            let message = if !db.is_null() {
                let text = unsafe {
                    let err = sqlite3_errmsg(db);
                    if err.is_null() {
                        "sqlite open failed".to_string()
                    } else {
                        CStr::from_ptr(err).to_string_lossy().into_owned()
                    }
                };
                unsafe { sqlite3_close(db) };
                text
            } else {
                "sqlite open failed".to_string()
            };
            return Err(message);
        }
        unsafe {
            sqlite3_busy_timeout(db, 30000);
        }
        let db = Db { db };
        db.exec("PRAGMA foreign_keys = ON")?;
        db.exec("PRAGMA journal_mode = WAL")?;
        Ok(db)
    }

    fn error(&self) -> String {
        unsafe {
            let err = sqlite3_errmsg(self.db);
            if err.is_null() {
                "sqlite error".to_string()
            } else {
                CStr::from_ptr(err).to_string_lossy().into_owned()
            }
        }
    }

    pub fn exec(&self, sql: &str) -> Result<(), String> {
        let c_sql = CString::new(sql.as_bytes()).map_err(|_| "SQL contains NUL".to_string())?;
        let mut errmsg: *mut c_char = std::ptr::null_mut();
        let rc = unsafe {
            sqlite3_exec(
                self.db,
                c_sql.as_ptr(),
                std::ptr::null(),
                std::ptr::null_mut(),
                &mut errmsg,
            )
        };
        if rc != SQLITE_OK {
            let message = if !errmsg.is_null() {
                let text = unsafe { CStr::from_ptr(errmsg) }
                    .to_string_lossy()
                    .into_owned();
                unsafe { sqlite3_free(errmsg as *mut c_void) };
                text
            } else {
                self.error()
            };
            return Err(message);
        }
        Ok(())
    }

    pub fn run(&self, sql: &str, params: &[SqlVal]) -> Result<(), String> {
        let c_sql = CString::new(sql.as_bytes()).map_err(|_| "SQL contains NUL".to_string())?;
        let mut stmt: *mut Sqlite3Stmt = std::ptr::null_mut();
        let rc = unsafe {
            sqlite3_prepare_v2(self.db, c_sql.as_ptr(), -1, &mut stmt, std::ptr::null_mut())
        };
        if rc != SQLITE_OK {
            return Err(self.error());
        }
        let result = (|| {
            for (i, param) in params.iter().enumerate() {
                let idx = (i + 1) as c_int;
                let rc = match param {
                    SqlVal::Text(text) => unsafe {
                        sqlite3_bind_text(
                            stmt,
                            idx,
                            text.as_ptr() as *const c_char,
                            text.len() as c_int,
                            SQLITE_TRANSIENT,
                        )
                    },
                    SqlVal::Int(value) => unsafe { sqlite3_bind_int64(stmt, idx, *value) },
                    SqlVal::Null => unsafe { sqlite3_bind_null(stmt, idx) },
                };
                if rc != SQLITE_OK {
                    return Err(self.error());
                }
            }
            let rc = unsafe { sqlite3_step(stmt) };
            if rc != SQLITE_DONE && rc != SQLITE_ROW {
                return Err(self.error());
            }
            Ok(())
        })();
        unsafe {
            sqlite3_finalize(stmt);
        }
        result
    }

    pub fn query(&self, sql: &str, params: &[SqlVal]) -> Result<Vec<Row>, String> {
        let c_sql = CString::new(sql.as_bytes()).map_err(|_| "SQL contains NUL".to_string())?;
        let mut stmt: *mut Sqlite3Stmt = std::ptr::null_mut();
        let rc = unsafe {
            sqlite3_prepare_v2(self.db, c_sql.as_ptr(), -1, &mut stmt, std::ptr::null_mut())
        };
        if rc != SQLITE_OK {
            return Err(self.error());
        }
        let result = (|| {
            for (i, param) in params.iter().enumerate() {
                let idx = (i + 1) as c_int;
                let rc = match param {
                    SqlVal::Text(text) => unsafe {
                        sqlite3_bind_text(
                            stmt,
                            idx,
                            text.as_ptr() as *const c_char,
                            text.len() as c_int,
                            SQLITE_TRANSIENT,
                        )
                    },
                    SqlVal::Int(value) => unsafe { sqlite3_bind_int64(stmt, idx, *value) },
                    SqlVal::Null => unsafe { sqlite3_bind_null(stmt, idx) },
                };
                if rc != SQLITE_OK {
                    return Err(self.error());
                }
            }
            let ncols = unsafe { sqlite3_column_count(stmt) };
            let mut names: Vec<String> = Vec::new();
            for col in 0..ncols {
                let ptr = unsafe { sqlite3_column_name(stmt, col) };
                let name = if ptr.is_null() {
                    format!("col{col}")
                } else {
                    unsafe { CStr::from_ptr(ptr) }
                        .to_string_lossy()
                        .into_owned()
                };
                names.push(name);
            }
            let mut rows: Vec<Row> = Vec::new();
            loop {
                let rc = unsafe { sqlite3_step(stmt) };
                if rc == SQLITE_DONE {
                    break;
                }
                if rc != SQLITE_ROW {
                    return Err(self.error());
                }
                let mut row = Row::new();
                for col in 0..ncols {
                    let typ = unsafe { sqlite3_column_type(stmt, col) };
                    let value = if typ == SQLITE_NULL {
                        J::Null
                    } else if typ == SQLITE_INTEGER {
                        J::int(unsafe { sqlite3_column_int64(stmt, col) })
                    } else {
                        let ptr = unsafe { sqlite3_column_text(stmt, col) };
                        let len = unsafe { sqlite3_column_bytes(stmt, col) } as usize;
                        if ptr.is_null() {
                            J::Null
                        } else {
                            let bytes = unsafe { std::slice::from_raw_parts(ptr, len) };
                            J::Str(String::from_utf8_lossy(bytes).into_owned())
                        }
                    };
                    row.insert(names[col as usize].clone(), value);
                }
                rows.push(row);
            }
            Ok(rows)
        })();
        unsafe {
            sqlite3_finalize(stmt);
        }
        result
    }

    pub fn last_insert_rowid(&self) -> i64 {
        unsafe { sqlite3_last_insert_rowid(self.db) }
    }

    pub fn with_transaction<T>(
        &self,
        f: impl FnOnce(&Db) -> Result<T, String>,
    ) -> Result<T, String> {
        self.exec("BEGIN IMMEDIATE")?;
        match f(self) {
            Ok(value) => {
                self.exec("COMMIT")?;
                Ok(value)
            }
            Err(error) => {
                let _ = self.exec("ROLLBACK");
                Err(error)
            }
        }
    }
}

pub fn now_iso() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = seconds.div_euclid(86400);
    let rem = seconds.rem_euclid(86400);
    let z = days + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = (z - era * 146097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;
    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}+00:00")
}

fn j_truthy(value: Option<&J>) -> bool {
    match value {
        None | Some(J::Null) => false,
        Some(J::Bool(b)) => *b,
        Some(J::Int(v)) => *v != 0,
        Some(J::UInt(v)) => *v != 0,
        Some(J::Str(s)) => !s.is_empty(),
        Some(J::Arr(a)) => !a.is_empty(),
        Some(J::Obj(o)) => !o.is_empty(),
        _ => true,
    }
}

fn json_list(value: Option<&J>) -> String {
    match value {
        Some(J::Arr(_)) => value
            .map(|v| v.dumps_canonical(false))
            .unwrap_or_else(|| "[]".into()),
        _ => "[]".into(),
    }
}

fn j_to_db_val(field: &str, value: Option<&J>) -> SqlVal {
    let nullable = matches!(
        field,
        "original_id"
            | "checkbox"
            | "parent_id"
            | "duplicate_of"
            | "audit_revision"
            | "audited_at_revision"
            | "created_revision"
            | "updated_revision"
    );
    if matches!(field, "dependencies" | "evidence") {
        return SqlVal::Text(json_list(value));
    }
    if matches!(
        field,
        "uncertain"
            | "removed"
            | "status_locked"
            | "audited"
            | "historical_marked_complete"
            | "evidence_located"
            | "acceptance_verified"
    ) {
        return SqlVal::Int(if j_truthy(value) { 1 } else { 0 });
    }
    match value {
        None | Some(J::Null) => {
            if nullable {
                SqlVal::Null
            } else if matches!(
                field,
                "document_order" | "line_start" | "line_end" | "indent"
            ) {
                SqlVal::Int(0)
            } else {
                SqlVal::Text(String::new())
            }
        }
        Some(J::Int(v)) => SqlVal::Int(*v),
        Some(J::UInt(v)) => SqlVal::Int(*v as i64),
        Some(J::Bool(b)) => SqlVal::Int(if *b { 1 } else { 0 }),
        Some(J::Str(s)) => SqlVal::Text(s.clone()),
        Some(other) => SqlVal::Text(other.dumps_default(true)),
    }
}

fn db_row(row: &Row) -> Vec<SqlVal> {
    FIELDS
        .iter()
        .map(|field| j_to_db_val(field, row.get(*field)))
        .collect()
}

fn parse_json_array(value: &J) -> J {
    let text = match value {
        J::Str(s) => s.as_str(),
        _ => return J::Arr(Vec::new()),
    };
    match py_json::parse(text, ParseOptions::relaxed()) {
        Ok(value @ J::Arr(_)) => value,
        _ => J::Arr(Vec::new()),
    }
}

pub fn row_to_dict(mut row: Row) -> Row {
    for field in ["dependencies", "evidence"] {
        let parsed = parse_json_array(row.get(field).unwrap_or(&J::Null));
        row.insert(field.to_string(), parsed);
    }
    for field in [
        "uncertain",
        "removed",
        "status_locked",
        "audited",
        "historical_marked_complete",
        "evidence_located",
        "acceptance_verified",
    ] {
        let truthy = j_truthy(row.get(field));
        row.insert(field.to_string(), J::bool(truthy));
    }
    row
}

pub fn init_schema(db: &Db) -> Result<(), String> {
    db.exec(SCHEMA)?;
    let columns = db.query("PRAGMA table_info(requirements)", &[])?;
    let mut names: Vec<String> = Vec::new();
    for row in columns {
        if let Some(name) = row.get("name").and_then(J::as_str) {
            names.push(name.to_string());
        }
    }
    let additions = [
        ("audited", "INTEGER NOT NULL DEFAULT 0"),
        ("audit_note", "TEXT NOT NULL DEFAULT ''"),
        ("historical_marked_complete", "INTEGER NOT NULL DEFAULT 0"),
        ("evidence_located", "INTEGER NOT NULL DEFAULT 0"),
        ("acceptance_verified", "INTEGER NOT NULL DEFAULT 0"),
        ("verification_note", "TEXT NOT NULL DEFAULT ''"),
    ];
    for (name, ddl) in additions {
        if !names.iter().any(|n| n == name) {
            db.exec(&format!("ALTER TABLE requirements ADD COLUMN {name} {ddl}"))?;
        }
    }
    let current = get_meta(db, "schema_version", None)?;
    match current {
        None => set_meta(
            db,
            "schema_version",
            Some(&STATE_SCHEMA_VERSION.to_string()),
        )?,
        Some(value) => {
            if value.trim().parse::<i64>().unwrap_or(0) < STATE_SCHEMA_VERSION {
                set_meta(
                    db,
                    "schema_version",
                    Some(&STATE_SCHEMA_VERSION.to_string()),
                )?;
            }
        }
    }
    Ok(())
}

pub fn set_meta(db: &Db, key: &str, value: Option<&str>) -> Result<(), String> {
    match value {
        None => db.run(
            "DELETE FROM meta WHERE key = ?",
            &[SqlVal::Text(key.to_string())],
        ),
        Some(value) => db.run(
            "INSERT INTO meta(key, value) VALUES(?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            &[
                SqlVal::Text(key.to_string()),
                SqlVal::Text(value.to_string()),
            ],
        ),
    }
}

pub fn get_meta(db: &Db, key: &str, default: Option<&str>) -> Result<Option<String>, String> {
    let rows = db.query(
        "SELECT value FROM meta WHERE key = ?",
        &[SqlVal::Text(key.to_string())],
    )?;
    if let Some(row) = rows.first() {
        match row.get("value") {
            Some(J::Str(text)) => Ok(Some(text.clone())),
            Some(J::Int(v)) => Ok(Some(v.to_string())),
            _ => Ok(default.map(str::to_string)),
        }
    } else {
        Ok(default.map(str::to_string))
    }
}

pub fn save_section(db: &Db, section: &Row, order: i64) -> Result<(), String> {
    let get = |key: &str| -> SqlVal {
        match section.get(key) {
            Some(J::Int(v)) => SqlVal::Int(*v),
            Some(J::Str(s)) => SqlVal::Text(s.clone()),
            Some(J::Null) | None => SqlVal::Null,
            Some(other) => SqlVal::Text(other.py_str()),
        }
    };
    db.run(
        "INSERT INTO sections(slug, heading, path, level, line, document_order) VALUES(?, ?, ?, ?, ?, ?) ON CONFLICT(slug) DO UPDATE SET heading=excluded.heading, path=excluded.path, level=excluded.level, line=excluded.line, document_order=excluded.document_order",
        &[get("slug"), get("heading"), get("path"), get("level"), get("line"), SqlVal::Int(order)],
    )
}

pub fn upsert_requirement(db: &Db, row: &Row) -> Result<(), String> {
    let data = db_row(row);
    let placeholders = vec!["?"; FIELDS.len()].join(", ");
    let updates = FIELDS
        .iter()
        .filter(|field| **field != "id")
        .map(|field| format!("{field}=excluded.{field}"))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "INSERT INTO requirements({}) VALUES({}) ON CONFLICT(id) DO UPDATE SET {}",
        FIELDS.join(", "),
        placeholders,
        updates
    );
    db.run(&sql, &data)
}

pub fn get_requirement(db: &Db, requirement_id: &str) -> Result<Option<Row>, String> {
    let rows = db.query(
        "SELECT * FROM requirements WHERE id = ?",
        &[SqlVal::Text(requirement_id.to_string())],
    )?;
    Ok(rows.into_iter().next().map(row_to_dict))
}

pub fn find_requirement(db: &Db, needle: &str) -> Result<Option<Row>, String> {
    if let Some(row) = get_requirement(db, needle)? {
        return Ok(Some(row));
    }
    let rows = db.query(
        "SELECT * FROM requirements WHERE original_id = ? ORDER BY document_order LIMIT 1",
        &[SqlVal::Text(needle.to_string())],
    )?;
    Ok(rows.into_iter().next().map(row_to_dict))
}

pub fn list_requirements(db: &Db, include_removed: bool) -> Result<Vec<Row>, String> {
    let mut sql = "SELECT * FROM requirements".to_string();
    if !include_removed {
        sql.push_str(" WHERE removed = 0");
    }
    sql.push_str(" ORDER BY document_order, id");
    let rows = db.query(&sql, &[])?;
    Ok(rows.into_iter().map(row_to_dict).collect())
}

pub fn mark_removed(db: &Db, requirement_id: &str, revision: &str) -> Result<(), String> {
    db.run(
        "UPDATE requirements SET removed = 1, updated_revision = ? WHERE id = ?",
        &[
            SqlVal::Text(revision.to_string()),
            SqlVal::Text(requirement_id.to_string()),
        ],
    )
}

pub fn rename_requirement(db: &Db, old_id: &str, new_id: &str) -> Result<bool, String> {
    let old_rows = db.query(
        "SELECT 1 FROM requirements WHERE id = ?",
        &[SqlVal::Text(old_id.to_string())],
    )?;
    if old_rows.is_empty() {
        return Ok(false);
    }
    let new_rows = db.query(
        "SELECT 1 FROM requirements WHERE id = ?",
        &[SqlVal::Text(new_id.to_string())],
    )?;
    if !new_rows.is_empty() {
        return Ok(false);
    }
    db.run(
        "UPDATE requirements SET id = ? WHERE id = ?",
        &[
            SqlVal::Text(new_id.to_string()),
            SqlVal::Text(old_id.to_string()),
        ],
    )?;
    for table in ["history", "attempts", "deferrals", "audit_log"] {
        db.run(
            &format!("UPDATE {table} SET requirement_id = ? WHERE requirement_id = ?"),
            &[
                SqlVal::Text(new_id.to_string()),
                SqlVal::Text(old_id.to_string()),
            ],
        )?;
    }
    for column in ["parent_id", "duplicate_of"] {
        db.run(
            &format!("UPDATE requirements SET {column} = ? WHERE {column} = ?"),
            &[
                SqlVal::Text(new_id.to_string()),
                SqlVal::Text(old_id.to_string()),
            ],
        )?;
    }
    Ok(true)
}

pub fn history_add(
    db: &Db,
    requirement_id: &str,
    revision: &str,
    classification: &str,
    snapshot: &J,
) -> Result<(), String> {
    db.run(
        "INSERT INTO history(requirement_id, revision, classification, snapshot, at) VALUES(?, ?, ?, ?, ?)",
        &[
            SqlVal::Text(requirement_id.to_string()),
            SqlVal::Text(revision.to_string()),
            SqlVal::Text(classification.to_string()),
            SqlVal::Text(snapshot.dumps_default(true)),
            SqlVal::Text(now_iso()),
        ],
    )
}

pub fn history_list(db: &Db, requirement_id: &str) -> Result<Vec<Row>, String> {
    let rows = db.query(
        "SELECT * FROM history WHERE requirement_id = ? ORDER BY seq",
        &[SqlVal::Text(requirement_id.to_string())],
    )?;
    Ok(rows
        .into_iter()
        .map(|mut row| {
            if let Some(J::Str(text)) = row.get("snapshot") {
                if let Ok(parsed) = py_json::parse(text, ParseOptions::relaxed()) {
                    row.insert("snapshot".into(), parsed);
                }
            }
            row
        })
        .collect())
}

pub struct AttemptInput<'a> {
    pub start_revision: &'a str,
    pub end_revision: &'a str,
    pub action: &'a str,
    pub result: &'a str,
    pub tests: &'a str,
    pub evidence: &'a [String],
    pub remaining: &'a str,
    pub blocker: &'a str,
    pub next_action: &'a str,
    pub closed: bool,
}

pub fn attempt_add(db: &Db, requirement_id: &str, input: &AttemptInput<'_>) -> Result<i64, String> {
    let rows = db.query(
        "SELECT COALESCE(MAX(attempt_no), 0) AS n FROM attempts WHERE requirement_id = ?",
        &[SqlVal::Text(requirement_id.to_string())],
    )?;
    let max_no = rows
        .first()
        .and_then(|row| row.get("n"))
        .and_then(J::as_i64)
        .unwrap_or(0);
    let evidence_json =
        J::arr(input.evidence.iter().map(|s| J::str(s.clone())).collect()).dumps_default(true);
    let now = now_iso();
    let closed_at = if input.closed {
        now.clone()
    } else {
        String::new()
    };
    db.run(
        "INSERT INTO attempts(requirement_id, attempt_no, start_revision, end_revision, action, result, tests, evidence, remaining, blocker, next_action, opened_at, closed_at) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            SqlVal::Text(requirement_id.to_string()),
            SqlVal::Int(max_no + 1),
            SqlVal::Text(input.start_revision.to_string()),
            SqlVal::Text(input.end_revision.to_string()),
            SqlVal::Text(input.action.to_string()),
            SqlVal::Text(input.result.to_string()),
            SqlVal::Text(input.tests.to_string()),
            SqlVal::Text(evidence_json),
            SqlVal::Text(input.remaining.to_string()),
            SqlVal::Text(input.blocker.to_string()),
            SqlVal::Text(input.next_action.to_string()),
            SqlVal::Text(now),
            SqlVal::Text(closed_at),
        ],
    )?;
    Ok(db.last_insert_rowid())
}

pub fn attempt_list(db: &Db, requirement_id: Option<&str>) -> Result<Vec<Row>, String> {
    let rows = match requirement_id {
        Some(id) if !id.is_empty() => db.query(
            "SELECT * FROM attempts WHERE requirement_id = ? ORDER BY attempt_no",
            &[SqlVal::Text(id.to_string())],
        )?,
        _ => db.query("SELECT * FROM attempts ORDER BY seq", &[])?,
    };
    Ok(rows
        .into_iter()
        .map(|mut row| {
            let parsed = parse_json_array(row.get("evidence").unwrap_or(&J::Null));
            row.insert("evidence".into(), parsed);
            row
        })
        .collect())
}

pub fn defer_add(
    db: &Db,
    requirement_id: &str,
    reason: &str,
    revision: &str,
) -> Result<(), String> {
    db.run(
        "INSERT INTO deferrals(requirement_id, reason, revision, resolved, at) VALUES(?, ?, ?, 0, ?)",
        &[
            SqlVal::Text(requirement_id.to_string()),
            SqlVal::Text(reason.to_string()),
            SqlVal::Text(revision.to_string()),
            SqlVal::Text(now_iso()),
        ],
    )
}

pub fn defer_list(db: &Db, include_resolved: bool) -> Result<Vec<Row>, String> {
    let mut sql = "SELECT * FROM deferrals".to_string();
    if !include_resolved {
        sql.push_str(" WHERE resolved = 0");
    }
    sql.push_str(" ORDER BY seq");
    db.query(&sql, &[])
}

pub fn audit_add(
    db: &Db,
    requirement_id: &str,
    before: &str,
    after: &str,
    note: &str,
    revision: &str,
) -> Result<(), String> {
    db.run(
        "INSERT INTO audit_log(requirement_id, status_before, status_after, note, revision, at) VALUES(?, ?, ?, ?, ?, ?)",
        &[
            SqlVal::Text(requirement_id.to_string()),
            SqlVal::Text(before.to_string()),
            SqlVal::Text(after.to_string()),
            SqlVal::Text(note.to_string()),
            SqlVal::Text(revision.to_string()),
            SqlVal::Text(now_iso()),
        ],
    )
}

fn row_str_or(row: &Row, key: &str, default: &str) -> String {
    row.get(key)
        .and_then(J::as_str)
        .unwrap_or(default)
        .to_string()
}

pub fn prose_review_upsert(db: &Db, review: &Row) -> Result<(), String> {
    let line_start = review.get("line_start").and_then(J::as_i64).unwrap_or(0);
    let line_end = review.get("line_end").and_then(J::as_i64).unwrap_or(0);
    let cue = if j_truthy(review.get("cue")) { 1 } else { 0 };
    let reviewed = if review
        .get("reviewed")
        .map(|value| j_truthy(Some(value)))
        .unwrap_or(true)
    {
        1
    } else {
        0
    };
    let captured = match review.get("captured_item_id") {
        Some(J::Str(text)) => SqlVal::Text(text.clone()),
        _ => SqlVal::Null,
    };
    db.run(
        "INSERT INTO prose_review(id, section_slug, section_path, line_start, line_end, digest, classification, rationale, cue, captured_item_id, reviewed, text_excerpt) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT(id) DO UPDATE SET section_slug=excluded.section_slug, section_path=excluded.section_path, line_start=excluded.line_start, line_end=excluded.line_end, digest=excluded.digest, classification=excluded.classification, rationale=excluded.rationale, cue=excluded.cue, captured_item_id=excluded.captured_item_id, reviewed=excluded.reviewed, text_excerpt=excluded.text_excerpt",
        &[
            SqlVal::Text(row_str_or(review, "id", "")),
            SqlVal::Text(row_str_or(review, "section_slug", "")),
            SqlVal::Text(row_str_or(review, "section_path", "")),
            SqlVal::Int(line_start),
            SqlVal::Int(line_end),
            SqlVal::Text(row_str_or(review, "digest", "")),
            SqlVal::Text(row_str_or(review, "classification", "")),
            SqlVal::Text(row_str_or(review, "rationale", "")),
            SqlVal::Int(cue),
            captured,
            SqlVal::Int(reviewed),
            SqlVal::Text(row_str_or(review, "text_excerpt", "")),
        ],
    )
}

pub fn prose_review_list(db: &Db) -> Result<Vec<Row>, String> {
    db.query("SELECT * FROM prose_review ORDER BY line_start, id", &[])
}

pub fn prose_review_counts(db: &Db) -> Result<J, String> {
    let rows = prose_review_list(db)?;
    let mut counts: BTreeMap<String, i64> = BTreeMap::new();
    for name in PROSE_CLASSES {
        counts.insert((*name).to_string(), 0);
    }
    let mut classified = 0i64;
    let mut unaccounted = 0i64;
    for row in &rows {
        let classification = row.get("classification").and_then(J::as_str).unwrap_or("");
        *counts.entry(classification.to_string()).or_insert(0) += 1;
        let reviewed = j_truthy(row.get("reviewed"));
        if reviewed {
            classified += 1;
        }
        if !reviewed || !PROSE_CLASSES.contains(&classification) {
            unaccounted += 1;
        }
    }
    Ok(J::obj(vec![
        ("total", J::int(rows.len() as i64)),
        ("classified", J::int(classified)),
        ("unaccounted", J::int(unaccounted)),
        (
            "by_classification",
            J::Obj(counts.into_iter().map(|(k, v)| (k, J::int(v))).collect()),
        ),
    ]))
}

pub fn duplicate_review_upsert(db: &Db, review: &Row) -> Result<(), String> {
    let reviewed = if review
        .get("reviewed")
        .map(|value| j_truthy(Some(value)))
        .unwrap_or(true)
    {
        1
    } else {
        0
    };
    db.run(
        "INSERT INTO duplicate_review(requirement_id, base_id, verdict, rationale, final_id, reviewed) VALUES(?, ?, ?, ?, ?, ?) ON CONFLICT(requirement_id) DO UPDATE SET base_id=excluded.base_id, verdict=excluded.verdict, rationale=excluded.rationale, final_id=excluded.final_id, reviewed=excluded.reviewed",
        &[
            SqlVal::Text(row_str_or(review, "requirement_id", "")),
            SqlVal::Text(row_str_or(review, "base_id", "")),
            SqlVal::Text(row_str_or(review, "verdict", "")),
            SqlVal::Text(row_str_or(review, "rationale", "")),
            SqlVal::Text(row_str_or(review, "final_id", "")),
            SqlVal::Int(reviewed),
        ],
    )
}

pub fn duplicate_review_list(db: &Db) -> Result<Vec<Row>, String> {
    db.query(
        "SELECT * FROM duplicate_review ORDER BY requirement_id",
        &[],
    )
}

pub fn duplicate_review_counts(db: &Db) -> Result<J, String> {
    let rows = duplicate_review_list(db)?;
    let mut verdicts: BTreeMap<String, i64> = BTreeMap::new();
    let mut reviewed = 0i64;
    for row in &rows {
        let verdict = row.get("verdict").and_then(J::as_str).unwrap_or("");
        *verdicts.entry(verdict.to_string()).or_insert(0) += 1;
        if j_truthy(row.get("reviewed")) {
            reviewed += 1;
        }
    }
    Ok(J::obj(vec![
        ("total", J::int(rows.len() as i64)),
        ("reviewed", J::int(reviewed)),
        (
            "verdicts",
            J::Obj(verdicts.into_iter().map(|(k, v)| (k, J::int(v))).collect()),
        ),
    ]))
}

pub fn attempt_restore(db: &Db, attempt: &Row) -> Result<(), String> {
    let closed = j_truthy(attempt.get("closed"));
    let stamp = "restored";
    let evidence = match attempt.get("evidence") {
        Some(J::Arr(_)) => attempt
            .get("evidence")
            .map(|v| v.dumps_default(true))
            .unwrap_or_else(|| "[]".into()),
        _ => "[]".into(),
    };
    db.run(
        "INSERT INTO attempts(requirement_id, attempt_no, start_revision, end_revision, action, result, tests, evidence, remaining, blocker, next_action, opened_at, closed_at) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        &[
            SqlVal::Text(row_str_or(attempt, "requirement_id", "")),
            SqlVal::Int(attempt.get("attempt_no").and_then(J::as_i64).unwrap_or(0)),
            SqlVal::Text(row_str_or(attempt, "start_revision", "")),
            SqlVal::Text(row_str_or(attempt, "end_revision", "")),
            SqlVal::Text(row_str_or(attempt, "action", "")),
            SqlVal::Text(row_str_or(attempt, "result", "")),
            SqlVal::Text(row_str_or(attempt, "tests", "")),
            SqlVal::Text(evidence),
            SqlVal::Text(row_str_or(attempt, "remaining", "")),
            SqlVal::Text(row_str_or(attempt, "blocker", "")),
            SqlVal::Text(row_str_or(attempt, "next_action", "")),
            SqlVal::Text(stamp.to_string()),
            SqlVal::Text(if closed { stamp.to_string() } else { String::new() }),
        ],
    )
}

fn row_str<'a>(row: &'a Row, key: &str) -> &'a str {
    row.get(key).and_then(J::as_str).unwrap_or("")
}

fn row_bool(row: &Row, key: &str) -> bool {
    row.get(key).and_then(J::as_bool).unwrap_or(false)
}

pub fn summary_counts(db: &Db, include_removed: bool) -> Result<J, String> {
    let items = list_requirements(db, include_removed)?;
    let mut statuses: BTreeMap<String, i64> = BTreeMap::new();
    for status in STATUSES {
        statuses.insert((*status).to_string(), 0);
    }
    let mut by_kind: BTreeMap<String, i64> = BTreeMap::new();
    let mut by_checkbox: BTreeMap<String, i64> = BTreeMap::new();
    let mut audited = 0i64;
    for item in &items {
        let status = row_str(item, "status");
        *statuses.entry(status.to_string()).or_insert(0) += 1;
        let kind = row_str(item, "kind");
        *by_kind.entry(kind.to_string()).or_insert(0) += 1;
        if kind == "checkbox" {
            let key = match item.get("checkbox") {
                Some(J::Str(text)) if !text.is_empty() => text.clone(),
                _ => "?".to_string(),
            };
            *by_checkbox.entry(key).or_insert(0) += 1;
        }
        if row_bool(item, "audited") {
            audited += 1;
        }
    }
    let total = items.len() as i64;
    Ok(J::obj(vec![
        ("total", J::int(total)),
        ("audited", J::int(audited)),
        ("unaudited", J::int(total - audited)),
        (
            "by_kind",
            J::Obj(by_kind.into_iter().map(|(k, v)| (k, J::int(v))).collect()),
        ),
        (
            "by_checkbox",
            J::Obj(
                by_checkbox
                    .into_iter()
                    .map(|(k, v)| (k, J::int(v)))
                    .collect(),
            ),
        ),
        (
            "statuses",
            J::Obj(statuses.into_iter().map(|(k, v)| (k, J::int(v))).collect()),
        ),
    ]))
}

pub fn historical_counts(db: &Db) -> Result<J, String> {
    let rows = list_requirements(db, true)?;
    let x_items: Vec<&Row> = rows
        .iter()
        .filter(|item| row_str(item, "kind") == "checkbox" && row_str(item, "checkbox") == "x")
        .collect();
    let current: Vec<&&Row> = x_items
        .iter()
        .filter(|item| !row_bool(item, "removed"))
        .collect();
    let mut dispositions: BTreeMap<String, i64> = BTreeMap::new();
    for item in &x_items {
        let disposition = row_str(item, "disposition");
        let key = if disposition.is_empty() {
            row_str(item, "status").to_string()
        } else {
            disposition.to_string()
        };
        *dispositions.entry(key).or_insert(0) += 1;
    }
    let verified = current
        .iter()
        .filter(|item| row_bool(item, "acceptance_verified"))
        .count() as i64;
    let located = current
        .iter()
        .filter(|item| row_bool(item, "evidence_located"))
        .count() as i64;
    let removed_x = x_items
        .iter()
        .filter(|item| row_bool(item, "removed"))
        .count() as i64;
    Ok(J::obj(vec![
        ("total_x", J::int(x_items.len() as i64)),
        ("current_x", J::int(current.len() as i64)),
        ("HISTORICALLY_MARKED_COMPLETE", J::int(current.len() as i64)),
        ("SUPPORTING_EVIDENCE_LOCATED", J::int(located)),
        ("ACCEPTANCE_CRITERIA_VERIFIED", J::int(verified)),
        ("unverified", J::int(current.len() as i64 - verified)),
        (
            "dispositions",
            J::Obj(
                dispositions
                    .into_iter()
                    .map(|(k, v)| (k, J::int(v)))
                    .collect(),
            ),
        ),
        ("removed_x", J::int(removed_x)),
    ]))
}

pub fn consistency_check(db: &Db) -> Result<Vec<J>, String> {
    let items = list_requirements(db, true)?;
    let mut by_id: BTreeMap<String, &Row> = BTreeMap::new();
    for item in &items {
        by_id.insert(row_str(item, "id").to_string(), item);
    }
    let reviewed_rows = db.query(
        "SELECT requirement_id FROM duplicate_review WHERE reviewed = 1",
        &[],
    )?;
    let reviewed_duplicates: std::collections::BTreeSet<String> = reviewed_rows
        .iter()
        .filter_map(|row| {
            row.get("requirement_id")
                .and_then(J::as_str)
                .map(str::to_string)
        })
        .collect();
    let mut orders: BTreeMap<i64, String> = BTreeMap::new();
    let mut issues: Vec<J> = Vec::new();
    let issue = |code: &str, id: &str, detail: String| {
        J::obj(vec![
            ("code", J::str(code)),
            ("id", J::str(id)),
            ("detail", J::str(detail)),
        ])
    };
    for item in &items {
        let iid = row_str(item, "id");
        let status = row_str(item, "status");
        let kind = row_str(item, "kind");
        if !STATUSES.contains(&status) {
            issues.push(issue("unknown_status", iid, status.to_string()));
        }
        if status == "completed_with_evidence" && !row_bool(item, "acceptance_verified") {
            issues.push(issue(
                "completed_without_acceptance_verification",
                iid,
                "status is completed but acceptance was not verified".into(),
            ));
        }
        let duplicate_of = row_str(item, "duplicate_of");
        if status == "duplicate" && duplicate_of.is_empty() {
            issues.push(issue(
                "duplicate_without_target",
                iid,
                "duplicate_of is empty".into(),
            ));
        }
        if status == "duplicate" && !duplicate_of.is_empty() && !by_id.contains_key(duplicate_of) {
            issues.push(issue(
                "duplicate_target_missing",
                iid,
                duplicate_of.to_string(),
            ));
        }
        if status == "duplicate" && !reviewed_duplicates.contains(iid) {
            issues.push(issue(
                "duplicate_without_review",
                iid,
                "no recorded duplicate decision".into(),
            ));
        }
        if status == "blocked" && row_str(item, "blocker").is_empty() {
            issues.push(issue(
                "blocked_without_blocker",
                iid,
                "blocker is empty".into(),
            ));
        }
        if row_bool(item, "audited")
            && (row_str(item, "audit_note").is_empty()
                || row_str(item, "disposition") == "unaudited")
        {
            issues.push(issue(
                "audited_without_disposition",
                iid,
                "audited item lacks a note or disposition".into(),
            ));
        }
        if kind == "checkbox"
            && row_str(item, "checkbox") == "x"
            && !matches!(
                row_str(item, "disposition"),
                "completed_with_evidence" | "historically_complete_unverified" | "duplicate"
            )
        {
            issues.push(issue(
                "historical_without_disposition",
                iid,
                row_str(item, "disposition").to_string(),
            ));
        }
        if row_bool(item, "acceptance_verified") && !row_bool(item, "audited") {
            issues.push(issue(
                "verification_without_audit",
                iid,
                "acceptance_verified without an audit record".into(),
            ));
        }
        let parent_id = row_str(item, "parent_id");
        if !parent_id.is_empty() && !by_id.contains_key(parent_id) {
            issues.push(issue("parent_missing", iid, parent_id.to_string()));
        }
        if !row_bool(item, "removed") {
            let order = item.get("document_order").and_then(J::as_i64).unwrap_or(0);
            if orders.contains_key(&order) {
                issues.push(issue("duplicate_order", iid, order.to_string()));
            }
            orders.insert(order, iid.to_string());
        }
    }
    if !orders.is_empty() {
        let keys: Vec<i64> = orders.keys().copied().collect();
        let contiguous = keys
            .iter()
            .enumerate()
            .all(|(index, value)| *value == index as i64);
        if !contiguous {
            issues.push(issue(
                "order_gaps",
                "-",
                "document_order not contiguous".into(),
            ));
        }
    }
    Ok(issues)
}
