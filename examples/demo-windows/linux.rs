use crate::{Colour, PAGES, asked_for, chosen_pages};
use std::error::Error;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::*;
use x11rb::wrapper::ConnectionExt as _;

const fn colour((red, green, blue): Colour) -> u32 {
    red << 16 | green << 8 | blue
}

fn open() -> Result<(), Box<dyn Error>> {
    let (connection, number) = x11rb::connect(None)?;
    let screen = &connection.setup().roots[number];
    let atom = |name: &str| Ok::<Atom, Box<dyn Error>>(connection.intern_atom(false, name.as_bytes())?.reply()?.atom);
    let (protocols, close) = (atom("WM_PROTOCOLS")?, atom("WM_DELETE_WINDOW")?);
    let font = connection.generate_id()?;
    connection.open_font(font, b"fixed")?;
    let brush = connection.generate_id()?;
    connection.create_gc(brush, screen.root, &CreateGCAux::new().font(font))?;
    let part = |whole: u16, percent: i32| whole as i32 * percent / 100;
    let mut windows = Vec::new();
    for (index, page) in chosen_pages() {
        let window = connection.generate_id()?;
        let (left, top, across, down) = page.place;
        let (wide, tall) = (screen.width_in_pixels, screen.height_in_pixels);
        let (x, y) = (part(wide, left) as i16, part(tall, top) as i16);
        let (width, height) = (part(wide, across) as u16, part(tall, down) as u16);
        let look = CreateWindowAux::new()
            .background_pixel(colour(page.paper))
            .event_mask(EventMask::EXPOSURE | EventMask::STRUCTURE_NOTIFY);
        let (depth, kind) = (screen.root_depth, WindowClass::INPUT_OUTPUT);
        connection.create_window(depth, window, screen.root, x, y, width, height, 0, kind, 0, &look)?;
        let text = AtomEnum::STRING;
        connection.change_property8(PropMode::REPLACE, window, AtomEnum::WM_NAME, text, page.title.as_bytes())?;
        connection.change_property32(PropMode::REPLACE, window, protocols, AtomEnum::ATOM, &[close])?;
        let process = [std::process::id()];
        connection.change_property32(PropMode::REPLACE, window, atom("_NET_WM_PID")?, AtomEnum::CARDINAL, &process)?;
        let at = [1, 0, 0, 0, 0, 0].into_iter().chain([0; 12]).collect::<Vec<u32>>();
        connection.change_property32(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_NORMAL_HINTS,
            AtomEnum::WM_SIZE_HINTS,
            &at,
        )?;
        if asked_for("maximized") {
            let both = [atom("_NET_WM_STATE_MAXIMIZED_HORZ")?, atom("_NET_WM_STATE_MAXIMIZED_VERT")?];
            connection.change_property32(PropMode::REPLACE, window, atom("_NET_WM_STATE")?, AtomEnum::ATOM, &both)?;
        }
        connection.map_window(window)?;
        windows.push((window, index));
    }
    connection.flush()?;
    loop {
        match connection.wait_for_event()? {
            Event::Expose(expose) => {
                let Some(&(window, index)) = windows.iter().find(|(window, _)| *window == expose.window) else {
                    continue;
                };
                let page = &PAGES[index];
                connection.change_gc(brush, &ChangeGCAux::new().foreground(colour(page.accent)))?;
                let stripe = Rectangle { x: 0, y: 0, width: 14, height: 4000 };
                connection.poly_fill_rectangle(window, brush, &[stripe])?;
                let ink = ChangeGCAux::new().foreground(colour(page.ink)).background(colour(page.paper));
                connection.change_gc(brush, &ink)?;
                for (row, line) in page.lines.iter().enumerate() {
                    connection.image_text8(window, brush, 30, 30 + row as i16 * 22, line.as_bytes())?;
                }
                connection.flush()?;
            }
            Event::ConfigureNotify(_) if asked_for("slow") => {
                std::thread::sleep(std::time::Duration::from_millis(120));
            }
            Event::ClientMessage(message) if message.data.as_data32()[0] == close => return Ok(()),
            _ => {}
        }
    }
}

pub fn run() {
    if let Err(problem) = open() {
        eprintln!("{problem}");
    }
}
