#![cfg(windows)]

use std::thread;
use std::time::Duration;

use sysinfo::{CpuRefreshKind, MemoryRefreshKind, System};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM, LRESULT, HINSTANCE};
use windows::Win32::Graphics::Gdi::{HBRUSH, HGDIOBJ};
use windows::Win32::Graphics::Gdi::GetStockObject;
use windows::Win32::System::Console::{AttachConsole, FreeConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::monitor;

static mut SYSTEM: Option<System> = None;
static mut COMPONENTS: Option<sysinfo::Components> = None;
static mut TEMPS_ERROR: Option<String> = None;
static mut TOP: usize = 10;
static mut EDIT_HWND: HWND = HWND(std::ptr::null_mut());

unsafe fn update_content() {
    if let Some(sys) = SYSTEM.as_mut() {
        sys.refresh_cpu_specifics(CpuRefreshKind::everything());
        sys.refresh_memory();
        monitor::refresh_processes(sys);
        if let Some(list) = COMPONENTS.as_mut() {
            list.refresh(false);
        }
        let snapshot = monitor::collect(
            sys,
            COMPONENTS.as_ref(),
            TEMPS_ERROR.clone(),
            System::uptime().unwrap_or(0),
        );
        let text = monitor::render(&snapshot, TOP);
        if !EDIT_HWND.0.is_null() {
            let _ = SetWindowTextW(EDIT_HWND, &HSTRING::from(text));
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let hinstance = GetModuleHandleW(None).unwrap_or_default();
            let edit = CreateWindowExW(
                WS_EX_CLIENTEDGE,
                w!("EDIT"),
                None,
                WS_CHILD | WS_VISIBLE | WS_VSCROLL
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                        windows::Win32::UI::WindowsAndMessaging::ES_MULTILINE as u32,
                    )
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                        windows::Win32::UI::WindowsAndMessaging::ES_READONLY as u32,
                    )
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                        windows::Win32::UI::WindowsAndMessaging::ES_AUTOVSCROLL as u32,
                    ),
                0,
                0,
                880,
                660,
                Some(hwnd),
                None,
                Some(HINSTANCE(hinstance.0)),
                None,
            )
            .unwrap_or_default();
            EDIT_HWND = edit;
            let font = GetStockObject(windows::Win32::Graphics::Gdi::SYSTEM_FIXED_FONT);
            SendMessageW(edit, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
            SetTimer(Some(hwnd), 1, 1000, None);
            update_content();
            LRESULT(0)
        }
        WM_SIZE => {
            let mut rect = windows::Win32::Foundation::RECT::default();
            let _ = GetClientRect(hwnd, &mut rect);
            if !EDIT_HWND.0.is_null() {
                let _ = MoveWindow(
                    EDIT_HWND,
                    0,
                    0,
                    rect.right - rect.left,
                    rect.bottom - rect.top,
                    true,
                );
            }
            LRESULT(0)
        }
        WM_TIMER => {
            update_content();
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn run() -> Result<(), String> {
    // Detach the console that Windows created for this console-subsystem process.
    unsafe { let _ = FreeConsole(); }

    let mut system = System::new_all()
        .map_err(|e| format!("impossible de lire les informations systeme : {}", e))?;
    system.refresh_cpu_specifics(CpuRefreshKind::everything());
    system.refresh_memory_specifics(MemoryRefreshKind::everything());
    monitor::refresh_processes(&mut system);

    let (components, temps_error) = match sysinfo::Components::new_with_refreshed_list() {
        Ok(c) => (Some(c), None),
        Err(e) => (
            None,
            Some(format!("lecture des capteurs impossible : {}", e)),
        ),
    };

    thread::sleep(Duration::from_millis(250));
    system.refresh_cpu_specifics(CpuRefreshKind::everything());
    system.refresh_memory();
    monitor::refresh_processes(&mut system);
    let mut components = components;
    if let Some(list) = components.as_mut() {
        list.refresh(false);
    }

    unsafe {
        SYSTEM = Some(system);
        COMPONENTS = components;
        TEMPS_ERROR = temps_error;
        TOP = 10;
    }

    unsafe {
        let hinstance = GetModuleHandleW(None)
            .map_err(|e| format!("module introuvable : {}", e))?;

        let class_name = w!("RustyTaskMonitor");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: HINSTANCE(hinstance.0),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            hbrBackground: HBRUSH(GetStockObject(windows::Win32::Graphics::Gdi::WHITE_BRUSH).0),
            lpszClassName: class_name,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            // class may already be registered; continue
        }

        let hwnd = CreateWindowExW(
            windows::Win32::UI::WindowsAndMessaging::WS_EX_OVERLAPPEDWINDOW,
            class_name,
            w!("RustyTask - Moniteur systeme"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            920,
            720,
            None,
            None,
            Some(HINSTANCE(hinstance.0)),
            None,
        )
        .map_err(|e| format!("impossible de creer la fenetre : {}", e))?;
        if hwnd.0.is_null() {
            return Err("impossible de creer la fenetre".to_string());
        }

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    Ok(())
}
