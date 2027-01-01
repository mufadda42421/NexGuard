//! Process enumeration, foreground detection and termination through the
//! Win32 API.

use serde::{Deserialize, Serialize};

use crate::error::AppResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessInfo {
    pub pid: u32,
    /// Executable file name, lower-case, e.g. `chrome.exe`.
    pub name: String,
    /// Full image path when it can be read (requires PROCESS_QUERY_LIMITED_INFORMATION).
    pub exe_path: Option<String>,
}

impl ProcessInfo {
    pub fn from_path(pid: u32, path: &str) -> Self {
        let lower = path.to_lowercase();
        let name = lower
            .rsplit(['\\', '/'])
            .next()
            .unwrap_or(&lower)
            .to_string();
        ProcessInfo {
            pid,
            name,
            exe_path: Some(path.to_string()),
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use crate::error::AppError;
    use windows::core::PWSTR;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, MAX_PATH};
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    fn wide_to_string(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Full image path for a PID, or None when the process cannot be opened
    /// (protected processes) or has exited.
    pub fn process_path(pid: u32) -> Option<String> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = [0u16; MAX_PATH as usize];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut size,
            )
            .is_ok();
            let _ = CloseHandle(handle);
            if ok && size > 0 {
                Some(wide_to_string(&buf[..size as usize]))
            } else {
                None
            }
        }
    }

    pub fn list_processes() -> Vec<ProcessInfo> {
        let mut out = Vec::new();
        unsafe {
            let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return out;
            };
            let mut entry = PROCESSENTRY32W {
                dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            if Process32FirstW(snapshot, &mut entry).is_ok() {
                loop {
                    let name = wide_to_string(&entry.szExeFile).to_lowercase();
                    let pid = entry.th32ProcessID;
                    let exe_path = if pid > 4 { process_path(pid) } else { None };
                    out.push(ProcessInfo {
                        pid,
                        name,
                        exe_path,
                    });
                    if Process32NextW(snapshot, &mut entry).is_err() {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snapshot);
        }
        out
    }

    /// The process that owns the foreground window (the app the child is
    /// currently using).
    pub fn foreground_process() -> Option<ProcessInfo> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0 == 0 {
                return None;
            }
            let mut pid: u32 = 0;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 {
                return None;
            }
            let path = process_path(pid);
            if let Some(p) = &path {
                return Some(ProcessInfo::from_path(pid, p));
            }
            // Fall back to the snapshot for the process name (e.g. UWP apps
            // where the image path is not readable).
            list_processes().into_iter().find(|p| p.pid == pid)
        }
    }

    /// Terminate a user application. Refuses to touch protected processes.
    pub fn terminate_process(pid: u32, name: &str, exe_path: Option<&str>) -> AppResult<()> {
        if crate::windows::is_protected_process(name, exe_path) {
            return Err(AppError::Forbidden(format!(
                "refusing to terminate protected process {name} (pid {pid})"
            )));
        }
        unsafe {
            let handle =
                OpenProcess(PROCESS_TERMINATE, false, pid).map_err(|e| {
                    AppError::Windows(format!("cannot open {name} (pid {pid}): {e}"))
                })?;
            let result = TerminateProcess(handle, 1);
            let _ = CloseHandle(handle);
            result.map_err(|e| AppError::Windows(format!("cannot terminate {name}: {e}")))
        }
    }

    pub fn is_elevated() -> bool {
        // The service runs as LocalSystem; a cheap proxy is checking whether the
        // process token is a member of the Administrators group via the token.
        // `OpenProcessToken` + `CheckTokenMembership` is available in the
        // Win32_Security feature set.
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::Security::{
            AllocateAndInitializeSid, CheckTokenMembership, FreeSid, PSID,
            SECURITY_NT_AUTHORITY, SID_IDENTIFIER_AUTHORITY, SECURITY_BUILTIN_DOMAIN_RID,
            DOMAIN_ALIAS_RID_ADMINS,
        };
        use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
        use windows::Win32::Security::TOKEN_QUERY;
        unsafe {
            let mut token = HANDLE::default();
            if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).is_err() {
                return false;
            }
            let mut admin_sid = PSID(std::ptr::null_mut());
            let authority = SID_IDENTIFIER_AUTHORITY {
                Value: SECURITY_NT_AUTHORITY,
            };
            if AllocateAndInitializeSid(
                &authority,
                2,
                SECURITY_BUILTIN_DOMAIN_RID as u32,
                DOMAIN_ALIAS_RID_ADMINS as u32,
                0,
                0,
                0,
                0,
                0,
                0,
                &mut admin_sid,
            )
            .is_err()
            {
                return false;
            }
            let mut is_admin = windows::Win32::Foundation::BOOL(0);
            let ok = CheckTokenMembership(Some(token), admin_sid, &mut is_admin).is_ok();
            let _ = FreeSid(admin_sid);
            let _ = CloseHandle(token);
            ok && is_admin.as_bool()
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::*;
    use crate::error::{AppError, AppResult};

    pub fn process_path(_pid: u32) -> Option<String> {
        None
    }
    pub fn list_processes() -> Vec<ProcessInfo> {
        Vec::new()
    }
    pub fn foreground_process() -> Option<ProcessInfo> {
        None
    }
    pub fn terminate_process(_pid: u32, _name: &str, _exe_path: Option<&str>) -> AppResult<()> {
        Err(AppError::Windows(
            "process termination is only available on Windows".into(),
        ))
    }
    pub fn is_elevated() -> bool {
        false
    }
}

pub use imp::{foreground_process, is_elevated, list_processes, process_path, terminate_process};
