use flexi_logger::{
    Age, Cleanup, Criterion, Duplicate, ErrorChannel, FileSpec, Logger, LoggerHandle, Naming,
    WriteMode,
};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub use log::LevelFilter;

pub const MEASURED_BYTES_PER_FAILURE: u64 = 351;
pub const LONGEST_MEASURED_RUN_FAILURES: u64 = 200;
pub const RETENTION_DAYS: u32 = 7;
const DEFAULT_LEVEL: LevelFilter = LevelFilter::Info;
const LEVEL_VAR: &str = "CALCBENCH_LOG";

static HANDLE: OnceLock<Mutex<Option<LoggerHandle>>> = OnceLock::new();

pub fn data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("CALCBENCH_DATA") {
        return PathBuf::from(dir);
    }
    match directories::ProjectDirs::from("", "", "calcbench") {
        Some(dirs) => dirs.data_dir().to_path_buf(),
        None => std::env::temp_dir().join("calcbench"),
    }
}

pub fn log_dir() -> PathBuf {
    data_dir().join("log")
}

pub const FILE_STEM: &str = "calcbench";
pub const FILE_INFIX: &str = "rCURRENT";

pub fn log_path() -> PathBuf {
    log_dir().join(format!("{FILE_STEM}_{FILE_INFIX}.log"))
}

pub fn level() -> LevelFilter {
    std::env::var(LEVEL_VAR)
        .ok()
        .and_then(|v| v.trim().parse::<LevelFilter>().ok())
        .unwrap_or(DEFAULT_LEVEL)
}

pub fn level_filter() -> LevelFilter {
    level()
}

fn format(
    write: &mut dyn std::io::Write,
    now: &mut flexi_logger::DeferredNow,
    record: &log::Record,
) -> std::io::Result<()> {
    let message = redact(&format!("{}", record.args()));
    write!(
        write,
        "{} {:<5} {} {}",
        now.format("%Y-%m-%d %H:%M:%S%.3f"),
        record.level(),
        record.target(),
        message
    )?;
    writeln!(write)
}

fn redact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for word in text.split_whitespace() {
        let Some((name, value)) = word.split_once('=') else {
            out.push_str(word);
            out.push(' ');
            continue;
        };
        let secret = matches!(
            name.to_lowercase().as_str(),
            "token"
                | "secret"
                | "password"
                | "passwd"
                | "key"
                | "api_key"
                | "apikey"
                | "credential"
                | "credentials"
                | "authorization"
                | "bearer"
                | "private_key"
        );
        out.push_str(name);
        out.push('=');
        out.push_str(if secret { "<redacted>" } else { value });
        out.push(' ');
    }
    out.trim_end().to_string()
}

pub fn init() -> Result<(), String> {
    let handle = build()?;
    let slot = HANDLE.get_or_init(|| Mutex::new(None));
    let mut guard = slot.lock().unwrap_or_else(|e| e.into_inner());
    drop(guard.replace(handle));
    Ok(())
}

pub fn build() -> Result<LoggerHandle, String> {
    let logger = Logger::with(spec(level()))
        .log_to_file(file_spec())
        .append()
        .rotate(
            Criterion::AgeOrSize(Age::Day, rotate_after_bytes(&log_dir())),
            Naming::Timestamps,
            Cleanup::KeepLogFiles(crate::settings::load().keep_files as usize),
        )
        .write_mode(WriteMode::Direct)
        .format(format)
        .duplicate_to_stderr(Duplicate::Error)
        .error_channel(ErrorChannel::DevNull)
        .panic_if_error_channel_is_broken(false);
    logger.start().map_err(|e| e.to_string())
}

#[cfg(unix)]
fn block_size(dir: &Path) -> u64 {
    use std::os::unix::fs::MetadataExt;
    let _ = std::fs::create_dir_all(dir);
    std::fs::metadata(dir)
        .map(|m| m.blksize())
        .unwrap_or(4096)
        .max(512)
}

#[cfg(not(unix))]
fn block_size(_dir: &Path) -> u64 {
    4096
}

pub fn rotate_after_bytes(dir: &Path) -> u64 {
    let block = block_size(dir);
    (MEASURED_BYTES_PER_FAILURE * LONGEST_MEASURED_RUN_FAILURES).div_ceil(block) * block
}

fn spec(level: LevelFilter) -> flexi_logger::LogSpecification {
    match level {
        LevelFilter::Off => flexi_logger::LogSpecification::off(),
        LevelFilter::Error => flexi_logger::LogSpecification::error(),
        LevelFilter::Warn => flexi_logger::LogSpecification::warn(),
        LevelFilter::Info => flexi_logger::LogSpecification::info(),
        LevelFilter::Debug => flexi_logger::LogSpecification::debug(),
        LevelFilter::Trace => flexi_logger::LogSpecification::trace(),
    }
}

fn file_spec() -> FileSpec {
    FileSpec::default()
        .directory(log_dir())
        .basename(FILE_STEM)
        .suppress_timestamp()
        .suffix("log")
}

pub fn path() -> PathBuf {
    log_path()
}

pub fn set_level(filter: LevelFilter) {
    unsafe {
        std::env::set_var(LEVEL_VAR, filter.to_string());
    }
    log::set_max_level(filter);
}

pub fn tail(lines: usize) -> String {
    let path = log_path();
    let Ok(text) = std::fs::read_to_string(&path) else {
        return format!("no log yet at {}", path.display());
    };
    let keep: Vec<&str> = text
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();
    if keep.is_empty() {
        return format!("the log is empty at {}", path.display());
    }
    let start = keep.len().saturating_sub(lines);
    keep[start..].join("\n")
}

pub fn export(to: &Path) -> Result<String, String> {
    flush();
    let from = log_path();
    let text = std::fs::read_to_string(&from).map_err(|e| format!("{}: {e}", from.display()))?;
    let lines = text.lines().count();
    if let Some(parent) = to.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    std::fs::write(to, text).map_err(|e| format!("{}: {e}", to.display()))?;
    Ok(format!("wrote {lines} lines to {}", to.display()))
}

pub fn flush() {
    let slot = HANDLE.get_or_init(|| Mutex::new(None));
    if let Ok(guard) = slot.lock()
        && let Some(handle) = guard.as_ref()
    {
        handle.flush();
    }
}

pub fn shutdown() {
    let slot = HANDLE.get_or_init(|| Mutex::new(None));
    if let Ok(mut guard) = slot.lock() {
        if let Some(handle) = guard.as_mut() {
            handle.shutdown();
        }
        *guard = None;
    }
}

pub fn startup() {
    let platform = platform_name();
    let line = format!(
        "calcbench {} starting, revision {}, {platform} {}, level {}, log {}, settings {}",
        env!("CARGO_PKG_VERSION"),
        revision(),
        platform,
        level(),
        log_path().display(),
        crate::settings::store_path().display()
    );
    log::info!("{line}");
    flush();
}

fn platform_name() -> &'static str {
    if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        std::env::consts::OS
    }
}

fn revision() -> String {
    let built = env!("VERGEN_GIT_DESCRIBE");
    if built.is_empty() {
        "unknown".to_string()
    } else {
        built.to_string()
    }
}

pub fn install_crash_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let location = info
            .location()
            .map(|l| format!("{}:{} {}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown place".into());
        let payload = if let Some(s) = info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "unknown payload".into()
        };
        log::error!("crash at {}: {}", location, redact(&payload));
        flush();
        previous(info);
    }));
}
