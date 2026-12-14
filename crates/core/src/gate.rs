//! The gate for AI assistants (P13-T06, ADR 0019): `steward mcp` speaks the
//! Model Context Protocol over stdin and stdout, so an assistant (Claude and
//! others) reaches files through Steward instead of the raw disk.
//!
//! What the gate allows:
//! - It sees only the folders the user listed in Preferences › Optional
//!   Features, each read-only unless marked "may change".
//! - A path is checked twice: as written (no `..` out of a folder) and
//!   after links are followed (no link out of a folder).
//! - Secret files are never shown or read: SSH and GPG keys, keyrings,
//!   `.env` files, cloud credentials, password stores, private keys.
//! - Every request is written to the activity log, allowed or refused.
//!
//! This module only reads. Changes are proposed as plans that the window
//! shows; nothing moves until the user approves (P13-T07).

use std::io::{self, BufRead, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};

use serde_json::{Value, json};

use crate::Kind;
use crate::index::Index;

/// The protocol version this server speaks when the client asks for one it
/// does not know.
pub const PROTOCOL: &str = "2025-06-18";
const KNOWN_PROTOCOLS: &[&str] = &["2024-11-05", "2025-03-26", "2025-06-18"];

/// The most bytes `read_text` returns.
const READ_LIMIT: u64 = 256 * 1024;
/// The most entries `list` returns.
const LIST_LIMIT: usize = 1000;

/// One folder the user gave the gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder {
    pub path: PathBuf,
    pub may_change: bool,
}

/// Reads the `agent-folders` setting: "ro:/path" or "rw:/path".
pub fn parse_folders(entries: &[String]) -> Vec<Folder> {
    entries
        .iter()
        .filter_map(|e| {
            let (access, path) = e.split_once(':')?;
            let path = PathBuf::from(path);
            path.is_absolute().then_some(Folder {
                path,
                may_change: access == "rw",
            })
        })
        .collect()
}

/// Writes one folder back into the setting's form.
pub fn folder_entry(path: &Path, may_change: bool) -> String {
    format!(
        "{}:{}",
        if may_change { "rw" } else { "ro" },
        path.display()
    )
}

/// Why a request was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Not inside any listed folder (or a link leads out of one).
    Outside,
    /// A secret file or folder.
    Secret,
    /// A relative path: the gate wants full paths.
    Relative,
    NotFound,
    /// Not text (read_text).
    NotText,
    /// A change in a read-only folder.
    ReadOnly,
    /// Unknown tool or bad arguments.
    Invalid,
}

impl Refusal {
    pub fn id(self) -> &'static str {
        match self {
            Refusal::Outside => "outside",
            Refusal::Secret => "secret",
            Refusal::Relative => "relative",
            Refusal::NotFound => "not-found",
            Refusal::NotText => "not-text",
            Refusal::ReadOnly => "read-only",
            Refusal::Invalid => "invalid",
        }
    }

    /// What the assistant is told.
    pub fn message(self) -> &'static str {
        match self {
            Refusal::Outside => {
                "Refused: that path is outside the folders the user shared with assistants."
            }
            Refusal::Secret => {
                "Refused: secret files (keys, keyrings, .env, credentials) are never shared."
            }
            Refusal::Relative => "Refused: give a full path inside one of the shared folders.",
            Refusal::NotFound => "Not found.",
            Refusal::NotText => "Refused: that file is not text.",
            Refusal::ReadOnly => "Refused: the user shared that folder read-only.",
            Refusal::Invalid => "Invalid request.",
        }
    }
}

/// Folders that hold secrets, wherever they are.
const SECRET_DIRS: &[&str] = &[
    ".ssh",
    ".gnupg",
    ".password-store",
    ".aws",
    ".azure",
    ".kube",
    ".docker",
    ".pki",
    "keyrings",
];

/// Steward's own data (tokens, the activity log) is never shared either.
const SECRET_TAILS: &[&str] = &[".local/share/steward", ".config/steward"];

/// True for a path that holds or is a secret.
pub fn is_secret(path: &Path) -> bool {
    let text = path.to_string_lossy();
    if SECRET_TAILS
        .iter()
        .any(|t| text.contains(&format!("/{t}/")) || text.ends_with(&format!("/{t}")))
    {
        return true;
    }
    path.components().any(|c| match c {
        Component::Normal(name) => {
            let name = name.to_string_lossy().to_lowercase();
            SECRET_DIRS.contains(&name.as_str()) || secret_name(&name)
        }
        _ => false,
    })
}

