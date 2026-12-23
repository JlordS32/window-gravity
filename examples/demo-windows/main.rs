#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg_attr(windows, path = "windows.rs")]
#[cfg_attr(not(windows), path = "linux.rs")]
mod system;

type Colour = (u32, u32, u32);

struct Page {
    title: &'static str,
    lines: &'static [&'static str],
    paper: Colour,
    ink: Colour,
    accent: Colour,
    place: (i32, i32, i32, i32),
}

const fn rgb(red: u32, green: u32, blue: u32) -> Colour {
    (red, green, blue)
}

const INK: Colour = rgb(23, 21, 43);
const CREAM: Colour = rgb(255, 246, 229);
const TOMATO: Colour = rgb(255, 90, 78);
const SUN: Colour = rgb(255, 201, 60);
const SKY: Colour = rgb(76, 201, 240);
const VIOLET: Colour = rgb(123, 92, 255);

static PAGES: [Page; 7] = [
    Page {
        title: "budget_FINAL_v7.xlsx",
        lines: &["Bananas      12", "Regrets       3", "Naps          0", "Total      lots"],
        paper: CREAM,
        ink: INK,
        accent: TOMATO,
        place: (2, 4, 31, 40),
    },
    Page {
        title: "To do (urgent)",
        lines: &["1. Look busy", "2. Press Win+Shift+G", "3. Look less busy"],
        paper: SUN,
        ink: INK,
        accent: TOMATO,
        place: (36, 7, 27, 36),
    },
    Page {
        title: "totally_working.rs",
        lines: &["fn main() {", "    loop {", "        coffee();", "    }", "}"],
        paper: INK,
        ink: CREAM,
        accent: VIOLET,
        place: (2, 50, 28, 43),
    },
    Page {
        title: "Songs to fall to",
        lines: &["Free Fallin'", "Under Pressure", "Jump Around"],
        paper: VIOLET,
        ink: CREAM,
        accent: SUN,
        place: (67, 3, 30, 38),
    },
    Page {
        title: "Group chat",
        lines: &["did your screen just", "fall over?", "yes", "nice"],
        paper: SKY,
        ink: INK,
        accent: SUN,
        place: (75, 49, 23, 45),
    },
    Page {
        title: "Meeting in 1 minute",
        lines: &["Join now", "Pretend it froze"],
        paper: TOMATO,
        ink: INK,
        accent: CREAM,
        place: (27, 49, 23, 40),
    },
    Page {
        title: "Weather",
        lines: &["Cloudy with a chance", "of windows"],
        paper: rgb(190, 233, 250),
        ink: INK,
        accent: SKY,
        place: (51, 44, 23, 39),
    },
];

fn asked_for(word: &str) -> bool {
    std::env::args().any(|given| given == word)
}

fn chosen_pages() -> impl Iterator<Item = (usize, &'static Page)> {
    let only: Option<usize> = std::env::args().nth(1).and_then(|given| given.parse().ok());
    PAGES.iter().enumerate().filter(move |(index, _)| only.is_none_or(|only| only == *index))
}

fn main() {
    system::run();
}
