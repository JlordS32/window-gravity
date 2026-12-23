use crate::{Colour, PAGES, Page, asked_for, chosen_pages};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const fn colour((red, green, blue): Colour) -> COLORREF {
    red | green << 8 | blue << 16
}

static OPEN: AtomicBool = AtomicBool::new(false);
static MOVED: AtomicBool = AtomicBool::new(false);

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn fill(canvas: HDC, area: RECT, colour: COLORREF) {
    unsafe {
        let brush = CreateSolidBrush(colour);
        FillRect(canvas, &area, brush);
        DeleteObject(brush);
    }
}

fn paint(window: HWND, page: &Page) {
    unsafe {
        let mut details = PAINTSTRUCT::default();
        let canvas = BeginPaint(window, &mut details);
        let mut area = RECT::default();
        GetClientRect(window, &mut area);
        fill(canvas, area, colour(page.paper));
        fill(canvas, RECT { right: area.right / 40 + 4, ..area }, colour(page.accent));
        let size = (area.bottom / (page.lines.len() as i32 + 2)).min(area.right / 13).max(12);
        let font = CreateFontW(-size, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, wide("Consolas").as_ptr());
        let old = SelectObject(canvas, font);
        SetBkMode(canvas, TRANSPARENT as i32);
        SetTextColor(canvas, colour(page.ink));
        for (row, line) in page.lines.iter().enumerate() {
            let text = wide(line);
            let top = size / 2 + row as i32 * size * 5 / 4;
            TextOutW(canvas, area.right / 40 + 4 + size / 2, top, text.as_ptr(), text.len() as i32 - 1);
        }
        SelectObject(canvas, old);
        DeleteObject(font);
        EndPaint(window, &details);
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => paint(window, &PAGES[GetWindowLongPtrW(window, GWLP_USERDATA) as usize]),
            WM_ERASEBKGND => return 1,
            WM_MOVE if asked_for("slow") => std::thread::sleep(Duration::from_millis(120)),
            WM_WINDOWPOSCHANGING if OPEN.load(Relaxed) && asked_for("busy") => {
                let first = !MOVED.swap(true, Relaxed);
                std::thread::sleep(Duration::from_millis(if first { 1500 } else { 300 }));
                return DefWindowProcW(window, message, wparam, lparam);
            }
            WM_CLOSE => PostQuitMessage(0),
            _ => return DefWindowProcW(window, message, wparam, lparam),
        }
    }
    0
}

pub fn run() {
    unsafe {
        let instance = GetModuleHandleW(null());
        let name = wide("WindowGravityDemo");
        RegisterClassW(&WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(on_message),
            hInstance: instance,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            lpszClassName: name.as_ptr(),
            ..Default::default()
        });
        let (width, height) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        for (index, page) in chosen_pages() {
            let (left, top, across, down) = page.place;
            let window = CreateWindowExW(
                0,
                name.as_ptr(),
                wide(page.title).as_ptr(),
                WS_OVERLAPPEDWINDOW,
                width * left / 100,
                height * top / 100,
                width * across / 100,
                height * down / 100,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            SetWindowLongPtrW(window, GWLP_USERDATA, index as isize);
            ShowWindow(window, if asked_for("maximized") { SW_MAXIMIZE } else { SW_SHOWNOACTIVATE });
        }
        OPEN.store(true, Relaxed);
        let mut message = MSG::default();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    }
}
