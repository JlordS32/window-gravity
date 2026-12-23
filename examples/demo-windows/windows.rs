use crate::{CREAM, Colour, INK, PAGES, Page, SKY, SUN, TOMATO, VIOLET, asked_for, chosen_pages};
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

fn block(canvas: HDC, (left, top, right, bottom): (i32, i32, i32, i32), round: i32, fill: Colour, edge: i32) {
    unsafe {
        let brush = CreateSolidBrush(colour(fill));
        let pen = CreatePen(PS_SOLID, edge, colour(if edge > 0 { INK } else { fill }));
        let old = (SelectObject(canvas, brush), SelectObject(canvas, pen));
        RoundRect(canvas, left, top, right, bottom, round, round);
        SelectObject(canvas, old.0);
        SelectObject(canvas, old.1);
        DeleteObject(brush);
        DeleteObject(pen);
    }
}

fn disc(canvas: HDC, (x, y): (i32, i32), radius: i32, fill: Colour, edge: i32) {
    let square = (x - radius, y - radius, x + radius + 1, y + radius + 1);
    block(canvas, square, radius * 2 + 2, fill, edge);
}

fn font(size: i32, face: &str) -> HFONT {
    unsafe { CreateFontW(-size, 0, 0, 0, 800, 0, 0, 0, 1, 0, 0, 5, 0, wide(face).as_ptr()) }
}

fn fitting(canvas: HDC, lines: &[&str], face: &str, (across, down): (i32, i32)) -> i32 {
    unsafe {
        let trial = font(100, face);
        let old = SelectObject(canvas, trial);
        let longest = lines.iter().map(|line| {
            let text = wide(line);
            let mut extent = Default::default();
            GetTextExtentPoint32W(canvas, text.as_ptr(), text.len() as i32 - 1, &mut extent);
            extent.cx
        });
        let longest = longest.max().unwrap_or(1).max(1);
        SelectObject(canvas, old);
        DeleteObject(trial);
        (across * 100 / longest).min(down * 4 / (5 * lines.len() as i32)).max(8)
    }
}

fn write(canvas: HDC, lines: &[&str], face: &str, size: i32, (left, top): (i32, i32), ink: Colour) {
    unsafe {
        let font = font(size, face);
        let old = SelectObject(canvas, font);
        SetBkMode(canvas, TRANSPARENT as i32);
        SetTextColor(canvas, colour(ink));
        for (row, line) in lines.iter().enumerate() {
            let text = wide(line);
            TextOutW(canvas, left, top + row as i32 * size * 5 / 4, text.as_ptr(), text.len() as i32 - 1);
        }
        SelectObject(canvas, old);
        DeleteObject(font);
    }
}

fn sheet(canvas: HDC, page: &Page, (wide, tall): (i32, i32), edge: i32) {
    let size = fitting(canvas, page.lines, "Consolas", (wide * 88 / 100, tall / 2));
    write(canvas, page.lines, "Consolas", size, (wide * 7 / 100, tall * 6 / 100), page.ink);
    let floor = tall * 93 / 100;
    for (index, (height, fill)) in [(13, SKY), (19, SUN), (9, VIOLET), (31, TOMATO)].into_iter().enumerate() {
        let left = wide * (10 + 21 * index as i32) / 100;
        block(canvas, (left, floor - tall * height / 100, left + wide * 14 / 100, floor), edge * 3, fill, edge);
    }
}

fn todo(canvas: HDC, page: &Page, (wide, tall): (i32, i32), edge: i32) {
    let size = fitting(canvas, page.lines, "Segoe UI", (wide * 70 / 100, tall * 58 / 100));
    let step = tall * 27 / 100;
    for (index, line) in page.lines.iter().enumerate() {
        let top = tall * 12 / 100 + index as i32 * step;
        let side = size * 9 / 10;
        let left = wide * 6 / 100;
        block(canvas, (left, top + size / 5, left + side, top + size / 5 + side), side / 3, CREAM, edge);
        if index != 2 {
            write(canvas, &["x"], "Segoe UI", size * 11 / 10, (left + side / 4, top - size / 12), TOMATO);
        }
        write(canvas, &[line], "Segoe UI", size, (left + side * 3 / 2, top), page.ink);
    }
}

fn code(canvas: HDC, page: &Page, (wide, tall): (i32, i32), edge: i32) {
    let size = fitting(canvas, page.lines, "Consolas", (wide * 70 / 100, tall * 86 / 100));
    for (index, line) in page.lines.iter().enumerate() {
        let ink = [SKY, SUN, TOMATO, SUN, SKY][index % 5];
        let at = (wide * 7 / 100, tall * 7 / 100 + index as i32 * size * 5 / 4);
        write(canvas, &[line], "Consolas", size, at, ink);
    }
    let (x, y, radius) = (wide * 80 / 100, tall * 74 / 100, (wide / 10).min(tall / 7));
    disc(canvas, (x, y), radius, TOMATO, edge);
    for side in [-1, 1] {
        disc(canvas, (x + side * radius * 2 / 5, y - radius / 5), radius / 3, CREAM, edge);
        disc(canvas, (x + side * radius * 2 / 5, y - radius / 7), radius / 7, INK, 0);
        disc(canvas, (x + side * radius / 2, y + radius / 2), radius / 7, INK, 0);
    }
}

