use std::path::Path;
use std::process::Command;

fn sandbox(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "calcbench-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn run(dir: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_calcbench"))
        .args(args)
        .env("CALCBENCH_DATA", dir)
        .output()
        .unwrap();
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
    assert!(
        text.contains(concat!(
            "calcbench ",
            env!("CARGO_PKG_VERSION"),
            " starting"
        )),
        "{text}"
    );
}

#[test]
fn the_session_stays_within_the_measured_band() {
    let dir = sandbox("session");
    for _ in 0..SESSION_LINES {
        let _ = run(&dir, &["1", "m", "+", "1", "s"]);
    }
    let bytes: usize = std::fs::read_dir(dir.join("log"))
        .unwrap()
        .flatten()
        .map(|e| {
            std::fs::read_to_string(e.path())
                .map(|t| t.len())
                .unwrap_or(0)
        })
        .sum();
    let _ = std::fs::remove_dir_all(&dir);
    let per_run = bytes / SESSION_LINES;
    assert!(
        (MEASURED_PER_RUN..=MEASURED_PER_RUN + MEASURED_PER_RUN / 3).contains(&per_run),
        "{SESSION_LINES} failures wrote {per_run} bytes per run, the recorded run wrote {MEASURED_PER_RUN}"
    );
}

#[test]
fn rotation_size_is_the_longest_measured_run_in_whole_blocks() {
    let dir = sandbox("rotsize");
    let bytes = calcbench::log::rotate_after_bytes(&dir);
    let _ = std::fs::remove_dir_all(&dir);
    let longest =
        calcbench::log::MEASURED_BYTES_PER_FAILURE * calcbench::log::LONGEST_MEASURED_RUN_FAILURES;
    assert_eq!(
        calcbench::log::MEASURED_BYTES_PER_FAILURE as usize,
        MEASURED_PER_RUN
    );
    assert_eq!(
        calcbench::log::LONGEST_MEASURED_RUN_FAILURES as usize,
        SESSION_LINES
    );
    assert!(bytes >= longest && bytes < longest + 65536, "{bytes}");
}

#[test]
fn default_kept_files_follow_the_retention_window() {
    assert_eq!(
        calcbench::settings::Settings::default().keep_files,
        calcbench::log::RETENTION_DAYS
    );
}

const SESSION_LINES: usize = 200;
const MEASURED_PER_RUN: usize = 351;