fn secret_name(name: &str) -> bool {
    const NAMES: &[&str] = &[
        ".env",
        ".netrc",
        ".pgpass",
        ".git-credentials",
        ".npmrc",
        ".pypirc",
        "credentials",
        "credentials.json",
        "credentials.toml",
    ];
    const ENDINGS: &[&str] = &[".pem", ".key", ".p12", ".pfx", ".kdbx", ".keystore", ".jks"];
    NAMES.contains(&name)
        || name.starts_with(".env.")
        || name.starts_with("secrets.")
        || (name.starts_with("id_") && !name.ends_with(".pub"))
        || ENDINGS.iter().any(|e| name.ends_with(e))
}

/// Removes `.` and `..` without touching the disk.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// One line of the activity log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    pub time: i64,
    pub session: String,
    pub tool: String,
    pub path: String,
    /// "allowed", "refused", or for plans "proposed", "approved", "declined".
    pub outcome: String,
    pub reason: String,
}

impl Activity {
    fn json(&self) -> Value {
        json!({
            "time": self.time, "session": self.session, "tool": self.tool,
            "path": self.path, "outcome": self.outcome, "reason": self.reason,
        })
    }

    fn from_json(v: &Value) -> Option<Self> {
        let s = |k: &str| {
            v.get(k)
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string()
        };
        Some(Self {
            time: v.get("time")?.as_i64()?,
            session: s("session"),
            tool: s("tool"),
            path: s("path"),
            outcome: s("outcome"),
            reason: s("reason"),
        })
    }
}

/// `$XDG_DATA_HOME/steward/assistant-activity.jsonl`.
pub fn default_log() -> PathBuf {
    glib::user_data_dir()
        .join("steward")
        .join("assistant-activity.jsonl")
}

/// The newest `limit` lines of the activity log, newest first.
pub fn read_log(path: &Path, limit: usize) -> Vec<Activity> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut all: Vec<Activity> = text
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter_map(|v| Activity::from_json(&v))
        .collect();
    all.reverse();
    all.truncate(limit);
    all
}

/// Appends one line to the activity log.
pub fn append_log(path: &Path, activity: &Activity) {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir); // E2-13 allow: Steward's own data folder
    }
    let line = format!("{}\n", activity.json());
    let file = std::fs::OpenOptions::new() // E2-13 allow: Steward's own activity log
        .create(true)
        .append(true)
        .open(path);
    if let Ok(mut file) = file {
        let _ = file.write_all(line.as_bytes());
    }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// The server's state for one assistant session.
pub struct Gate {
    /// Each folder with its path after links are followed.
    folders: Vec<(Folder, PathBuf)>,
    index: Option<PathBuf>,
    log: Option<PathBuf>,
    session: String,
}

impl Gate {
    pub fn new(folders: Vec<Folder>, index: Option<PathBuf>, log: Option<PathBuf>) -> Self {
        let folders = folders
            .into_iter()
            .filter_map(|f| {
                let real = f.path.canonicalize().ok()?;
                (!is_secret(&real)).then_some((f, real))
            })
            .collect();
        Self {
            folders,
            index,
            log,
            session: format!("{}-{}", now(), std::process::id()),
        }
    }

    pub fn session(&self) -> &str {
        &self.session
    }

    fn record(&self, tool: &str, path: &str, result: &Result<(), Refusal>) {
        let Some(log) = &self.log else { return };
        let (outcome, reason) = match result {
            Ok(()) => ("allowed", String::new()),
            Err(r) => ("refused", r.id().to_string()),
        };
        append_log(
            log,
            &Activity {
                time: now(),
                session: self.session.clone(),
                tool: tool.to_string(),
                path: path.to_string(),
                outcome: outcome.to_string(),
                reason,
            },
        );
    }

    /// Checks a path the assistant gave: inside a listed folder, written
    /// and resolved, and not a secret. Returns the resolved path and
    /// whether its folder may change.
    pub fn check(&self, path: &str) -> Result<(PathBuf, bool), Refusal> {
        let given = Path::new(path);
        if !given.is_absolute() {
            return Err(Refusal::Relative);
        }
        let written = lexical(given);
        // Inside a folder as written: either the folder as the user gave it
        // or its resolved form.
        if !self
            .folders
            .iter()
            .any(|(f, real)| written.starts_with(&f.path) || written.starts_with(real))
        {
            return Err(Refusal::Outside);
        }
        if is_secret(&written) {
            return Err(Refusal::Secret);
        }
        let real = written.canonicalize().map_err(|_| Refusal::NotFound)?;
        let Some((folder, _)) = self.folders.iter().find(|(_, r)| real.starts_with(r)) else {
            return Err(Refusal::Outside); // a link out of the folder
        };
        if is_secret(&real) {
            return Err(Refusal::Secret);
        }
        Ok((real, folder.may_change))
    }

