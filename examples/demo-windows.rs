#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod demo {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::Graphics::Gdi::*;
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::*;

    struct Page {
        title: &'static str,
        lines: &'static [&'static str],
        paper: COLORREF,
        ink: COLORREF,
        accent: COLORREF,
        place: (i32, i32, i32, i32),
    }

    const fn rgb(red: u32, green: u32, blue: u32) -> COLORREF {
        red | green << 8 | blue << 16
    }

    const PAGES: [Page; 7] = [
        Page {
            title: "Important spreadsheet",
            lines: &["Bananas      12", "Regrets       3", "Deadlines    47", "Total       lots"],
            paper: rgb(236, 250, 240),
            ink: rgb(20, 83, 45),
            accent: rgb(34, 160, 90),
            place: (4, 5, 46, 52),
        },
        Page {
            title: "Notes",
            lines: &["1. Look busy", "2. Press Win+Shift+G", "3. Look less busy"],
            paper: rgb(255, 246, 205),
            ink: rgb(92, 64, 10),
            accent: rgb(245, 180, 30),
            place: (40, 10, 30, 42),
        },
        Page {
            title: "Totally working code",
            lines: &["fn main() {", "    loop {", "        coffee();", "    }", "}"],
            paper: rgb(24, 28, 46),
            ink: rgb(150, 220, 255),
            accent: rgb(110, 90, 250),
            place: (22, 26, 44, 50),
        },
        Page {
            title: "Music",
            lines: &["Free Fallin'", "Under Pressure", "Jump Around"],
            paper: rgb(52, 20, 60),
            ink: rgb(255, 200, 240),
            accent: rgb(255, 80, 160),
            place: (62, 6, 30, 36),
        },
        Page {
            title: "Chat",
            lines: &["did your screen just", "fall over?", "yes", "nice"],
            paper: rgb(228, 240, 255),
            ink: rgb(20, 50, 110),
            accent: rgb(60, 130, 250),
            place: (60, 34, 32, 46),
        },
        Page {
            title: "Meeting in 5 minutes",
            lines: &["Join now", "Pretend it froze"],
            paper: rgb(255, 232, 226),
            ink: rgb(120, 30, 20),
            accent: rgb(255, 100, 80),
            place: (10, 52, 34, 32),
        },
        Page {
            title: "Weather",
            lines: &["Cloudy with a chance", "of windows"],
            paper: rgb(214, 244, 250),
            ink: rgb(10, 80, 100),
            accent: rgb(30, 180, 210),
            place: (34, 58, 32, 30),
        },
    ];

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
            fill(canvas, area, page.paper);
            fill(canvas, RECT { right: area.right / 40 + 4, ..area }, page.accent);
            let size = (area.bottom / (page.lines.len() as i32 + 2)).min(area.right / 13).max(12);
            let font = CreateFontW(-size, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 5, 0, wide("Consolas").as_ptr());
            let old = SelectObject(canvas, font);
            SetBkMode(canvas, TRANSPARENT as i32);
            SetTextColor(canvas, page.ink);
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
                WM_MOVE if asked_for("slow") => std::thread::sleep(std::time::Duration::from_millis(120)),
                WM_CLOSE => PostQuitMessage(0),
                _ => return DefWindowProcW(window, message, wparam, lparam),
            }
        }
        0
    }

    fn asked_for(word: &str) -> bool {
        std::env::args().any(|given| given == word)
    }

    pub fn run() {
        let only: Option<usize> = std::env::args().nth(1).and_then(|given| given.parse().ok());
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
            for (index, page) in PAGES.iter().enumerate().filter(|(index, _)| only.is_none_or(|only| only == *index)) {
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
            let mut message = MSG::default();
            while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
                DispatchMessageW(&message);
            }
        }
    }
}

fn main() {
    #[cfg(windows)]
    demo::run();
}
