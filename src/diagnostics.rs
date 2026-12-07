//! Diagnostics: log file, DebugView output, crash logger and user-facing message boxes.

use crate::*;

pub(crate) fn log_path() -> PathBuf {
    log_dir().join("nemotron-bubble.log")
}

pub(crate) const LOG_MAX_BYTES: u64 = 1024 * 1024;

pub(crate) fn log_info(message: &str) {
    write_log("INFO ", message);
}

pub(crate) fn log_error(message: &str) {
    write_log("ERROR", message);
}

/// How often opening the log file is tried while another program holds it.
const LOG_OPEN_ATTEMPTS: usize = 10;
const LOG_OPEN_RETRY_DELAY: Duration = Duration::from_millis(20);

/// Lines that could not be written to the log file, reported with the next line that can.
struct LostLogLines {
    count: usize,
    last_error: String,
}

/// Append one line to <exe dir>\log\nemotron-bubble.log (rotated to
/// .log.old at 1 MB) and mirror it to OutputDebugString so DebugView sees it.
pub(crate) fn write_log(level: &str, message: &str) {
    static LOST_LINES: Mutex<LostLogLines> = Mutex::new(LostLogLines { count: 0, last_error: String::new() });
    let mut lost_lines = LOST_LINES.lock().unwrap_or_else(|poisoned| poisoned.into_inner());

    let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S%.3f").to_string();
    let line = format!("[{timestamp}] {level} {message}\n");

    let debug = wide_null(&format!("[NemotronBubble] {level} {message}\n"));
    unsafe {
        OutputDebugStringW(debug.as_ptr());
    }
    #[cfg(debug_assertions)]
    eprint!("{line}");

    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if fs::metadata(&path).map(|m| m.len() > LOG_MAX_BYTES).unwrap_or(false) {
        let _ = fs::rename(&path, path.with_extension("log.old"));
    }
    if let Err(err) = append_log_line(&path, &mut lost_lines, &timestamp, &line) {
        let debug = wide_null(&format!("[NemotronBubble] ERROR The line above could not be written to the log file: {err}\n"));
        unsafe {
            OutputDebugStringW(debug.as_ptr());
        }
    }
}

/// Append `line` to the log file at `path`, preceded by a note about the lines that
/// were lost before. A line that cannot be written is counted in `lost_lines`.
fn append_log_line(path: &Path, lost_lines: &mut LostLogLines, timestamp: &str, line: &str) -> std::io::Result<()> {
    let mut text = String::new();
    if lost_lines.count > 0 {
        text.push_str(&format!(
            "[{timestamp}] ERROR {} log line(s) before this one could not be written: {}\n",
            lost_lines.count, lost_lines.last_error
        ));
    }
    text.push_str(line);
    match append_with_retry(path, text.as_bytes()) {
        Ok(()) => {
            lost_lines.count = 0;
            Ok(())
        }
        Err(err) => {
            lost_lines.count += 1;
            lost_lines.last_error = err.to_string();
            Err(err)
        }
    }
}

/// Append `bytes` to the file at `path`. Opening is retried for a moment, because
/// another program (an editor, a backup or a scanner) may hold the file without
/// sharing it. A failed write is not retried, so no line is written twice.
fn append_with_retry(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut attempt = 1;
    let mut file = loop {
        match fs::OpenOptions::new().create(true).append(true).open(path) {
            Ok(file) => break file,
            Err(_) if attempt < LOG_OPEN_ATTEMPTS => {
                attempt += 1;
                thread::sleep(LOG_OPEN_RETRY_DELAY);
            }
            Err(err) => return Err(err),
        }
    };
    file.write_all(bytes)
}

pub(crate) fn show_message_blocking(title: &str, text: &str, icon: MESSAGEBOX_STYLE) {
    let title = wide_null(title);
    let text = wide_null(text);
    unsafe {
        MessageBoxW(
            null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_OK | icon | MB_TOPMOST | MB_SETFOREGROUND,
        );
    }
}

/// Show a message box without blocking the caller (UI or engine thread).
pub(crate) fn notify_user(title: &str, text: &str, icon: MESSAGEBOX_STYLE) {
    let title = title.to_string();
    let text = text.to_string();
    thread::spawn(move || show_message_blocking(&title, &text, icon));
}

/// Append any panic (message + location, from any thread) to crash.log. The
/// release build has no console, so without this a panic that aborts the process
/// leaves no trace. Runs before unwinding, so it captures the cause even when the
/// panic later aborts by crossing an FFI callback boundary.
pub(crate) fn install_crash_logger() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let line = format!(
            "[{}] {}\n",
            Local::now().format("%Y-%m-%d %H:%M:%S"),
            info
        );
        let path = log_dir().join("crash.log");
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(&path) {
            let _ = file.write_all(line.as_bytes());
        }
        write_log("PANIC", &info.to_string());
        default(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;

    /// Open `path` the way another program can hold it: without sharing it at all.
    fn lock_exclusively(path: &Path) -> fs::File {
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .share_mode(0)
            .open(path)
            .expect("the log file can be locked")
    }

    #[test]
    fn a_locked_log_file_loses_the_line_and_the_next_line_reports_it() {
        let dir = TestDir::new("log-locked");
        let path = dir.path().join("test.log");
        let mut lost_lines = LostLogLines { count: 0, last_error: String::new() };

        let lock = lock_exclusively(&path);
        assert!(append_log_line(&path, &mut lost_lines, "T1", "[T1] INFO  first\n").is_err());
        assert_eq!(lost_lines.count, 1);
        drop(lock);

        append_log_line(&path, &mut lost_lines, "T2", "[T2] INFO  second\n").expect("the unlocked file can be written");
        assert_eq!(lost_lines.count, 0);
        let content = fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 2, "{content}");
        assert!(lines[0].starts_with("[T2] ERROR 1 log line(s) before this one could not be written: "), "{content}");
        assert_eq!(lines[1], "[T2] INFO  second");
    }

    #[test]
    fn a_log_file_locked_for_a_moment_is_written_after_waiting() {
        let dir = TestDir::new("log-briefly-locked");
        let path = dir.path().join("test.log");
        let mut lost_lines = LostLogLines { count: 0, last_error: String::new() };

        let lock = lock_exclusively(&path);
        let unlock = thread::spawn(move || {
            thread::sleep(LOG_OPEN_RETRY_DELAY * 3);
            drop(lock);
        });
        append_log_line(&path, &mut lost_lines, "T1", "[T1] INFO  waited\n").expect("the line is written once the lock is gone");
        unlock.join().unwrap();

        assert_eq!(lost_lines.count, 0);
        assert_eq!(fs::read_to_string(&path).unwrap(), "[T1] INFO  waited\n");
    }
}

