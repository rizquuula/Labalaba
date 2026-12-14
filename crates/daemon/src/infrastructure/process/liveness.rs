//! PID liveness checks with best-effort identity verification.
//!
//! PIDs are recycled, so a stale PID can refer to an unrelated process.
//! Wherever the platform exposes an executable name, these helpers compare
//! it against the task's expected name before confirming ownership.

use crate::domain::task::entity::Task;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProcessState {
    Alive,
    /// The process has exited, or the PID belongs to a different executable.
    Gone,
    /// The operating system did not provide enough information to verify the process.
    Unknown,
}

/// The executable name we expect the OS process backing a task to report.
///
/// Windows administrator tasks record the PowerShell wrapper's PID. Other
/// tasks record the PID of the runner's first token (`uv` for `uv run`) or the
/// task's `executable`. Return the file stem for comparison.
pub fn expected_process_stem(task: &Task) -> Option<String> {
    #[cfg(target_os = "windows")]
    if task.run_as_admin {
        // The recorded PID belongs to the PowerShell wrapper awaiting the elevated task.
        return Some("powershell".to_owned());
    }

    let raw = match task.runner_prefix.as_deref() {
        Some(prefix) => prefix.split_whitespace().next().map(str::to_string),
        None => None,
    }
    .unwrap_or_else(|| task.executable.clone());

    file_stem(&raw)
}

/// Extract the file stem from a path-like string, handling both `/` and `\`
/// separators and stripping any extension (so `C:\bin\app.exe` -> `app`).
fn file_stem(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let last_component = trimmed
        .rsplit(|c| c == '/' || c == '\\')
        .next()
        .unwrap_or(trimmed);
    let stem = match last_component.rsplit_once('.') {
        Some((before, _ext)) if !before.is_empty() => before,
        _ => last_component,
    };
    if stem.is_empty() {
        None
    } else {
        Some(stem.to_string())
    }
}

/// Require a confirmed live process for an operation that acts on its PID.
pub fn is_task_process_alive(pid: u32, expected_stem: Option<&str>) -> bool {
    task_process_state(pid, expected_stem) == ProcessState::Alive
}

/// Check whether `pid` is alive and belongs to the expected executable.
/// Pass `None` to check liveness alone.
#[cfg(target_os = "windows")]
pub fn task_process_state(pid: u32, expected_stem: Option<&str>) -> ProcessState {
    use std::os::windows::io::{AsHandle, AsRawHandle, FromRawHandle, OwnedHandle};
    use windows_sys::Win32::Foundation::{
        GetLastError, ERROR_INVALID_PARAMETER, WAIT_OBJECT_0, WAIT_TIMEOUT,
    };
    use windows_sys::Win32::System::Threading::{
        OpenProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    };

    // Open one process object so the image query and wait use the same identity.
    let handle = unsafe {
        OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        )
    };
    if handle.is_null() {
        return match unsafe { GetLastError() } {
            ERROR_INVALID_PARAMETER => ProcessState::Gone,
            _ => ProcessState::Unknown,
        };
    }
    // SAFETY: OpenProcess succeeded and transferred ownership of this handle.
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };

    let identity_matches = match expected_stem {
        Some(stem) => query_process_identity(handle.as_handle(), stem),
        None => Some(true),
    };

    // A process handle becomes signaled on exit, regardless of the exit code.
    match unsafe { WaitForSingleObject(handle.as_raw_handle(), 0) } {
        WAIT_OBJECT_0 => ProcessState::Gone,
        WAIT_TIMEOUT => match identity_matches {
            Some(true) => ProcessState::Alive,
            Some(false) => ProcessState::Gone,
            None => ProcessState::Unknown,
        },
        _ => ProcessState::Unknown,
    }
}

/// Check whether `pid` is alive and belongs to the expected executable.
/// Pass `None` to check liveness alone.
#[cfg(not(target_os = "windows"))]
pub fn task_process_state(pid: u32, expected_stem: Option<&str>) -> ProcessState {
    if !pid_is_alive(pid) {
        return ProcessState::Gone;
    }
    match expected_stem {
        Some(stem) if !process_identity_matches(pid, stem) => ProcessState::Gone,
        _ => ProcessState::Alive,
    }
}

#[cfg(not(target_os = "windows"))]
fn pid_is_alive(pid: u32) -> bool {
    unsafe { libc::kill(pid as i32, 0) == 0 }
}

