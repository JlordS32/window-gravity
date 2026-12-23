use super::desktop::{instance, wide};
use crate::effect::{self, Kind, SIZE};
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::{HWND, POINT, SIZE as Extent};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub struct Effect {
    window: HWND,
    canvas: HDC,
    picture: HBITMAP,
    pixels: *mut u32,
    shown: bool,
}

impl Effect {
    pub fn new() -> Self {
        let name = wide("Static");
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: SIZE as i32,
                biHeight: -(SIZE as i32),
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        let style = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let side = SIZE as i32;
        let mut pixels = null_mut();
        unsafe {
            let window = CreateWindowExW(
                style,
                name.as_ptr(),
                null(),
                WS_POPUP,
                0,
                0,
                side,
                side,
                null_mut(),
                null_mut(),
                instance(),
                null(),
            );
            let canvas = CreateCompatibleDC(null_mut());
            let picture = CreateDIBSection(canvas, &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
            SelectObject(canvas, picture);
            Self { window, canvas, picture, pixels: pixels.cast(), shown: false }
        }
    }

    pub fn show(&mut self, kind: Kind, time: f32, (x, y): (i32, i32)) {
        if self.pixels.is_null() || self.window.is_null() {
            return;
        }
        let side = SIZE as i32;
        let at = POINT { x: x - side / 2, y: y - side / 2 };
        let size = Extent { cx: side, cy: side };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            effect::draw(kind, time, std::slice::from_raw_parts_mut(self.pixels, SIZE * SIZE));
            let from = POINT { x: 0, y: 0 };
            UpdateLayeredWindow(self.window, null_mut(), &at, &size, self.canvas, &from, 0, &blend, ULW_ALPHA);
            if !self.shown {
                SetWindowPos(self.window, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                ShowWindow(self.window, SW_SHOWNOACTIVATE);
                self.shown = true;
            }
        }
    }

    pub fn hide(&mut self) {
        if self.shown {
            unsafe { ShowWindow(self.window, SW_HIDE) };
            self.shown = false;
        }
    }
}

impl Drop for Effect {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.window);
            DeleteDC(self.canvas);
            DeleteObject(self.picture);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::wait_for_frame;

    #[test]
    fn the_overlay_answers_other_apps_while_windows_fall() {
        let effect = Effect::new();
        let window = effect.window as isize;
        assert_ne!(window, 0);
        let asking = std::thread::spawn(move || {
            let mut answer = 0;
            unsafe { SendMessageTimeoutW(window as HWND, WM_NULL, 0, 0, SMTO_NORMAL, 2000, &mut answer) }
        });
        while !asking.is_finished() {
            wait_for_frame(true);
        }
        assert_ne!(asking.join().unwrap(), 0);
    }
}
