use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};
use std::{fs, path::Path, time::Duration};

use crate::{
    cli::Settings,
    git::{commit, git},
    nonblank,
};
pub const PREFS: [&str; 4] = ["mode", "policy", "base", "language"];

fn open(path: &Path, create: bool) -> Result<Connection> {
    if create {
        let dir = path.parent().context("Missing database directory")?;
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(dir)?;
    }
    let db = Connection::open(path)?;
    #[cfg(unix)]
    if create {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    db.busy_timeout(Duration::from_secs(10))?;
    Ok(db)
}

pub fn settings(
    repo: &Path,
    activation: Option<&str>,
    options: Option<&Settings>,
) -> Result<Value> {
    let common = repo.join(git(repo, &["rev-parse", "--git-common-dir"])?);
    let path = common.join("dev-harness/config.sqlite3");
    let mut result =
        json!({"activation":"manual","mode":null,"policy":null,"base":null,"language":null});
    let mut changes = Vec::new();
    if let Some(value) = activation {
        changes.push(("activation", Some(value.to_owned())));
    }
    if let Some(opts) = options {
        let prefs = json!({"mode":opts.mode,"base":opts.base,"language":opts.language,"policy":opts.policy});
        for key in PREFS {
            let unset = opts.unset.iter().any(|v| v == key);
            if let Some(value) = prefs[key].as_str() {
                ensure!(!unset, "Choose either --{key} or --unset {key}.");
                let value = nonblank(value, &format!("a nonempty {key}"))?;
                if key == "base" {
                    commit(repo, value)?;
                }
                changes.push((key, Some(value.to_owned())));
            } else if unset {
                changes.push((key, None));
            }
        }
    }
    if changes.is_empty() && !path.exists() {
        return Ok(result);
    }
    let mut db = open(&path, !changes.is_empty())?;
    let behavior = if changes.is_empty() {
        TransactionBehavior::Deferred
    } else {
        TransactionBehavior::Immediate
    };
    let tx = db.transaction_with_behavior(behavior)?;
    if !changes.is_empty() {
        tx.execute(
            "CREATE TABLE IF NOT EXISTS settings (name TEXT PRIMARY KEY,value TEXT NOT NULL)",
            [],
        )?;
        for (name, value) in changes {
            if let Some(value) = value {
                tx.execute(
                    "INSERT OR REPLACE INTO settings VALUES (?,?)",
                    params![name, value],
                )?;
            } else {
                tx.execute("DELETE FROM settings WHERE name=?", [name])?;
            }
        }
    }
    if tx.table_exists(None, "settings")? {
        let mut stmt = tx.prepare("SELECT name,value FROM settings")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let name: String = row.get(0)?;
            result[name] = row.get::<_, String>(1)?.into();
        }
    }
    tx.commit()?;
    Ok(result)
}

pub fn session<T>(
    dir: &Path,
    name: &str,
    create: bool,
    update: impl FnOnce(&mut Value, &Connection) -> Result<T>,
) -> Result<T> {
    ensure!(
        (1..=64).contains(&name.len())
            && name.starts_with(|c: char| c.is_ascii_alphanumeric())
            && name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-')),
        "Use a session name with letters, numbers, underscores or hyphens."
    );
    let path = dir.join("state.sqlite3");
    ensure!(
        create || path.is_file(),
        "No session here. Start one with 'start'."
    );
    let mut db = open(&path, create)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    if create {
        tx.execute(
            "CREATE TABLE IF NOT EXISTS sessions (name TEXT PRIMARY KEY,data TEXT NOT NULL)",
            [],
        )?;
    }
    let row: Option<String> = tx
        .query_row("SELECT data FROM sessions WHERE name=?", [name], |r| {
            r.get(0)
        })
        .optional()?;
    ensure!(
        !create || row.is_none(),
        "Session already exists. Use 'status' to resume or select another --session."
    );
    ensure!(
        create || row.is_some(),
        "Session not found. Check --session or use 'start'."
    );
    let mut state = match &row {
        Some(data) => serde_json::from_str(data)?,
        None => json!({}),
    };
    ensure!(state.is_object(), "Invalid saved session.");
    let before = state.clone();
    let result = update(&mut state, &tx)?;
    if row.is_none() || state != before {
        tx.execute(
            "INSERT OR REPLACE INTO sessions VALUES (?,?)",
            params![name, state.to_string()],
        )?;
    }
    tx.commit()?;
    Ok(result)
}

pub fn list(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub fn records<'a>(state: &'a mut Value, key: &str) -> Result<&'a mut Vec<Value>> {
    if state.get(key).is_none() {
        state[key] = json!([]);
    }
    state[key]
        .as_array_mut()
        .with_context(|| format!("Invalid session field: {key}"))
}
pub fn remove(state: &mut Value, key: &str) -> Option<Value> {
    state.as_object_mut()?.remove(key)
}
pub fn archive(state: &mut Value, key: &str, history: &str) -> Result<()> {
    if let Some(value) = remove(state, key) {
        records(state, history)?.push(value);
    }
    Ok(())
}
