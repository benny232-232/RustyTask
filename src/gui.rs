#![cfg(windows)]

use std::thread;
use std::time::Duration;

use sysinfo::{CpuRefreshKind, MemoryRefreshKind, System};
use windows::core::{w, HSTRING};
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreateSolidBrush,
    DeleteDC, DeleteObject, EndPaint, FillRect, GetStockObject, SelectObject, SetBkMode,
    SetTextColor, TextOutW, HBRUSH, HFONT, PAINTSTRUCT, SRCCOPY, TRANSPARENT,
};
use windows::Win32::System::Console::{AttachConsole, FreeConsole, ATTACH_PARENT_PROCESS};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::monitor;

static mut SYSTEM: Option<System> = None;
static mut COMPONENTS: Option<sysinfo::Components> = None;
static mut TEMPS_ERROR: Option<String> = None;
static mut TOP: usize = 12;
static mut SNAP: Option<monitor::Snapshot> = None;

static mut FONT_TITLE: HFONT = HFONT(std::ptr::null_mut());
static mut FONT_BODY: HFONT = HFONT(std::ptr::null_mut());
static mut FONT_SMALL: HFONT = HFONT(std::ptr::null_mut());
static mut FONT_MONO: HFONT = HFONT(std::ptr::null_mut());

fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF((b as u32) << 16 | (g as u32) << 8 | r as u32)
}