    /// Handles one JSON-RPC message; returns the reply, if one is due.
    pub fn handle(&mut self, line: &str) -> Option<String> {
        let message: Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => return Some(error(Value::Null, -32700, "Parse error").to_string()),
        };
        let id = message.get("id").cloned();
        let method = message.get("method").and_then(Value::as_str).unwrap_or("");
        let params = message.get("params").cloned().unwrap_or(Value::Null);
        // Notifications (no id) get no reply.
        let id = id?;
        let reply = match method {
            "initialize" => {
                let asked = params
                    .get("protocolVersion")
                    .and_then(Value::as_str)
                    .unwrap_or(PROTOCOL);
                let version = if KNOWN_PROTOCOLS.contains(&asked) {
                    asked
                } else {
                    PROTOCOL
                };
                result(
                    id,
                    json!({
                        "protocolVersion": version,
                        "capabilities": { "tools": {} },
                        "serverInfo": { "name": "steward", "version": env!("CARGO_PKG_VERSION") },
                        "instructions": "Steward shares only the folders its user chose. Use full paths. \
                            Changes are proposed as plans the user approves in Steward's window.",
                    }),
                )
            }
            "ping" => result(id, json!({})),
            "tools/list" => result(id, json!({ "tools": tools() })),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                let (text, failed) = match self.call(name, &args) {
                    Ok(value) => (value.to_string(), false),
                    Err(refusal) => (refusal.message().to_string(), true),
                };
                result(
                    id,
                    json!({ "content": [{ "type": "text", "text": text }], "isError": failed }),
                )
            }
            _ => error(id, -32601, "Method not found"),
        };
        Some(reply.to_string())
    }

    /// Runs one tool and logs it.
    pub fn call(&mut self, name: &str, args: &Value) -> Result<Value, Refusal> {
        let path = args.get("path").and_then(Value::as_str).unwrap_or("");
        let shown = if path.is_empty() {
            args.get("query")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string()
        } else {
            path.to_string()
        };
        let outcome = match name {
            "list_folders" => Ok(self.list_folders()),
            "list" => self.list(path),
            "info" => self.check(path).and_then(|(p, rw)| info(&p, rw)),
            "read_text" => self.read_text(path),
            "search" => self.search(args),
            _ => Err(Refusal::Invalid),
        };
        self.record(name, &shown, &outcome.as_ref().map(|_| ()).map_err(|r| *r));
        outcome
    }

    fn list_folders(&self) -> Value {
        json!(
            self.folders
                .iter()
                .map(|(f, _)| json!({ "path": f.path.display().to_string(), "may_change": f.may_change }))
                .collect::<Vec<_>>()
        )
    }

    fn list(&self, path: &str) -> Result<Value, Refusal> {
        let (dir, may_change) = self.check(path)?;
        let entries = std::fs::read_dir(&dir).map_err(|_| Refusal::NotFound)?;
        let mut items = Vec::new();
        let mut withheld = 0;
        for entry in entries.flatten() {
            let p = entry.path();
            if is_secret(&p) {
                withheld += 1;
                continue;
            }
            if items.len() < LIST_LIMIT
                && let Ok(v) = info(&p, may_change)
            {
                items.push(v);
            }
        }
        items.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        Ok(json!({ "path": dir.display().to_string(), "items": items, "withheld": withheld }))
    }

    fn read_text(&self, path: &str) -> Result<Value, Refusal> {
        let (file, _) = self.check(path)?;
        let mut f = std::fs::File::open(&file).map_err(|_| Refusal::NotFound)?;
        let size = f.metadata().map(|m| m.len()).unwrap_or(0);
        let mut bytes = Vec::new();
        f.by_ref()
            .take(READ_LIMIT)
            .read_to_end(&mut bytes)
            .map_err(|_| Refusal::NotFound)?;
        if bytes.iter().take(8192).any(|b| *b == 0) {
            return Err(Refusal::NotText);
        }
        let text = String::from_utf8_lossy(&bytes);
        Ok(json!({
            "path": file.display().to_string(),
            "text": text,
            "truncated": size > READ_LIMIT,
            "size": size,
        }))
    }

    fn search(&self, args: &Value) -> Result<Value, Refusal> {
        let query = args
            .get("query")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim();
        if query.is_empty() {
            return Err(Refusal::Invalid);
        }
        let limit = args
            .get("limit")
            .and_then(Value::as_u64)
            .unwrap_or(50)
            .clamp(1, 200) as usize;
        let index = self
            .index
            .as_deref()
            .and_then(|p| Index::open_read_only(p).ok());
        let Some(index) = index else {
            return Ok(json!({ "results": [], "note": "Steward's index is not built yet." }));
        };
        let now = glib::DateTime::now_local().map_err(|_| Refusal::Invalid)?;
        let mut plain = crate::plain::read(query, &now);
        if !plain.filters() {
            plain.words = query.to_string();
        }
        let hits = if plain.filters() {
            index.search_plain(&plain, 2000)
        } else {
            index.search(&plain.words, 2000)
        };
        let results: Vec<Value> = hits
            .iter()
            .filter(|h| h.path.to_str().is_some_and(|p| self.check(p).is_ok()))
            .take(limit)
            .map(|h| {
                json!({
                    "path": h.path.display().to_string(), "name": h.name, "is_dir": h.is_dir,
                    "kind": h.kind, "size": h.size, "modified": h.mtime,
                })
            })
            .collect();
        Ok(json!({ "results": results }))
    }

    /// Serves until the input ends.
    pub fn serve(&mut self, input: impl BufRead, mut output: impl Write) -> io::Result<()> {
        for line in input.lines() {
            let line = line?;
            if line.trim().is_empty() {
                continue;
            }
            if let Some(reply) = self.handle(&line) {
                output.write_all(reply.as_bytes())?;
                output.write_all(b"\n")?;
                output.flush()?;
            }
        }
        Ok(())
    }
}

