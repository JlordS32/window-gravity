use super::desktop::x;
use crate::effect::{self, Kind, SIZE};
use x11rb::connection::Connection;
use x11rb::protocol::shape::SK;
use x11rb::protocol::xfixes::ConnectionExt as _;
use x11rb::protocol::xproto::*;

pub struct Effect {
    window: Option<(Window, Gcontext)>,
    pixels: Vec<u32>,
    shown: bool,
}

impl Effect {
    pub fn new() -> Self {
        Self { window: open(), pixels: vec![0; SIZE * SIZE], shown: false }
    }

    pub fn show(&mut self, kind: Kind, time: f32, (left, top): (i32, i32)) {
        let Some((window, brush)) = self.window else { return };
        let connection = &x().connection;
        let half = SIZE as i32 / 2;
        let place = ConfigureWindowAux::new().x(left - half).y(top - half).stack_mode(StackMode::ABOVE);
        _ = connection.configure_window(window, &place);
        if !self.shown {
            _ = connection.map_window(window);
            self.shown = true;
        }
        effect::draw(kind, time, &mut self.pixels);
        let bytes: Vec<u8> = self.pixels.iter().flat_map(|pixel| pixel.to_le_bytes()).collect();
        let (side, format) = (SIZE as u16, ImageFormat::Z_PIXMAP);
        _ = connection.put_image(format, window, brush, side, side, 0, 0, 0, 32, &bytes);
        _ = connection.flush();
    }

    pub fn hide(&mut self) {
        if let (Some((window, _)), true) = (self.window, self.shown) {
            _ = x().connection.unmap_window(window);
            _ = x().connection.flush();
            self.shown = false;
        }
    }
}

impl Drop for Effect {
    fn drop(&mut self) {
        if let Some((window, _)) = self.window {
            _ = x().connection.destroy_window(window);
            _ = x().connection.flush();
        }
    }
}

fn open() -> Option<(Window, Gcontext)> {
    let screen = x();
    let connection = &screen.connection;
    let compositor = connection.get_selection_owner(screen.atoms._NET_WM_CM_S0).ok()?.reply().ok()?;
    if compositor.owner == x11rb::NONE {
        return None;
    }
    let roots = &connection.setup().roots;
    let depths = &roots.iter().find(|root| root.root == screen.root)?.allowed_depths;
    let see_through = depths.iter().find(|depth| depth.depth == 32)?;
    let visual = see_through.visuals.iter().find(|visual| visual.class == VisualClass::TRUE_COLOR)?.visual_id;
    let colours = connection.generate_id().ok()?;
    connection.create_colormap(ColormapAlloc::NONE, colours, screen.root, visual).ok()?;
    let window = connection.generate_id().ok()?;
    let look = CreateWindowAux::new().override_redirect(1).border_pixel(0).background_pixel(0).colormap(colours);
    let (side, kind) = (SIZE as u16, WindowClass::INPUT_OUTPUT);
    connection.create_window(32, window, screen.root, 0, 0, side, side, 0, kind, visual, &look).ok()?;
    connection.xfixes_query_version(5, 0).ok()?.reply().ok()?;
    let nothing = connection.generate_id().ok()?;
    connection.xfixes_create_region(nothing, &[]).ok()?;
    connection.xfixes_set_window_shape_region(window, SK::INPUT, 0, 0, nothing).ok()?;
    let brush = connection.generate_id().ok()?;
    connection.create_gc(brush, window, &CreateGCAux::new()).ok()?;
    Some((window, brush))
}
