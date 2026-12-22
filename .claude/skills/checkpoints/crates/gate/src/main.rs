use sha2::{Digest, Sha256};
use std::env;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::exit;
use std::time::{SystemTime, UNIX_EPOCH};

const KINDS: [(&str, &str); 2] = [("specs", "spec"), ("architecture", "architecture")];

fn main() {
    let args: Vec<String> = env::args().collect();
    let code = match args.get(1).map(String::as_str) {
        Some("approve") => cmd_approve(args.get(2)),
        Some("check") => cmd_check(args.get(2)),
        Some("status") => cmd_status(),
        Some("lint") => cmd_lint(args.get(2)),
        Some("hook") => cmd_hook(),
        _ => {
            eprintln!("usage: gate <approve DOC | check SLUG | status | lint DOC | hook>");
            2
        }
    };
    exit(code);
}

fn repo_root_from(start: &Path) -> Option<PathBuf> {
    let mut dir = start.to_path_buf();
    loop {
        if dir.join(".git").exists() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}

fn repo_root() -> Option<PathBuf> {
    repo_root_from(&env::current_dir().ok()?)
}

fn normalize(text: &str) -> String {
    let mut out: Vec<&str> = text
        .replace("\r\n", "\n")
        .leak()
        .split('\n')
        .map(|line| line.trim_end())
        .collect();
    while out.last() == Some(&"") {
        out.pop();
    }
    out.join("\n")
}

fn doc_hash(path: &Path) -> Result<String, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    hasher.update(normalize(&text).as_bytes());
    Ok(format!("{:x}", hasher.finalize()))
}

fn doc_kind_slug(doc: &Path) -> Result<(String, String), String> {
    let parent = doc
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("");
    let kind = KINDS
        .iter()
        .find(|(dir, _)| *dir == parent)
        .map(|(_, k)| k.to_string())
        .ok_or_else(|| format!("{} is not under .checkpoints/specs or .checkpoints/architecture", doc.display()))?;
    let slug = doc
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "doc has no file stem".to_string())?
        .to_string();
    Ok((kind, slug))
}

fn approval_path(root: &Path, kind: &str, slug: &str) -> PathBuf {
    root.join(".checkpoints")
        .join("approvals")
        .join(format!("{kind}-{slug}.json"))
}

fn iso_utc(secs: u64) -> String {
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        y,
        m,
        d,
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

fn now_iso() -> String {
    iso_utc(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
    )
}

fn cmd_approve(doc: Option<&String>) -> i32 {
    let Some(doc) = doc else {
        eprintln!("usage: gate approve <doc-path>");
        return 2;
    };
    let doc = match fs::canonicalize(doc) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("cannot resolve {doc}: {e}");
            return 1;
        }
    };
    let Some(root) = repo_root_from(&doc) else {
        eprintln!("{} is not inside a git repo", doc.display());
        return 1;
    };
    let (kind, slug) = match doc_kind_slug(&doc) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let hash = match doc_hash(&doc) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let record = serde_json::json!({
        "doc": format!(".checkpoints/{}/{slug}.md", if kind == "spec" { "specs" } else { "architecture" }),
        "kind": kind,
        "slug": slug,
        "hash": hash,
        "approved_at": now_iso(),
    });
    let path = approval_path(&root, &kind, &slug);
    if let Some(dir) = path.parent() {
        if let Err(e) = fs::create_dir_all(dir) {
            eprintln!("cannot create {}: {e}", dir.display());
            return 1;
        }
    }
    if let Err(e) = fs::write(&path, format!("{}\n", serde_json::to_string_pretty(&record).unwrap())) {
        eprintln!("cannot write {}: {e}", path.display());
        return 1;
    }
    println!("approved {kind} '{slug}' at hash {}", &hash[..12]);
    0
}

fn check_one(root: &Path, kind: &str, slug: &str) -> Result<(), String> {
    let dir = if kind == "spec" { "specs" } else { "architecture" };
    let doc = root.join(".checkpoints").join(dir).join(format!("{slug}.md"));
    if !doc.exists() {
        return Err(format!(
            "no {kind} doc: {}. Fix: run the {kind} dialogue for '{slug}'.",
            doc.display()
        ));
    }
    let approval = approval_path(root, kind, slug);
    if !approval.exists() {
        return Err(format!(
            "{kind} '{slug}' is not approved. Fix: get an explicit yes, then `gate approve {}`.",
            doc.display()
        ));
    }
    let recorded: serde_json::Value = fs::read_to_string(&approval)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .ok_or_else(|| format!("unreadable approval record {}. Fix: re-approve the doc.", approval.display()))?;
    let recorded_hash = recorded["hash"].as_str().unwrap_or("");
    let current = doc_hash(&doc)?;
    if recorded_hash != current {
        return Err(format!(
            "{kind} '{slug}' changed after approval (was {}, now {}). Fix: review the diff since approval, then re-approve.",
            &recorded_hash[..12.min(recorded_hash.len())],
            &current[..12]
        ));
    }
    Ok(())
}