fn music(canvas: HDC, page: &Page, (wide, tall): (i32, i32), edge: i32) {
    let size = fitting(canvas, page.lines, "Segoe UI", (wide * 86 / 100, tall * 46 / 100));
    write(canvas, page.lines, "Segoe UI", size, (wide * 7 / 100, tall * 6 / 100), page.ink);
    let floor = tall * 93 / 100;
    for (index, height) in [16, 28, 21, 36, 25, 12, 31, 19, 9].into_iter().enumerate() {
        let left = wide * (7 + 10 * index as i32) / 100;
        let fill = [SUN, SKY, TOMATO][index % 3];
        block(canvas, (left, floor - tall * height / 100, left + wide * 7 / 100, floor), edge * 3, fill, edge);
    }
}

fn chat(canvas: HDC, page: &Page, (wide, tall): (i32, i32), edge: i32) {
    let size = fitting(canvas, page.lines, "Segoe UI", (wide * 74 / 100, tall * 58 / 100));
    let mut top = tall * 6 / 100;
    for (lines, right, fill) in
        [(&page.lines[..2], false, CREAM), (&page.lines[2..3], true, SUN), (&page.lines[3..], false, CREAM)]
    {
        let across = if lines.len() > 1 { wide * 82 / 100 } else { wide * 36 / 100 };
        let high = lines.len() as i32 * size * 5 / 4 + size / 2;
        let left = if right { wide * 94 / 100 - across } else { wide * 6 / 100 };
        block(canvas, (left, top, left + across, top + high), size, fill, edge);
        write(canvas, lines, "Segoe UI", size, (left + size / 2, top + size / 4), page.ink);
        top += high + tall * 5 / 100;
    }
}

fn meeting(canvas: HDC, page: &Page, (wide, tall): (i32, i32), edge: i32) {
    let radius = (wide / 9).min(tall / 6);
    for side in [-1, 1] {
        let x = wide / 2 + side * radius * 11 / 10;
        disc(canvas, (x, tall * 23 / 100), radius, CREAM, edge);
        disc(canvas, (x - side * radius / 3, tall * 23 / 100 + radius / 3), radius / 3, INK, 0);
    }
    disc(canvas, (wide / 2, tall * 46 / 100), radius / 2, INK, 0);
    let button = (wide * 17 / 100, tall * 57 / 100, wide * 83 / 100, tall * 77 / 100);
    block(canvas, button, tall / 10, page.accent, edge);
    let size = fitting(canvas, &page.lines[..1], "Segoe UI", (wide / 2, tall * 17 / 100));
    write(
        canvas,
        &page.lines[..1],
        "Segoe UI",
        size,
        (centred(canvas, page.lines[0], size, wide), tall * 67 / 100 - size * 2 / 3),
        page.ink,
    );
    let size = fitting(canvas, &page.lines[1..], "Segoe UI", (wide * 80 / 100, tall * 15 / 100));
    write(
        canvas,
        &page.lines[1..],
        "Segoe UI",
        size,
        (centred(canvas, page.lines[1], size, wide), tall * 81 / 100),
        page.ink,
    );
}

fn centred(canvas: HDC, line: &str, size: i32, across: i32) -> i32 {
    unsafe {
        let font = font(size, "Segoe UI");
        let old = SelectObject(canvas, font);
        let text = wide(line);
        let mut extent = Default::default();
        GetTextExtentPoint32W(canvas, text.as_ptr(), text.len() as i32 - 1, &mut extent);
        SelectObject(canvas, old);
        DeleteObject(font);
        (across - extent.cx) / 2
    }
}

fn weather(canvas: HDC, page: &Page, (wide, tall): (i32, i32), edge: i32) {
    let size = fitting(canvas, page.lines, "Segoe UI", (wide * 88 / 100, tall * 28 / 100));
    write(canvas, page.lines, "Segoe UI", size, (wide * 6 / 100, tall * 5 / 100), page.ink);
    let unit = (wide / 24).min(tall / 16);
    let (x, y) = (wide * 40 / 100, tall * 57 / 100);
    disc(canvas, (x + unit * 5, y - unit * 2), unit * 3, SUN, edge);
    for (fill, line) in [(INK, edge * 2), (CREAM, 0)] {
        for (across, down, radius) in [(-3, 0, 2), (0, -1, 3), (3, 0, 2)] {
            disc(canvas, (x + across * unit, y + down * unit), radius * unit + line / 2, fill, 0);
        }
        let base = (x - unit * 5 - line / 2, y - line / 2, x + unit * 5 + line / 2, y + unit * 2 + line / 2);
        block(canvas, base, unit * 2 + line, fill, 0);
    }
    for (left, top, fill) in [(14, 73, TOMATO), (37, 82, VIOLET), (62, 75, SUN), (80, 83, TOMATO)] {
        let (left, top) = (wide * left / 100, tall * top / 100);
        block(canvas, (left, top, left + unit * 3, top + unit * 5 / 2), unit / 2, CREAM, edge);
        block(canvas, (left, top, left + unit * 3, top + unit), unit / 2, fill, edge);
    }
}

fn paint(window: HWND, index: usize) {
    unsafe {
        let page = &PAGES[index];
        let mut details = PAINTSTRUCT::default();
        let canvas = BeginPaint(window, &mut details);
        let mut area = RECT::default();
        GetClientRect(window, &mut area);
        let size = (area.right, area.bottom);
        block(canvas, (0, 0, size.0 + 1, size.1 + 1), 0, page.paper, 0);
        let edge = (size.0.min(size.1) / 90).max(2);
        let draw = [sheet, todo, code, music, chat, meeting, weather][index];
        draw(canvas, page, size, edge);
        EndPaint(window, &details);
    }
}

unsafe extern "system" fn on_message(window: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        match message {
            WM_PAINT => paint(window, GetWindowLongPtrW(window, GWLP_USERDATA) as usize),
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
