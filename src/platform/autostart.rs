use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
};

const RUN_SUBKEY: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const APP_VALUE_NAME: &str = "VikiIME";

fn to_wide_null(s: &str) -> Vec<u16> {
    let mut v: Vec<u16> = s.encode_utf16().collect();
    v.push(0);
    v
}

/// Tạo chuỗi lệnh thực thi bọc ngoặc kép an toàn cho khóa `Run` (hỗ trợ đường dẫn có dấu cách).
pub fn current_exe_autorun_command() -> Result<String, String> {
    let exe_path = std::env::current_exe()
        .map_err(|e| format!("Không thể xác định đường dẫn file thực thi hiện tại: {e}"))?;
    let path_str = exe_path.to_string_lossy();
    Ok(format!("\"{path_str}\""))
}

/// Kiểm tra ứng dụng hiện có đang được bật "Khởi động cùng Windows" trong `HKCU\...\Run` hay không.
pub fn is_autostart_enabled() -> bool {
    let subkey = to_wide_null(RUN_SUBKEY);
    let value_name = to_wide_null(APP_VALUE_NAME);
    let mut hkey: HKEY = null_mut();

    unsafe {
        let open_status = RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey);
        if open_status != ERROR_SUCCESS {
            return false;
        }

        let mut data_type: u32 = 0;
        let mut data_len: u32 = 0;
        let query_status = RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            null(),
            &mut data_type,
            null_mut(),
            &mut data_len,
        );
        let _ = RegCloseKey(hkey);

        query_status == ERROR_SUCCESS && data_type == REG_SZ && data_len > 2
    }
}

/// Bật hoặc tắt chế độ "Khởi động cùng Windows" cho tài khoản người dùng hiện tại (không cần UAC Admin).
pub fn set_autostart_enabled(enable: bool) -> Result<(), String> {
    let subkey = to_wide_null(RUN_SUBKEY);
    let value_name = to_wide_null(APP_VALUE_NAME);
    let mut hkey: HKEY = null_mut();

    unsafe {
        let open_status = RegOpenKeyExW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        );
        if open_status != ERROR_SUCCESS {
            return Err(format!(
                "Không thể mở khóa Registry HKCU\\...\\Run (mã lỗi Win32: {open_status})"
            ));
        }

        let result = if enable {
            let cmd = current_exe_autorun_command()?;
            let cmd_wide = to_wide_null(&cmd);
            let byte_len = (cmd_wide.len() * std::mem::size_of::<u16>()) as u32;
            let status = RegSetValueExW(
                hkey,
                value_name.as_ptr(),
                0,
                REG_SZ,
                cmd_wide.as_ptr() as *const u8,
                byte_len,
            );
            if status == ERROR_SUCCESS {
                Ok(())
            } else {
                Err(format!(
                    "Không thể ghi khóa Khởi động cùng Windows (mã lỗi Win32: {status})"
                ))
            }
        } else {
            let status = RegDeleteValueW(hkey, value_name.as_ptr());
            if status == ERROR_SUCCESS || status == ERROR_FILE_NOT_FOUND {
                Ok(())
            } else {
                Err(format!(
                    "Không thể xóa khóa Khởi động cùng Windows (mã lỗi Win32: {status})"
                ))
            }
        };

        let _ = RegCloseKey(hkey);
        result
    }
}
