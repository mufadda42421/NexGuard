//! Removable drive detection for USB connection notifications.

/// List currently connected removable drive roots, e.g. `["E:\\", "F:\\"]`.
pub fn removable_drives() -> Vec<String> {
    #[cfg(windows)]
    {
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::{
            GetDriveTypeW, GetLogicalDrives, DRIVE_REMOVABLE,
        };
        let mut drives = Vec::new();
        unsafe {
            let mask = GetLogicalDrives();
            if mask == 0 {
                return drives;
            }
            let mut letter = b'A';
            while letter <= b'Z' {
                let bit = 1u32 << ((letter - b'A') as u32);
                if mask & bit != 0 {
                    let root = [letter as u16, b':' as u16, b'\\' as u16, 0u16];
                    if GetDriveTypeW(PCWSTR(root.as_ptr())) == DRIVE_REMOVABLE {
                        drives.push(format!("{}:\\", letter as char));
                    }
                }
                letter += 1;
            }
        }
        drives
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}