/// Best-effort identity check: does the live process named `pid` look like it
/// is running `expected_stem`? Conservative — returns `false` when identity
/// cannot be determined on a platform that supports the check.
#[cfg(target_os = "linux")]
fn process_identity_matches(pid: u32, expected_stem: &str) -> bool {
    match read_proc_identity(pid) {
        Some(idents) => idents.iter().any(|name| comm_matches(name, expected_stem)),
        // /proc should exist on Linux; if we genuinely can't read it, be
        // conservative and disown the process.
        None => false,
    }
}

// macOS (and any other Unix without /proc): we have no cheap identity source,
// so liveness alone must stand. kept as a separate helper per the brief.
#[cfg(all(unix, not(target_os = "linux")))]
fn process_identity_matches(_pid: u32, _expected_stem: &str) -> bool {
    true
}

#[cfg(target_os = "windows")]
fn query_process_identity(
    handle: std::os::windows::io::BorrowedHandle<'_>,
    expected_stem: &str,
) -> Option<bool> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::Threading::{
        QueryFullProcessImageNameW, PROCESS_NAME_NATIVE, PROCESS_NAME_WIN32,
    };

    // Allow extended-length paths and their terminating NUL.
    let mut image = vec![0u16; 32_768];
    let mut query_matches = |format| {
        let mut len = image.len() as u32;
        // SAFETY: The handle is valid and the buffer holds len UTF-16 units.
        if unsafe {
            QueryFullProcessImageNameW(handle.as_raw_handle(), format, image.as_mut_ptr(), &mut len)
        } == 0
            || len == 0
        {
            return None;
        }

        let image = String::from_utf16(image.get(..len as usize)?).ok()?;
        Some(image_name_matches(&image, expected_stem))
    };

    let win32_matches = query_matches(PROCESS_NAME_WIN32);
    if win32_matches == Some(true) {
        return Some(true);
    }

    // The Win32 and native paths can differ after an on-disk rename.
    match (win32_matches, query_matches(PROCESS_NAME_NATIVE)) {
        (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    }
}

/// Compare a Windows image's file stem, ignoring ASCII case.
#[cfg(any(target_os = "windows", test))]
fn image_name_matches(image_name: &str, expected_stem: &str) -> bool {
    file_stem(image_name).is_some_and(|stem| stem.eq_ignore_ascii_case(expected_stem))
}

/// Read `/proc/{pid}/comm` and the first token of `/proc/{pid}/cmdline` as
/// candidate identity strings. Returns `None` only if neither can be read.
#[cfg(target_os = "linux")]
fn read_proc_identity(pid: u32) -> Option<Vec<String>> {
    let mut idents = Vec::new();

    if let Ok(comm) = std::fs::read_to_string(format!("/proc/{}/comm", pid)) {
        let comm = comm.trim();
        if !comm.is_empty() {
            idents.push(comm.to_string());
        }
    }

    if let Ok(cmdline) = std::fs::read(format!("/proc/{}/cmdline", pid)) {
        // cmdline is NUL-separated; the first segment is argv[0].
        if let Some(argv0) = cmdline.split(|&b| b == 0).next() {
            if let Ok(s) = std::str::from_utf8(argv0) {
                let s = s.trim();
                if !s.is_empty() {
                    idents.push(s.to_string());
                }
            }
        }
    }

    if idents.is_empty() {
        None
    } else {
        Some(idents)
    }
}

/// Match a `/proc` identity string against the expected stem. `comm` is
/// truncated to 15 chars by the kernel, and argv[0] may be a full path, so we
/// compare on file stems and also accept a truncation-prefix match.
#[cfg(any(target_os = "linux", test))]
fn comm_matches(candidate: &str, expected_stem: &str) -> bool {
    let cand_stem = file_stem(candidate).unwrap_or_else(|| candidate.to_string());
    if cand_stem.eq_ignore_ascii_case(expected_stem) {
        return true;
    }
    // `comm` is capped at 15 bytes (TASK_COMM_LEN-1); accept a prefix match so
    // a long executable name still verifies against its truncated comm.
    cand_stem.len() == 15 && expected_stem.len() > 15 && expected_stem.starts_with(&cand_stem)
}

#[cfg(test)]
mod tests {
    use super::*;
    use labalaba_shared::task::TaskId;
    use std::collections::HashMap;

