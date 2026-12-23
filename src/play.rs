use crate::fall::Fall;
use crate::physics::Side;
use crate::system::{self, Ui};
use std::sync::mpsc::Receiver;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    Switch,
    PutBack,
    ScreensChanged,
    SettingsChanged,
    Shake,
    Tilt(Side),
    Quit,
}

pub fn run(orders: Receiver<Order>, ui: Ui) {
    let mut fall: Option<Fall> = None;
    loop {
        let order = if fall.is_some() { orders.try_recv().ok() } else { orders.recv().ok().or(Some(Order::Quit)) };
        match (order, &mut fall) {
            (Some(Order::Quit), _) => break,
            (Some(Order::Switch), None) => {
                fall = Fall::start(Box::new(system::is_wanted));
                match fall {
                    Some(_) => ui.loosened(true),
                    None => ui.tell("Nothing to drop", "There are no open windows that can fall."),
                }
            }
            (Some(Order::Switch | Order::PutBack), Some(loose)) => {
                loose.fly_home();
                fall = None;
            }
            (Some(Order::ScreensChanged), Some(_)) => fall = None,
            (Some(Order::SettingsChanged), Some(fall)) => fall.use_settings(),
            (Some(Order::Shake), Some(fall)) => fall.shake(),
            (Some(Order::Tilt(side)), Some(fall)) => fall.tilt(side),
            (Some(_), None) => {}
            (None, Some(loose)) => {
                loose.frame();
                system::wait_for_frame(loose.resting());
                continue;
            }
            (None, None) => break,
        }
        if fall.is_none() && order != Some(Order::SettingsChanged) {
            ui.loosened(false);
            if orders.try_iter().any(|waiting| waiting == Order::Quit) {
                break;
            }
        }
    }
    drop(fall);
    crate::home::forget();
}
