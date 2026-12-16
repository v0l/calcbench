use std::path::PathBuf;
use std::sync::Mutex;

struct Sandbox {
    dir: PathBuf,
    _guard: std::sync::MutexGuard<'static, ()>,
}

static SERIAL: Mutex<()> = Mutex::new(());

impl Sandbox {
    fn new(tag: &str) -> Sandbox {
        let guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("calcbench-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        unsafe { std::env::set_var("CALCBENCH_DATA", &dir) };
        Sandbox { dir, _guard: guard }
    }

    fn handle(&self) -> flexi_logger::LoggerHandle {
        calcbench::log::build_for_test().expect("the logger starts")
    }

    fn log_text(&self) -> String {
        std::fs::read_to_string(self.dir.join("log").join("calcbench_rCURRENT.log")).unwrap_or_default()
    }

    fn names(&self) -> Vec<String> {
        let mut out: Vec<String> = std::fs::read_dir(self.dir.join("log"))
            .map(|entries| entries.filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().to_string())).collect())
            .unwrap_or_default();
        out.sort();
        out
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn rotation_keeps_a_limited_number_of_files() {
    let s = Sandbox::new("rotate");
    let handle = s.handle();
    for i in 0..600 {
        log::info!("rotation probe line {i} with enough padding to push the file past the rotation size");
    }
    handle.flush();
    let names = s.names();
    let rotated = names.iter().filter(|n| n.starts_with("calcbench_r2")).count();
    handle.shutdown();
    assert!(rotated >= 1, "nothing rotated: {names:?}");
    assert!(rotated <= calcbench::log::KEEP_FILES_FOR_TEST, "kept too many: {names:?}");
}

#[test]
fn secrets_do_not_reach_the_log() {
    let s = Sandbox::new("redact");
    let handle = s.handle();
    log::info!("failed with token=supersecret and password=hunter2 and note=visible");
    handle.flush();
    let text = s.log_text();
    handle.shutdown();
    assert!(!text.contains("supersecret"), "{text}");
    assert!(!text.contains("hunter2"), "{text}");
    assert!(text.contains("token=<redacted>"), "{text}");
    assert!(text.contains("note=visible"), "{text}");
}