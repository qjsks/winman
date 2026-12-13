//! 小工具：宽字符转换、大小/时间格式化。

use std::time::{SystemTime, UNIX_EPOCH};

use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

/// 用系统默认关联程序打开文件/目录
pub fn shell_open(path: &std::path::Path) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    let op = to_wide("open");
    let file = to_wide(&path.to_string_lossy());
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

/// UTF-8 -> 以 0 结尾的 UTF-16
pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// 以 0 结尾的 UTF-16 -> String
pub fn from_wide(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

pub fn fmt_size(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = n as f64;
    let mut i = 0;
    while v >= 1024.0 && i < UNITS.len() - 1 {
        v /= 1024.0;
        i += 1;
    }
    if i == 0 {
        format!("{n} B")
    } else {
        format!("{:.1} {}", v, UNITS[i])
    }
}

/// 本地时间 yyyy-MM-dd HH:mm
pub fn fmt_time(t: SystemTime) -> String {
    let d = match t.duration_since(UNIX_EPOCH) {
        Ok(d) => d,
        Err(_) => return "-".to_owned(),
    };
    let ticks = 116_444_736_000_000_000u64 + d.as_nanos() as u64 / 100;
    let ft = FILETIME {
        dwLowDateTime: (ticks & 0xFFFF_FFFF) as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    unsafe {
        let mut st: SYSTEMTIME = std::mem::zeroed();
        if FileTimeToSystemTime(&ft, &mut st) == 0 {
            return "-".to_owned();
        }
        let mut local: SYSTEMTIME = std::mem::zeroed();
        let p = SystemTimeToTzSpecificLocalTime(std::ptr::null(), &st, &mut local);
        let s = if p != 0 { local } else { st };
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            s.wYear, s.wMonth, s.wDay, s.wHour, s.wMinute
        )
    }
}
