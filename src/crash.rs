//! Last-resort panic and native-exception logging.
//!
//! Writes to `%APPDATA%\TaskbarVisualizer\crash.txt` so a crash on another
//! machine can be diagnosed without a debugger attached.

use std::io::Write;

use windows::core::PCWSTR;
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::Diagnostics::Debug::{
    SetUnhandledExceptionFilter, EXCEPTION_CONTINUE_SEARCH, EXCEPTION_POINTERS,
};
use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleExW};

pub fn install() {
    std::panic::set_hook(Box::new(|info| {
        let location = info
            .location()
            .map(|location| format!("{}:{}", location.file(), location.line()))
            .unwrap_or_else(|| "unknown".to_string());
        let message = if let Some(message) = info.payload().downcast_ref::<&str>() {
            (*message).to_string()
        } else if let Some(message) = info.payload().downcast_ref::<String>() {
            message.clone()
        } else {
            "unknown panic".to_string()
        };
        let backtrace = std::backtrace::Backtrace::force_capture();
        write_crash(&format!("PANIC at {location}: {message}\n{backtrace}\n"));
    }));

    unsafe {
        let _ = SetUnhandledExceptionFilter(Some(exception_filter));
    }
}

fn write_crash(text: &str) {
    let Some(dir) = crate::config::data_dir() else {
        return;
    };
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("crash.txt"))
    {
        let _ = file.write_all(text.as_bytes());
    }
}

unsafe extern "system" fn exception_filter(info: *const EXCEPTION_POINTERS) -> i32 {
    if info.is_null() {
        return EXCEPTION_CONTINUE_SEARCH;
    }
    let record = (*info).ExceptionRecord;
    if record.is_null() {
        return EXCEPTION_CONTINUE_SEARCH;
    }

    let code = (*record).ExceptionCode.0;
    let address = (*record).ExceptionAddress;
    let mut module = HMODULE::default();
    let mut module_name = String::new();
    // GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT
    if GetModuleHandleExW(0x4 | 0x2, PCWSTR(address as *const u16), &mut module).is_ok() {
        let mut buffer = [0u16; 1024];
        let len = GetModuleFileNameW(Some(module), &mut buffer) as usize;
        if len > 0 {
            module_name = String::from_utf16_lossy(&buffer[..len]);
        }
    }

    write_crash(&format!(
        "EXCEPTION code=0x{code:08X} address=0x{:X} module={module_name}\n",
        address as usize
    ));
    EXCEPTION_CONTINUE_SEARCH
}
