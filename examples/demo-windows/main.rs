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

static PAGES: [Page; 7] = [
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