fn cmd_check(slug: Option<&String>) -> i32 {
    let Some(slug) = slug else {
        eprintln!("usage: gate check <slug>");
        return 2;
    };
    let Some(root) = repo_root() else {
        eprintln!("not inside a git repo");
        return 1;
    };
    let mut failures = Vec::new();
    for kind in ["spec", "architecture"] {
        if let Err(e) = check_one(&root, kind, slug) {
            failures.push(e);
        }
    }
    if failures.is_empty() {
        println!("'{slug}' is fully approved; implement may proceed");
        0
    } else {
        for f in &failures {
            eprintln!("BLOCKED: {f}");
        }
        1
    }
}

fn active_slug(root: &Path) -> Option<String> {
    fs::read_to_string(root.join(".checkpoints").join("ACTIVE"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

fn cmd_status() -> i32 {
    let Some(root) = repo_root() else {
        eprintln!("not inside a git repo");
        return 1;
    };
    if !root.join(".checkpoints").exists() {
        println!("no .checkpoints/ here: checkpoints is not in use in this repo (opt-in)");
        return 0;
    }
    match active_slug(&root) {
        None => println!("no active implementation (no .checkpoints/ACTIVE); gates are disarmed"),
        Some(slug) => {
            println!("active checkpoint: {slug} (.checkpoints/ACTIVE)");
            for kind in ["spec", "architecture"] {
                match check_one(&root, kind, &slug) {
                    Ok(()) => println!("  {kind}: approved, hash intact"),
                    Err(e) => println!("  {kind}: {e}"),
                }
            }
        }
    }
    for kind_dir in ["specs", "architecture"] {
        let dir = root.join(".checkpoints").join(kind_dir);
        let Ok(entries) = fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("md") {
                continue;
            }
            if let Ok((kind, slug)) = doc_kind_slug(&path) {
                let state = match check_one(&root, &kind, &slug) {
                    Ok(()) => "approved".to_string(),
                    Err(_) if approval_path(&root, &kind, &slug).exists() => "INVALIDATED (edited after approval)".to_string(),
                    Err(_) => "draft".to_string(),
                };
                println!("  {kind_dir}/{slug}.md: {state}");
            }
        }
    }
    0
}

fn cmd_lint(doc: Option<&String>) -> i32 {
    let Some(doc) = doc else {
        eprintln!("usage: gate lint <doc-path>");
        return 2;
    };
    let doc = PathBuf::from(doc);
    let (kind, _) = match doc_kind_slug(&doc) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let text = match fs::read_to_string(&doc) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("cannot read {}: {e}", doc.display());
            return 1;
        }
    };
    let required: &[&str] = if kind == "spec" {
        &["# ", "## Problem", "## Requirements", "## What Ben checks", "## Review record"]
    } else {
        &["# ", "## Situations", "## Constraints emitted", "## Review record"]
    };
    let mut problems = Vec::new();
    for heading in required {
        if !text.lines().any(|l| l.starts_with(heading)) {
            problems.push(format!("missing section: {}", heading.trim()));
        }
    }
    let lines = text.lines().count();
    if lines > 300 {
        problems.push(format!(
            "doc is {lines} lines (cap 300): specs say what Ben checks, concisely — cut or split the checkpoint"
        ));
    }
    if problems.is_empty() {
        println!("{} passes lint", doc.display());
        0
    } else {
        for p in &problems {
            eprintln!("LINT: {p}");
        }
        1
    }
}

fn cmd_hook() -> i32 {
    let mut input = String::new();
    if std::io::stdin().read_to_string(&mut input).is_err() {
        return 0;
    }
    let Ok(event): Result<serde_json::Value, _> = serde_json::from_str(&input) else {
        return 0;
    };
    let file_path = event["tool_input"]["file_path"]
        .as_str()
        .or_else(|| event["tool_input"]["notebook_path"].as_str());
    let Some(file_path) = file_path else { return 0 };
    let cwd = event["cwd"].as_str().map(PathBuf::from).or_else(|| env::current_dir().ok());
    let Some(cwd) = cwd else { return 0 };
    let target = if Path::new(file_path).is_absolute() {
        PathBuf::from(file_path)
    } else {
        cwd.join(file_path)
    };
    let Some(root) = repo_root_from(&cwd) else { return 0 };
    let Some(slug) = active_slug(&root) else { return 0 };
    let checkpoints_dir = root.join(".checkpoints");
    if target.starts_with(&checkpoints_dir) {
        return 0;
    }
    if !target.starts_with(&root) {
        return 0;
    }
    let mut failures = Vec::new();
    for kind in ["spec", "architecture"] {
        if let Err(e) = check_one(&root, kind, &slug) {
            failures.push(e);
        }
    }
    if failures.is_empty() {
        return 0;
    }
    eprintln!(
        "checkpoint '{slug}' is active here but not cleared to implement. {} If this checkpoint is stale, delete .checkpoints/ACTIVE.",
        failures.join(" ")
    );
    2
}