    fn task_with(executable: &str, runner_prefix: Option<&str>) -> Task {
        Task {
            id: TaskId::new(),
            description: "t".to_string(),
            executable: executable.to_string(),
            arguments: vec![],
            working_directory: None,
            environment: HashMap::new(),
            run_as_admin: false,
            auto_restart: false,
            schedule: None,
            startup_delay_ms: 0,
            depends_on: vec![],
            runner_prefix: runner_prefix.map(str::to_string),
            pids: vec![],
        }
    }

    #[test]
    fn file_stem_strips_dir_and_ext() {
        assert_eq!(file_stem("/usr/bin/python3").as_deref(), Some("python3"));
        assert_eq!(file_stem("C:\\bin\\app.exe").as_deref(), Some("app"));
        assert_eq!(file_stem("node").as_deref(), Some("node"));
        assert_eq!(file_stem("./run.sh").as_deref(), Some("run"));
        assert_eq!(file_stem("   ").as_deref(), None);
        assert_eq!(file_stem("").as_deref(), None);
        // Leading-dot names keep their name (no extension to strip).
        assert_eq!(file_stem(".bashrc").as_deref(), Some(".bashrc"));
    }

    #[test]
    fn expected_stem_uses_runner_first_token() {
        let t = task_with("/proj/app.py", Some("uv run"));
        assert_eq!(expected_process_stem(&t).as_deref(), Some("uv"));

        let t = task_with("/proj/app.py", Some("python3"));
        assert_eq!(expected_process_stem(&t).as_deref(), Some("python3"));
    }

    #[test]
    fn expected_stem_uses_executable_without_runner() {
        let t = task_with("/usr/local/bin/myserver", None);
        assert_eq!(expected_process_stem(&t).as_deref(), Some("myserver"));

        let t = task_with("C:\\svc\\worker.exe", None);
        assert_eq!(expected_process_stem(&t).as_deref(), Some("worker"));
    }

    #[test]
    fn comm_matches_exact_and_path_forms() {
        assert!(comm_matches("python3", "python3"));
        assert!(comm_matches("/usr/bin/python3", "python3"));
        assert!(comm_matches("Python3", "python3"));
        assert!(!comm_matches("bash", "python3"));
    }

    #[test]
    fn comm_matches_truncated_15_char_prefix() {
        // comm truncates to 15 chars; a 20-char expected name should still match.
        let expected = "averylongbinaryname_v2"; // > 15 chars
        let comm = &expected[..15]; // kernel-truncated comm
        assert_eq!(comm.len(), 15);
        assert!(comm_matches(comm, expected));
        // But a non-prefix 15-char comm must not match.
        assert!(!comm_matches("totallydifferent", expected));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn expected_stem_uses_admin_wrapper_instead_of_runner() {
        let mut task = task_with(r"C:\Jobs\worker.py", Some("uv run"));
        task.run_as_admin = true;
        assert_eq!(expected_process_stem(&task).as_deref(), Some("powershell"));
    }

    #[test]
    fn image_name_matches_exact_stem_in_windows_paths() {
        assert!(image_name_matches(r"C:\Tools\Python.EXE", "python"));
        assert!(image_name_matches(
            r"\Device\HarddiskVolume3\Tools\Python.EXE",
            "python"
        ));
        assert!(!image_name_matches(r"C:\Tools\node.exe", "python"));
        assert!(!image_name_matches(r"C:\Tools\python.exe.old", "python"));
    }

    #[cfg(any(target_os = "linux", target_os = "windows"))]
    #[test]
    fn task_process_state_checks_current_process_identity() {
        let pid = std::process::id();
        let executable = std::env::current_exe().unwrap();
        let stem = file_stem(executable.to_str().unwrap()).unwrap();

        assert_eq!(task_process_state(pid, Some(&stem)), ProcessState::Alive);
        assert_eq!(task_process_state(pid, None), ProcessState::Alive);
        assert_eq!(
            task_process_state(pid, Some("unrelated")),
            ProcessState::Gone
        );
        assert!(!is_task_process_alive(pid, Some("unrelated")));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn task_process_state_reports_exited_windows_child() {
        use std::process::{Command, Stdio};

        let mut child = Command::new(std::env::current_exe().unwrap())
            .arg("--list")
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        assert!(child.wait().unwrap().success());
        assert_eq!(task_process_state(pid, None), ProcessState::Gone);
    }
}
