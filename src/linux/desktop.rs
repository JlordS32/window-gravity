use crate::home::{Place, Rect};
use crate::settings;
use std::sync::OnceLock;
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;

x11rb::atom_manager! {
    pub Atoms: AtomsCookie {
        _NET_ACTIVE_WINDOW,
        _NET_CLIENT_LIST_STACKING,
        _NET_CURRENT_DESKTOP,
        _NET_FRAME_EXTENTS,
        _GTK_FRAME_EXTENTS,
        _NET_MOVERESIZE_WINDOW,
        _NET_RESTACK_WINDOW,
        _NET_WM_CM_S0,
        _NET_WM_DESKTOP,
        _NET_WM_PID,
        _NET_WM_STATE,
        _NET_WM_STATE_FULLSCREEN,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_MAXIMIZED_HORZ,
        _NET_WM_STATE_MAXIMIZED_VERT,
        _NET_WM_STATE_SKIP_TASKBAR,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DESKTOP,
        _NET_WM_WINDOW_TYPE_DOCK,
        _NET_WORKAREA,
        _WINDOW_GRAVITY_IS_RUNNING,
        WM_NORMAL_HINTS,
    }
}

const EVERY_DESKTOP: u32 = u32::MAX;
const STATIC_GRAVITY: u32 = 10;
const FROM_A_PAGER: u32 = 2;
const GONE: u32 = u32::MAX;

pub struct X {
    pub connection: RustConnection,
    pub root: Window,
    pub atoms: Atoms,
}

pub fn connect() -> Option<&'static X> {
    static SHARED: OnceLock<Option<X>> = OnceLock::new();
    SHARED
        .get_or_init(|| {
            let (connection, screen) = x11rb::connect(None).ok()?;
            let root = connection.setup().roots.get(screen)?.root;
            let atoms = Atoms::new(&connection).ok()?.reply().ok()?;
            Some(X { connection, root, atoms })
        })
        .as_ref()
}

pub fn x() -> &'static X {
    connect().expect("there is no X11 screen")
}

fn numbers(window: Window, property: Atom) -> Option<Vec<u32>> {
    let reply = x().connection.get_property(false, window, property, AtomEnum::ANY, 0, 4096).ok()?.reply().ok()?;
    Some(reply.value32().map(Iterator::collect).unwrap_or_default())
}

fn number(window: Window, property: Atom) -> Option<u32> {
    numbers(window, property)?.first().copied()
}

fn ask(window: Window, kind: Atom, data: [u32; 5]) -> bool {
    let X { connection, root, .. } = x();
    let event = ClientMessageEvent::new(32, window, kind, data);
    let mask = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
    connection.send_event(false, *root, mask, event).is_ok() && connection.flush().is_ok()
}

pub fn process_of(window: isize) -> u32 {
    numbers(window as Window, x().atoms._NET_WM_PID).map_or(GONE, |ids| ids.first().copied().unwrap_or(0))
}

pub fn app_name(process: u32) -> Option<String> {
    let name = std::fs::read_to_string(format!("/proc/{process}/comm")).ok()?;
    Some(name.trim().to_lowercase())
}

pub fn is_wanted(process: u32) -> bool {
    let never = settings::get().never;
    never.is_empty() || app_name(process).is_none_or(|name| !never.contains(&name))
}

fn states(window: isize) -> Vec<u32> {
    numbers(window as Window, x().atoms._NET_WM_STATE).unwrap_or_default()
}

fn is_maximized(window: isize) -> bool {
    let states = states(window);
    let atoms = x().atoms;
    states.contains(&atoms._NET_WM_STATE_MAXIMIZED_HORZ) && states.contains(&atoms._NET_WM_STATE_MAXIMIZED_VERT)
}

pub fn is_there(window: isize) -> bool {
    let shown = x().connection.get_window_attributes(window as Window).ok().and_then(|cookie| cookie.reply().ok());
    shown.is_some_and(|shown| shown.map_state == MapState::VIEWABLE)
        && !states(window).contains(&x().atoms._NET_WM_STATE_HIDDEN)
}

