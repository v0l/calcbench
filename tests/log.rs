use std::path::PathBuf;
use std::process::Command;

struct Sandbox {
    dir: PathBuf,
}

impl Sandbox {
    fn new(tag: &str) -> Sandbox {
        let dir = std::env::temp_dir().join(format!(
            "calcbench-test-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .subsec_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Sandbox { dir }
    }

    fn run(&self, args: &[&str]) -> (bool, String, String) {
        let out = Command::new(env!("CARGO_BIN_EXE_calcbench"))
            .args(args)
            .env("CALCBENCH_DATA", &self.dir)
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        (out.status.success(), stdout, stderr)
    }

    fn log_text(&self) -> String {
        let path = self.dir.join("log").join("calcbench_rCURRENT.log");
        std::fs::read_to_string(&path).unwrap_or_default()
    }

    fn wait_for(&self, needle: &str) -> String {
        for _ in 0..100 {
            let text = self.log_text();
            if text.contains(needle) {
                return text;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        self.log_text()
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn a_failing_conversion_is_logged_with_its_cause() {
    let s = Sandbox::new("failing");
    let (ok, out, err) = s.run(&["1", "m", "+", "1", "s"]);
    assert!(!ok, "{out} {err}");
    let text = s.wait_for("failed evaluation");
    assert!(text.contains("1 m + 1 s"), "{text}");
    assert!(text.contains("incompatible"), "{text}");
}

#[test]
fn a_passing_conversion_stays_out_of_the_log_until_debug() {
    let s = Sandbox::new("passing");
    let (ok, out, err) = s.run(&["60", "mph", "to", "m/s"]);
    assert!(ok, "{out} {err}");
    assert_eq!(out, "26.8224 m / s");
    let quiet = s.log_text();
    assert!(!quiet.contains("evaluated"), "{quiet}");
    s.run(&["log", "level", "debug"]);
    std::process::Command::new(env!("CARGO_BIN_EXE_calcbench"))
        .args(["60", "mph", "to", "m/s"])
        .env("CALCBENCH_DATA", &s.dir)
        .env("CALCBENCH_LOG", "debug")
        .output()
        .unwrap();
    let text = s.wait_for("evaluated");
    assert!(text.contains("60 mph to m/s"), "{text}");
    assert!(text.contains("26.8224 m / s"), "{text}");
}

#[test]
fn log_path_tail_and_level_work_on_the_sandbox() {
    let s = Sandbox::new("commands");
    let (ok, out, _) = s.run(&["log", "path"]);
    assert!(ok, "{out}");
    assert!(
        out.ends_with(&format!(
            "log{}calcbench_rCURRENT.log",
            std::path::MAIN_SEPARATOR
        )),
        "{out}"
    );
    assert!(s.run(&["log", "tail"]).0);
    assert!(s.run(&["log", "level"]).1.contains("info"));
    assert!(
        s.run(&["log", "level", "warn"])
            .1
            .to_lowercase()
            .contains("warn")
    );
    assert!(!s.run(&["log", "level", "nonsense"]).0);
    assert!(!s.run(&["log", "nonsense"]).0);
}

#[test]
fn log_export_copies_the_log_to_a_file() {
    let s = Sandbox::new("export");
    s.run(&["1", "m", "+", "1", "s"]);
    let target = s.dir.join("copy.log");
    let (ok, _, err) = s.run(&["log", "export", target.to_str().unwrap()]);
    assert!(ok, "{err}");
    let text = std::fs::read_to_string(&target).unwrap();
    assert!(text.contains("failed evaluation"), "{text}");
}

#[test]
fn formula_errors_are_logged_with_the_formula_id() {
    let s = Sandbox::new("formula");
    let (ok, out, err) = s.run(&["formula", "ohm", "V=12", "R=470", "I=1"]);
    assert!(!ok, "{out} {err}");
    let text = s.wait_for("formula ohm");
    assert!(text.contains("V=12 R=470 I=1"), "{text}");
    assert!(text.contains("leave one out"), "{text}");
}

#[test]
fn startup_block_names_the_version_platform_and_paths() {
    let s = Sandbox::new("startup");
    s.run(&["log", "path"]);
    let text = s.wait_for("starting");
    assert!(
        text.contains(concat!(
            "calcbench ",
            env!("CARGO_PKG_VERSION"),
            " starting"
        )),
        "{text}"
    );
    assert!(text.contains("linux"), "{text}");
    assert!(text.contains("settings.toml"), "{text}");
}

#[test]
fn an_unknown_command_fails_with_the_engine_reason() {
    let s = Sandbox::new("unknown");
    let (ok, _, err) = s.run(&["nonsense-command"]);
    assert!(!ok);
    assert!(err.contains("unknown identifier"), "{err}");
    let text = s.wait_for("failed evaluation nonsense-command");
    assert!(text.contains("nonsense-command"), "{text}");
}