fn info(path: &Path, may_change: bool) -> Result<Value, Refusal> {
    let meta = path.symlink_metadata().map_err(|_| Refusal::NotFound)?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let kind = if meta.is_dir() {
        Kind::Folder.id()
    } else if meta.file_type().is_symlink() {
        "link"
    } else {
        let (content_type, _) = gio::content_type_guess(Some(name.as_str()), None);
        Kind::from_content_type(&content_type).id()
    };
    Ok(json!({
        "name": name,
        "path": path.display().to_string(),
        "is_dir": meta.is_dir(),
        "kind": kind,
        "size": if meta.is_dir() { 0 } else { meta.len() },
        "modified": meta.mtime(),
        "may_change": may_change,
    }))
}

fn result(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn path_schema(what: &str) -> Value {
    json!({
        "type": "object",
        "properties": { "path": { "type": "string", "description": what } },
        "required": ["path"],
    })
}

/// The tools the gate offers.
fn tools() -> Value {
    json!([
        {
            "name": "list_folders",
            "description": "The folders the user shared with assistants, and whether each may change.",
            "inputSchema": { "type": "object", "properties": {} },
        },
        {
            "name": "list",
            "description": "The items in a shared folder: name, kind, size, modified time.",
            "inputSchema": path_schema("Full path of a folder inside a shared folder"),
        },
        {
            "name": "info",
            "description": "Facts about one file or folder inside a shared folder.",
            "inputSchema": path_schema("Full path inside a shared folder"),
        },
        {
            "name": "read_text",
            "description": "The text of a file inside a shared folder (up to 256 KB).",
            "inputSchema": path_schema("Full path of a text file inside a shared folder"),
        },
        {
            "name": "search",
            "description": "Finds files by name in the shared folders. Understands plain phrases such as \
                \"pdf from last week bigger than 1 MB\".",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 200 },
                },
                "required": ["query"],
            },
        },
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("steward-gate-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    fn gate(root: &Path) -> Gate {
        fs::create_dir_all(root.join("shared/sub")).unwrap();
        fs::create_dir_all(root.join("private")).unwrap();
        fs::write(root.join("shared/notes.txt"), "hello").unwrap();
        fs::write(root.join("shared/.env"), "TOKEN=x").unwrap();
        fs::create_dir_all(root.join("shared/.ssh")).unwrap();
        fs::write(root.join("shared/.ssh/id_ed25519"), "key").unwrap();
        fs::write(root.join("private/diary.txt"), "secret").unwrap();
        std::os::unix::fs::symlink(root.join("private"), root.join("shared/way-out")).unwrap();
        Gate::new(
            vec![Folder {
                path: root.join("shared"),
                may_change: false,
            }],
            None,
            Some(root.join("log.jsonl")),
        )
    }

    #[test]
    fn folders_round_trip() {
        let f = parse_folders(&["rw:/a/b".into(), "ro:/c".into(), "rw:relative".into()]);
        assert_eq!(f.len(), 2);
        assert!(f[0].may_change && !f[1].may_change);
        assert_eq!(folder_entry(&f[0].path, true), "rw:/a/b");
    }

    #[test]
    fn only_the_shared_folder_and_no_secrets() {
        let root = temp_dir("check");
        let g = gate(&root);
        let p = |rel: &str| root.join(rel).display().to_string();
        assert!(g.check(&p("shared/notes.txt")).is_ok());
        assert_eq!(g.check(&p("private/diary.txt")), Err(Refusal::Outside));
        assert_eq!(
            g.check(&p("shared/../private/diary.txt")),
            Err(Refusal::Outside)
        );
        assert_eq!(
            g.check(&p("shared/way-out/diary.txt")),
            Err(Refusal::Outside),
            "a link out of the folder"
        );
        assert_eq!(g.check(&p("shared/.env")), Err(Refusal::Secret));
        assert_eq!(g.check(&p("shared/.ssh/id_ed25519")), Err(Refusal::Secret));
        assert_eq!(g.check("shared/notes.txt"), Err(Refusal::Relative));
    }

    #[test]
    fn secret_names() {
        for s in [
            "/h/.ssh",
            "/h/a/.env.local",
            "/h/.local/share/keyrings/login.keyring",
            "/h/x/server.pem",
            "/h/.aws/config",
            "/h/.local/share/steward/assistant-activity.jsonl",
        ] {
            assert!(is_secret(Path::new(s)), "{s}");
        }
        for s in [
            "/h/notes.txt",
            "/h/.ssh-tips.md",
            "/h/id_card.pub",
            "/h/environment.md",
        ] {
            assert!(!is_secret(Path::new(s)), "{s}");
        }
    }

    #[test]
    fn the_protocol_and_the_log() {
        let root = temp_dir("rpc");
        let mut g = gate(&root);
        let reply = |g: &mut Gate, msg: Value| -> Value {
            serde_json::from_str(&g.handle(&msg.to_string()).unwrap()).unwrap()
        };
        let init = reply(
            &mut g,
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}),
        );
        assert_eq!(init["result"]["protocolVersion"], "2025-06-18");
        assert!(
            g.handle(&json!({"jsonrpc":"2.0","method":"notifications/initialized"}).to_string())
                .is_none()
        );
        let listed = reply(
            &mut g,
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        );
        assert!(listed["result"]["tools"].as_array().unwrap().len() >= 5);

        let call = |g: &mut Gate, name: &str, path: &Path| {
            reply(
                g,
                json!({"jsonrpc":"2.0","id":3,"method":"tools/call",
                       "params":{"name":name,"arguments":{"path":path.display().to_string()}}}),
            )["result"]
                .clone()
        };
        let list = call(&mut g, "list", &root.join("shared"));
        assert_eq!(list["isError"], false);
        let body: Value =
            serde_json::from_str(list["content"][0]["text"].as_str().unwrap()).unwrap();
        let names: Vec<&str> = body["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["name"].as_str().unwrap())
            .collect();
        assert!(
            names.contains(&"notes.txt") && !names.contains(&".env"),
            "{names:?}"
        );
        assert_eq!(body["withheld"], 2);

        let read = call(&mut g, "read_text", &root.join("shared/notes.txt"));
        assert!(
            read["content"][0]["text"]
                .as_str()
                .unwrap()
                .contains("hello")
        );
        let refused = call(&mut g, "read_text", &root.join("private/diary.txt"));
        assert_eq!(refused["isError"], true);

        let log = read_log(&root.join("log.jsonl"), 10);
        assert_eq!(log.len(), 3);
        assert_eq!(log[0].outcome, "refused");
        assert_eq!(log[0].reason, "outside");
        assert_eq!(log[2].tool, "list");

        let unknown = reply(&mut g, json!({"jsonrpc":"2.0","id":9,"method":"nope"}));
        assert_eq!(unknown["error"]["code"], -32601);
    }
}