pub fn is_frozen(_: isize) -> bool {
    false
}

pub fn has_answered(_: isize) -> bool {
    true
}

pub fn can_resize(window: isize) -> bool {
    let hints = numbers(window as Window, x().atoms.WM_NORMAL_HINTS).unwrap_or_default();
    let has_both = hints.first().is_some_and(|flags| flags & 0b11_0000 == 0b11_0000);
    !(has_both && hints.len() > 8 && hints[5..7] == hints[7..9])
}

pub fn rect_of(window: isize) -> Option<Rect> {
    let X { connection, root, .. } = x();
    let shape = connection.get_geometry(window as Window).ok()?.reply().ok()?;
    let at = connection.translate_coordinates(window as Window, *root, 0, 0).ok()?.reply().ok()?;
    let (left, top) = (at.dst_x as i32, at.dst_y as i32);
    Some(Rect { left, top, right: left + shape.width as i32, bottom: top + shape.height as i32 })
}

pub fn visible_rect_of(window: isize) -> Option<Rect> {
    let inside = rect_of(window)?;
    let edges = |property| {
        let edges = numbers(window as Window, property).filter(|edges| edges.len() == 4)?;
        Some([edges[0] as i32, edges[1] as i32, edges[2] as i32, edges[3] as i32])
    };
    let [left, right, top, bottom] = match edges(x().atoms._GTK_FRAME_EXTENTS) {
        Some(shadow) => shadow.map(|edge| -edge),
        None => edges(x().atoms._NET_FRAME_EXTENTS).unwrap_or_default(),
    };
    Some(Rect {
        left: inside.left - left,
        top: inside.top - top,
        right: inside.right + right,
        bottom: inside.bottom + bottom,
    })
}

pub fn screens() -> Vec<(Rect, Rect)> {
    let X { connection, root, atoms } = x();
    let desktop = number(*root, atoms._NET_CURRENT_DESKTOP).unwrap_or(0) as usize;
    let areas = numbers(*root, atoms._NET_WORKAREA).unwrap_or_default();
    let area = areas.chunks_exact(4).nth(desktop).or_else(|| areas.chunks_exact(4).next());
    let monitors = connection.randr_get_monitors(*root, true).ok().and_then(|cookie| cookie.reply().ok());
    monitors
        .map(|reply| reply.monitors)
        .unwrap_or_default()
        .into_iter()
        .map(|monitor| {
            let (left, top) = (monitor.x as i32, monitor.y as i32);
            let whole = Rect { left, top, right: left + monitor.width as i32, bottom: top + monitor.height as i32 };
            let work = area.map_or(whole, |area| {
                let [left, top, width, height] = [area[0] as i32, area[1] as i32, area[2] as i32, area[3] as i32];
                Rect {
                    left: whole.left.max(left),
                    top: whole.top.max(top),
                    right: whole.right.min(left + width),
                    bottom: whole.bottom.min(top + height),
                }
            });
            (whole, if work.width() > 0 && work.height() > 0 { work } else { whole })
        })
        .collect()
}

pub fn every_window() -> Vec<isize> {
    let list = numbers(x().root, x().atoms._NET_CLIENT_LIST_STACKING).unwrap_or_default();
    list.into_iter().rev().map(|window| window as isize).collect()
}

pub fn find_windows(wanted: &dyn Fn(u32) -> bool) -> Vec<Place> {
    let desktop = number(x().root, x().atoms._NET_CURRENT_DESKTOP);
    every_window()
        .into_iter()
        .filter(|&window| can_fall(window, desktop) && wanted(process_of(window)))
        .filter_map(place_of)
        .collect()
}

pub fn has_kind(window: isize, kind: Atom) -> bool {
    numbers(window as Window, x().atoms._NET_WM_WINDOW_TYPE).is_some_and(|kinds| kinds.contains(&kind))
}

