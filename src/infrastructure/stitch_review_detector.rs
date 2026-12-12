use std::fs::{OpenOptions, TryLockError};
use std::path::{Path, PathBuf};

use crate::infrastructure::constants::STITCH_REVIEW_RUNNING_LOCK_FILE_NAME;
#[cfg(any(target_os = "windows", test))]
use crate::infrastructure::constants::STITCH_REVIEW_WINDOWS_EXE_NAME;
#[cfg(target_os = "windows")]
use crate::infrastructure::constants::STITCH_REVIEW_WINDOWS_RUNNING_EVENT_NAME;

fn stitch_review_home_dir() -> PathBuf {
    if let Some(user_dirs) = directories::UserDirs::new() {
        return user_dirs.home_dir().to_path_buf();
    }
    if let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
        && !home.is_empty()
    {
        return PathBuf::from(home);
    }
    PathBuf::from(".")
}

/// Returns the expected path of Stitch Review's OS presence lock file.
pub fn stitch_review_lock_path() -> PathBuf {
    directories::ProjectDirs::from("com", "stitch", "StitchReview")
        .map(|p| p.data_local_dir().to_path_buf())
        .unwrap_or_else(|| stitch_review_home_dir().join(".stitch-review"))
        .join(STITCH_REVIEW_RUNNING_LOCK_FILE_NAME)
}

/// Non-destructively probes whether an existing lock file is currently held by another process.
///
/// Never creates the file or parent directories.
pub fn is_lock_file_held(path: &Path) -> bool {
    let Ok(file) = OpenOptions::new().read(true).write(true).open(path) else {
        return false;
    };

    match file.try_lock() {
        Err(TryLockError::WouldBlock) => true,
        Ok(()) => {
            let _ = file.unlock();
            false
        }
        Err(TryLockError::Error(_)) => false,
    }
}

#[cfg_attr(not(any(target_os = "windows", test)), allow(dead_code))]
fn matches_windows_exe_name(wide_buf: &[u16], target_exe: &str) -> bool {
    let nul_pos = wide_buf
        .iter()
        .position(|&c| c == 0)
        .unwrap_or(wide_buf.len());
    let exe_name = String::from_utf16_lossy(&wide_buf[..nul_pos]);
    exe_name.eq_ignore_ascii_case(target_exe)
}

#[cfg(target_os = "windows")]
fn is_windows_running_event_present(name: &str) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenEventW, SYNCHRONIZATION_SYNCHRONIZE};

    let wide: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
    let handle = unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, 0, wide.as_ptr()) };
    if handle.is_null() {
        return false;
    }
    unsafe {
        CloseHandle(handle);
    }
    true
}

#[cfg(target_os = "windows")]
fn is_windows_process_running(target_exe: &str) -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
        TH32CS_SNAPPROCESS,
    };

    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
        return false;
    }

    let current_pid = std::process::id();
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };

    let mut found = false;
    if unsafe { Process32FirstW(snapshot, &mut entry) } != 0 {
        loop {
            if entry.th32ProcessID != current_pid
                && matches_windows_exe_name(&entry.szExeFile, target_exe)
            {
                found = true;
                break;
            }
            if unsafe { Process32NextW(snapshot, &mut entry) } == 0 {
                break;
            }
        }
    }

    unsafe {
        CloseHandle(snapshot);
    }
    found
}

/// Returns `true` if Stitch Review is currently detected as running.
pub fn is_stitch_review_running() -> bool {
    #[cfg(target_os = "windows")]
    if is_windows_running_event_present(STITCH_REVIEW_WINDOWS_RUNNING_EVENT_NAME) {
        return true;
    }

    if is_lock_file_held(&stitch_review_lock_path()) {
        return true;
    }

    #[cfg(target_os = "windows")]
    if is_windows_process_running(STITCH_REVIEW_WINDOWS_EXE_NAME) {
        return true;
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_test_dir(label: &str) -> PathBuf {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock after epoch")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "stitch-review-detector-{label}-{}-{unique}",
            std::process::id()
        ))
    }

    #[test]
    fn is_lock_file_held_returns_false_when_missing_without_creating_file() {
        let dir = temp_test_dir("missing");
        let lock_path = dir.join("nested").join(STITCH_REVIEW_RUNNING_LOCK_FILE_NAME);

        assert!(!is_lock_file_held(&lock_path));
        assert!(!lock_path.exists());
        assert!(!dir.exists());
    }

    #[test]
    fn is_lock_file_held_returns_false_for_unlocked_stale_file() {
        let dir = temp_test_dir("stale");
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let lock_path = dir.join(STITCH_REVIEW_RUNNING_LOCK_FILE_NAME);
        std::fs::write(&lock_path, b"").expect("create stale lock file");

        assert!(!is_lock_file_held(&lock_path));
        assert!(lock_path.is_file());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn is_lock_file_held_detects_active_shared_lock_and_clears_after_drop() {
        let dir = temp_test_dir("active");
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let lock_path = dir.join(STITCH_REVIEW_RUNNING_LOCK_FILE_NAME);

        let holder = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)
            .expect("open lock file");
        holder.try_lock_shared().expect("acquire shared lock");

        assert!(is_lock_file_held(&lock_path));

        drop(holder);
        assert!(!is_lock_file_held(&lock_path));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn matches_windows_exe_name_handles_nul_termination_and_case() {
        let mut buf = [0u16; 260];
        let name: Vec<u16> = "Stitch-Review-RS.EXE".encode_utf16().collect();
        buf[..name.len()].copy_from_slice(&name);
        // Trailing garbage after NUL must be ignored.
        buf[name.len() + 1] = b'x' as u16;

        assert!(matches_windows_exe_name(&buf, STITCH_REVIEW_WINDOWS_EXE_NAME));
        assert!(!matches_windows_exe_name(&buf, "stitch-rs.exe"));
        assert!(!matches_windows_exe_name(&[0u16; 4], STITCH_REVIEW_WINDOWS_EXE_NAME));
    }

    #[test]
    fn stitch_review_lock_path_ends_with_running_lock() {
        let path = stitch_review_lock_path();
        assert_eq!(
            path.file_name().and_then(|n| n.to_str()),
            Some(STITCH_REVIEW_RUNNING_LOCK_FILE_NAME)
        );
    }
}
