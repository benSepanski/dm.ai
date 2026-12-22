use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::process::exit;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    let mut stage = String::new();
    let mut text = String::new();
    let mut context = String::new();
    let mut auto = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--stage" => stage = args.next().unwrap_or_default(),
            "--text" => text = args.next().unwrap_or_default(),
            "--context" => context = args.next().unwrap_or_default(),
            "--auto" => auto = true,
            other => {
                eprintln!("unknown argument: {other}");
                usage_exit();
            }
        }
    }
    if stage.is_empty() || text.is_empty() || context.is_empty() {
        usage_exit();
    }
    let root = repo_root().unwrap_or_else(|| {
        eprintln!("not inside a git repo");
        exit(1);
    });
    let dir = root.join(".checkpoints");
    if let Err(e) = fs::create_dir_all(&dir) {
        eprintln!("cannot create {}: {e}", dir.display());
        exit(1);
    }
    let entry = serde_json::json!({
        "ts": now_iso(),
        "session": env::var("CLAUDE_SESSION_ID").unwrap_or_else(|_| "unknown".into()),
        "stage": stage,
        "text": text,
        "context": context,
        "auto": auto,
    });
    let path = dir.join("complaints.jsonl");
    let result = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut f| writeln!(f, "{entry}"));
    match result {
        Ok(()) => println!("logged complaint to {}", path.display()),
        Err(e) => {
            eprintln!("cannot append to {}: {e}", path.display());
            exit(1);
        }
    }
}

fn usage_exit() -> ! {
    eprintln!("usage: complain --stage <spec|architecture|implement|driver|other> --text \"the gripe\" --context \"what was happening and what was expected\" [--auto]");
    exit(2);
}

fn repo_root() -> Option<PathBuf> {
    let mut dir = env::current_dir().ok()?;
    loop {
        if dir.join(".git").exists() {
            return Some(dir);
        }
        if !dir.pop() {
            return None;
        }
    }
}

fn now_iso() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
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