fn can_fall(window: isize, desktop: Option<u32>) -> bool {
    let atoms = x().atoms;
    let states = states(window);
    let on_desktop = number(window as Window, atoms._NET_WM_DESKTOP);
    let here = on_desktop.is_none() || on_desktop == desktop || on_desktop == Some(EVERY_DESKTOP);
    here && is_there(window)
        && !states.contains(&atoms._NET_WM_STATE_FULLSCREEN)
        && !states.contains(&atoms._NET_WM_STATE_SKIP_TASKBAR)
        && !has_kind(window, atoms._NET_WM_WINDOW_TYPE_DOCK)
        && !has_kind(window, atoms._NET_WM_WINDOW_TYPE_DESKTOP)
}

fn place_of(window: isize) -> Option<Place> {
    let rect = rect_of(window)?;
    let maximized = is_maximized(window);
    let (width, height) = (rect.width() * 3 / 5, rect.height() * 3 / 5);
    let (left, top) = (rect.left + width / 3, rect.top + height / 3);
    let smaller = Rect { left, top, right: left + width, bottom: top + height };
    Some(Place { window, process: process_of(window), maximized, rect, normal: if maximized { smaller } else { rect } })
}

fn maximize(window: isize, on: bool) {
    let atoms = x().atoms;
    let (across, down) = (atoms._NET_WM_STATE_MAXIMIZED_HORZ, atoms._NET_WM_STATE_MAXIMIZED_VERT);
    ask(window as Window, atoms._NET_WM_STATE, [on as u32, across, down, FROM_A_PAGER, 0]);
}

fn move_to(window: isize, to: Rect, parts: u32) -> bool {
    let flags = STATIC_GRAVITY | parts << 8 | FROM_A_PAGER << 12;
    let data = [flags, to.left as u32, to.top as u32, to.width() as u32, to.height() as u32];
    ask(window as Window, x().atoms._NET_MOVERESIZE_WINDOW, data)
}

pub fn set_loose(place: &Place, size: Rect) -> bool {
    if place.maximized {
        maximize(place.window, false);
    }
    move_to(place.window, size, 0b1111)
}

pub fn send_home(place: &Place) {
    if is_maximized(place.window) && !place.maximized {
        maximize(place.window, false);
    }
    if place.maximized {
        let screens = screens();
        let own = screens.iter().find(|(whole, _)| whole.contains(place.rect.middle()));
        move_to(place.window, own.map_or(place.normal, |&(_, work)| place.normal.moved_into(work)), 0b1111);
        maximize(place.window, true);
    } else {
        let home = place.home();
        let missed = rect_of(place.window).filter(|now| now.is_near(&home));
        let (x, y) = missed.map_or((0, 0), |now| (now.left - home.left, now.top - home.top));
        move_to(place.window, home.moved_by(-x, -y), 0b1111);
    }
}

pub fn is_home(place: &Place) -> bool {
    let Some(rect) = rect_of(place.window) else { return true };
    if place.maximized {
        is_maximized(place.window) && screens().iter().any(|(whole, _)| whole.contains(rect.middle()))
    } else {
        let home = place.home();
        !is_maximized(place.window) && rect.is_near(&home) && (rect.left, rect.top) == (home.left, home.top)
    }
}

pub fn slide(window: isize, x: i32, y: i32) {
    move_to(window, Rect { left: x, top: y, right: x + 1, bottom: y + 1 }, 0b0011);
}

pub fn raise(window: isize) {
    ask(window as Window, x().atoms._NET_RESTACK_WINDOW, [FROM_A_PAGER, 0, u32::from(StackMode::ABOVE), 0, 0]);
}

pub fn stack(front_to_back: &[isize]) {
    front_to_back.iter().rev().for_each(|&window| raise(window));
}

pub fn focused() -> isize {
    number(x().root, x().atoms._NET_ACTIVE_WINDOW).unwrap_or(0) as isize
}

pub fn focus(window: isize) {
    if window != 0 {
        ask(window as Window, x().atoms._NET_ACTIVE_WINDOW, [FROM_A_PAGER, 0, 0, 0, 0]);
    }
}
