#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod css;
mod desktop;
mod icons;
mod model;
mod renderer;
mod ui;

use windows::core::w;
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

fn main() {
    unsafe {
        // Ensure sharp rendering on high-DPI monitors
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        // Single-instance guard so launching twice doesn't duplicate groups
        let mutex = CreateMutexW(None, false, w!("Local\\DeskGrid_SingleInstance_Mutex"));
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(h) = mutex {
                let _ = CloseHandle(h);
            }
            return;
        }

        let com_ok = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();

        if let Err(err) = ui::run() {
            eprintln!("DeskGrid erro: {err}");
        }

        if com_ok {
            CoUninitialize();
        }
        if let Ok(h) = mutex {
            let _ = CloseHandle(h);
        }
    }
}
