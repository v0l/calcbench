use std::path::Path;
use std::process::Command;

fn sandbox(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "calcbench-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(dir: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_calcbench")).args(args).env("CALCBENCH_DATA", dir).output().unwrap();
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn log_text(dir: &Path) -> String {
    std::fs::read_to_string(dir.join("log").join("calcbench_rCURRENT.log")).unwrap_or_default()
}

#[test]
fn secrets_do_not_reach_the_log() {
    let dir = sandbox("redact");
    let _ = run(&dir, &["60", "mph", "to", "m/s"]);
    let text = log_text(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(!text.contains("token="), "{text}");
    assert!(!text.contains("hunter2"), "{text}");
    assert!(text.contains("calcbench 0.1.0 starting"), "{text}");
}

#[test]
fn the_session_stays_within_the_measured_band() {
    let dir = sandbox("session");
    for _ in 0..SESSION_LINES {
        let _ = run(&dir, &["1", "m", "+", "1", "s"]);
    }
    let bytes = log_text(&dir).len();
    let _ = std::fs::remove_dir_all(&dir);
    let per_run = bytes / SESSION_LINES;
    assert!(
        (MEASURED_PER_RUN..=MEASURED_PER_RUN + MEASURED_PER_RUN / 3).contains(&per_run),
        "{SESSION_LINES} failures wrote {per_run} bytes per run, the recorded run wrote {MEASURED_PER_RUN}"
    );
}

const SESSION_LINES: usize = 200;
const MEASURED_PER_RUN: usize = 351;