fn wstr(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

unsafe fn text(hdc: windows::Win32::Graphics::Gdi::HDC, font: HFONT, color: COLORREF, x: i32, y: i32, s: &str) {
    SelectObject(hdc, font.into());
    SetTextColor(hdc, color);
    SetBkMode(hdc, TRANSPARENT);
    let v = wstr(s);
    let _ = TextOutW(hdc, x, y, &v);
}

unsafe fn fill(hdc: windows::Win32::Graphics::Gdi::HDC, rect: &RECT, color: COLORREF) {
    let brush = CreateSolidBrush(color);
    FillRect(hdc, rect, brush);
    let _ = DeleteObject(brush.into());
}

unsafe fn update_content(hwnd: HWND) {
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
        SNAP = Some(snapshot);
        let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
    }
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let hdc = BeginPaint(hwnd, &mut ps);
    let mut rect = RECT::default();
    let _ = GetClientRect(hwnd, &mut rect);
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;

    let memdc = CreateCompatibleDC(Some(hdc));
    let bitmap = CreateCompatibleBitmap(hdc, width, height);
    let old_bitmap = SelectObject(memdc, bitmap.into());

    // Palette
    let bg = rgb(15, 17, 23);
    let card = rgb(26, 29, 39);
    let border = rgb(46, 50, 64);
    let text_main = rgb(235, 238, 245);
    let text_dim = rgb(150, 156, 175);
    let accent = rgb(124, 92, 255);
    let green = rgb(46, 204, 113);
    let amber = rgb(241, 196, 15);
    let red = rgb(231, 76, 60);

    // Fond
    fill(memdc, &rect, bg);

    // Marges
    let m = 20;
    let mut y = m;

    // En-tete
    text(memdc, FONT_TITLE, text_main, m, y, "RustyTask");
    text(memdc, FONT_SMALL, text_dim, m + 150, y + 6, "Moniteur systeme");
    if let Some(s) = SNAP.as_ref() {
        let up = format!("En service : {}", monitor::format_uptime(s.uptime_secs));
        text(memdc, FONT_SMALL, text_dim, width - 260, y + 6, &up);
    }
    y += 46;

    // Cartes CPU / Memoire / Temperatures
    let card_h = 150;
    let gap = 16;
    let card_w = (width - 2 * m - 2 * gap) / 3;
    let cards_y = y;

    // Carte CPU
    let r1 = RECT { left: m, top: cards_y, right: m + card_w, bottom: cards_y + card_h };
    fill(memdc, &r1, card);
    text(memdc, FONT_SMALL, text_dim, r1.left + 14, r1.top + 12, "PROCESSEUR");
    if let Some(s) = SNAP.as_ref() {
        let pct = format!("{:.1} %", s.cpu_usage);
        text(memdc, FONT_TITLE, accent, r1.left + 14, r1.top + 34, &pct);
        let freq = if s.cpu_freq_mhz > 0 {
            format!("{:.2} GHz", s.cpu_freq_mhz as f64 / 1000.0)
        } else {
            "freq. inconnue".to_string()
        };
        text(memdc, FONT_SMALL, text_dim, r1.left + 14, r1.top + 86, &s.cpu_name);
        text(memdc, FONT_SMALL, text_dim, r1.left + 14, r1.top + 106, &format!("{}  -  {} coeurs logiques", freq, s.cores.len()));
        // barre
        let bar_rect = RECT { left: r1.left + 14, top: r1.top + 74, right: r1.right - 14, bottom: r1.top + 82 };
        fill(memdc, &bar_rect, border);
        let filled_w = ((s.cpu_usage.clamp(0.0, 100.0) / 100.0) * (bar_rect.right - bar_rect.left) as f32) as i32;
        let filled_rect = RECT { left: bar_rect.left, top: bar_rect.top, right: bar_rect.left + filled_w, bottom: bar_rect.bottom };
        fill(memdc, &filled_rect, accent);
    }
    y = cards_y + card_h + gap;

    // Carte Memoire
    let r2 = RECT { left: m + card_w + gap, top: cards_y, right: m + 2 * card_w + gap, bottom: cards_y + card_h };
    fill(memdc, &r2, card);
    text(memdc, FONT_SMALL, text_dim, r2.left + 14, r2.top + 12, "MEMOIRE");
    if let Some(s) = SNAP.as_ref() {
        let rate = if s.mem_total > 0 { s.mem_used as f64 / s.mem_total as f64 * 100.0 } else { 0.0 };
        let pct = format!("{:.1} %", rate);
        text(memdc, FONT_TITLE, green, r2.left + 14, r2.top + 34, &pct);
        let used = format!("{:.1} Go", s.mem_used as f64 / 1_073_741_824.0);
        let total = format!("{:.1} Go", s.mem_total as f64 / 1_073_741_824.0);
        text(memdc, FONT_SMALL, text_dim, r2.left + 14, r2.top + 86, &format!("{} / {}", used, total));
        let bar_rect = RECT { left: r2.left + 14, top: r2.top + 74, right: r2.right - 14, bottom: r2.top + 82 };
        fill(memdc, &bar_rect, border);
        let filled_w = ((rate.clamp(0.0, 100.0) / 100.0) as f32 * (bar_rect.right - bar_rect.left) as f32) as i32;
        let filled_rect = RECT { left: bar_rect.left, top: bar_rect.top, right: bar_rect.left + filled_w, bottom: bar_rect.bottom };
        fill(memdc, &filled_rect, green);
    }

    // Carte Temperatures
    let r3 = RECT { left: m + 2 * (card_w + gap), top: cards_y, right: width - m, bottom: cards_y + card_h };
    fill(memdc, &r3, card);
    text(memdc, FONT_SMALL, text_dim, r3.left + 14, r3.top + 12, "TEMPERATURES");
    if let Some(s) = SNAP.as_ref() {
        if !s.temps.is_empty() {
            let mut ty = r3.top + 38;
            for (label, temp) in s.temps.iter().take(5) {
                let color = if *temp >= 80.0 { red } else if *temp >= 60.0 { amber } else { green };
                text(memdc, FONT_BODY, text_main, r3.left + 14, ty, label);
                let t = format!("{:.1} C", temp);
                text(memdc, FONT_BODY, color, r3.right - 70, ty, &t);
                ty += 22;
            }
        } else if let Some(err) = &s.temps_error {
            text(memdc, FONT_SMALL, text_dim, r3.left + 14, r3.top + 40, &format!("Indisponible ({})", err));
        } else {
            text(memdc, FONT_SMALL, text_dim, r3.left + 14, r3.top + 40, "Aucun capteur accessible.");
            text(memdc, FONT_SMALL, text_dim, r3.left + 14, r3.top + 62, "Capteur ACPI non expose");
            text(memdc, FONT_SMALL, text_dim, r3.left + 14, r3.top + 80, "sur ce PC.");
        }
    }

    y = cards_y + card_h + gap;

    // Coeurs CPU
    if let Some(s) = SNAP.as_ref() {
        if !s.cores.is_empty() {
            text(memdc, FONT_SMALL, text_dim, m, y, "UTILISATION PAR COEUR");
            y += 22;
            let cols = 4usize;
            let core_w = (width - 2 * m - (cols as i32 - 1) * 8) / cols as i32;
            let core_h = 34;
            let rows = (s.cores.len() + cols - 1) / cols;
            for (i, core) in s.cores.iter().enumerate() {
                let col = (i % cols) as i32;
                let row = (i / cols) as i32;
                let cx = m + col * (core_w + 8);
                let cy = y + row * (core_h + 6);
                let cr = RECT { left: cx, top: cy, right: cx + core_w, bottom: cy + core_h };
                fill(memdc, &cr, card);
                let label = format!("Coeur {:>2}", i);
                text(memdc, FONT_SMALL, text_dim, cx + 8, cy + 4, &label);
                let pct = format!("{:.0}%", core);
                text(memdc, FONT_SMALL, text_main, cx + core_w - 46, cy + 4, &pct);
                let bar_rect = RECT { left: cx + 8, top: cy + 20, right: cx + core_w - 8, bottom: cy + 26 };
                fill(memdc, &bar_rect, border);
                let filled_w = ((*core).clamp(0.0, 100.0) / 100.0 * (bar_rect.right - bar_rect.left) as f32) as i32;
                let filled_rect = RECT { left: bar_rect.left, top: bar_rect.top, right: bar_rect.left + filled_w, bottom: bar_rect.bottom };
                let color = if *core >= 80.0 { red } else if *core >= 50.0 { amber } else { accent };
                fill(memdc, &filled_rect, color);
            }
            y += (rows as i32) * (core_h + 6) + 10;
        }
    }

    // Tableau des processus
    text(memdc, FONT_SMALL, text_dim, m, y, "PROCESSUS LES PLUS ACTIFS");
    y += 22;
    let table_left = m;
    let table_right = width - m;
    let header_rect = RECT { left: table_left, top: y, right: table_right, bottom: y + 24 };
    fill(memdc, &header_rect, card);
    text(memdc, FONT_SMALL, text_main, table_left + 8, y + 4, "PID");
    text(memdc, FONT_SMALL, text_main, table_left + 90, y + 4, "CPU %");
    text(memdc, FONT_SMALL, text_main, table_left + 170, y + 4, "MEMOIRE");
    text(memdc, FONT_SMALL, text_main, table_left + 270, y + 4, "NOM");
    y += 26;

    if let Some(s) = SNAP.as_ref() {
        let row_h = 20;
        let max_rows = ((height - y - 20) / row_h).max(1) as usize;
        let shown = TOP.min(s.processes.len()).min(max_rows);
        for (idx, p) in s.processes.iter().take(shown).enumerate() {
            let ry = y + (idx as i32) * row_h;
            if idx % 2 == 1 {
                let rr = RECT { left: table_left, top: ry, right: table_right, bottom: ry + row_h };
                fill(memdc, &rr, card);
            }
            text(memdc, FONT_MONO, text_dim, table_left + 8, ry + 2, &format!("{:>6}", p.pid));
            let cpu_color = if p.cpu >= 10.0 { amber } else { text_main };
            text(memdc, FONT_MONO, cpu_color, table_left + 90, ry + 2, &format!("{:>6.1}", p.cpu));
            text(memdc, FONT_MONO, text_dim, table_left + 170, ry + 2, &format!("{:>8}", format!("{:.0} Mo", p.memory as f64 / 1_048_576.0)));
            text(memdc, FONT_MONO, text_main, table_left + 270, ry + 2, &p.name);
        }
        // pied
        let foot_y = height - 18;
        text(memdc, FONT_SMALL, text_dim, m, foot_y, &format!("{} processus  -  rafraichissement 1 s  -  fermer la fenetre pour quitter", s.process_count));
    }

    BitBlt(hdc, 0, 0, width, height, Some(memdc), 0, 0, SRCCOPY).ok();
    SelectObject(memdc, old_bitmap);
    let _ = DeleteObject(bitmap.into());
    let _ = DeleteDC(memdc);

    let _ = EndPaint(hwnd, &ps);
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            SetTimer(Some(hwnd), 1, 1000, None);
            update_content(hwnd);
            LRESULT(0)
        }
        WM_TIMER => {
            update_content(hwnd);
            LRESULT(0)
        }
        WM_SIZE => {
            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        WM_PAINT => {
            paint(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub unsafe fn run() -> Result<(), String> {
    unsafe { let _ = FreeConsole(); }

    let mut system = System::new_all()
        .map_err(|e| format!("impossible de lire les informations systeme : {}", e))?;
    system.refresh_cpu_specifics(CpuRefreshKind::everything());
    system.refresh_memory_specifics(MemoryRefreshKind::everything());
    monitor::refresh_processes(&mut system);

    let (components, temps_error) = match sysinfo::Components::new_with_refreshed_list() {
        Ok(c) => (Some(c), None),
        Err(e) => (None, Some(format!("lecture des capteurs impossible : {}", e))),
    };

    thread::sleep(Duration::from_millis(250));
    system.refresh_cpu_specifics(CpuRefreshKind::everything());
    system.refresh_memory();
    monitor::refresh_processes(&mut system);
    let mut components = components;
    if let Some(list) = components.as_mut() {
        list.refresh(false);
    }

    SYSTEM = Some(system);
    COMPONENTS = components;
    TEMPS_ERROR = temps_error;
    TOP = 12;

    // Snapshot initial
    if let Some(sys) = SYSTEM.as_ref() {
        SNAP = Some(monitor::collect(sys, COMPONENTS.as_ref(), TEMPS_ERROR.clone(), System::uptime().unwrap_or(0)));
    }

    FONT_TITLE = CreateFontW(26, 0, 0, 0, 700, 0, 0, 0, windows::Win32::Graphics::Gdi::DEFAULT_CHARSET, windows::Win32::Graphics::Gdi::OUT_DEFAULT_PRECIS, windows::Win32::Graphics::Gdi::CLIP_DEFAULT_PRECIS, windows::Win32::Graphics::Gdi::CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
    FONT_BODY = CreateFontW(15, 0, 0, 0, 400, 0, 0, 0, windows::Win32::Graphics::Gdi::DEFAULT_CHARSET, windows::Win32::Graphics::Gdi::OUT_DEFAULT_PRECIS, windows::Win32::Graphics::Gdi::CLIP_DEFAULT_PRECIS, windows::Win32::Graphics::Gdi::CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
    FONT_SMALL = CreateFontW(13, 0, 0, 0, 400, 0, 0, 0, windows::Win32::Graphics::Gdi::DEFAULT_CHARSET, windows::Win32::Graphics::Gdi::OUT_DEFAULT_PRECIS, windows::Win32::Graphics::Gdi::CLIP_DEFAULT_PRECIS, windows::Win32::Graphics::Gdi::CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
    FONT_MONO = CreateFontW(14, 0, 0, 0, 400, 0, 0, 0, windows::Win32::Graphics::Gdi::DEFAULT_CHARSET, windows::Win32::Graphics::Gdi::OUT_DEFAULT_PRECIS, windows::Win32::Graphics::Gdi::CLIP_DEFAULT_PRECIS, windows::Win32::Graphics::Gdi::CLEARTYPE_QUALITY, 0, w!("Consolas"));

    let hinstance = GetModuleHandleW(None)
        .map_err(|e| format!("module introuvable : {}", e))?;

    let class_name = w!("RustyTaskMonitor");
    let wc = WNDCLASSW {
        style: CS_HREDRAW | CS_VREDRAW,
        lpfnWndProc: Some(wnd_proc),
        hInstance: HINSTANCE(hinstance.0),
        hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
        hbrBackground: HBRUSH(GetStockObject(windows::Win32::Graphics::Gdi::BLACK_BRUSH).0),
        lpszClassName: class_name,
        ..Default::default()
    };
    RegisterClassW(&wc);

    let hwnd = CreateWindowExW(
        WS_EX_OVERLAPPEDWINDOW,
        class_name,
        w!("RustyTask - Moniteur systeme"),
        WS_OVERLAPPEDWINDOW | WS_VISIBLE,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        1040,
        760,
        None,
        None,
        Some(HINSTANCE(hinstance.0)),
        None,
    )
    .map_err(|e| format!("impossible de creer la fenetre : {}", e))?;

    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        let _ = TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    // Nettoyage
    unsafe {
        let _ = DeleteObject(FONT_TITLE.into());
        let _ = DeleteObject(FONT_BODY.into());
        let _ = DeleteObject(FONT_SMALL.into());
        let _ = DeleteObject(FONT_MONO.into());
    }

    Ok(())
}
