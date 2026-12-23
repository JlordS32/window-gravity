# How it works

The code has no comments. What it can't say for itself is here.

## One fall

1. `Fall::start` finds the windows, writes down where they are, shrinks them so they fit in a pile, and adds a body for each.
2. Every frame it reads the mouse, checks for windows that opened, closed or changed size, moves the physics on, and moves the real windows.
3. `fly_home` glides everything back. Dropping the `Fall` value restores the exact places, whatever ended the fall.

## Files

| File | Job |
| --- | --- |
| `play.rs` | The main loop. Everything the user asks for arrives here as an `Order` |
| `fall.rs` | One fall, from drop to put back |
| `physics.rs` | Falling, bouncing and piling. Knows nothing about real windows and runs in tests anywhere |
| `home.rs` | Remembering places, putting windows back, and how small windows get |
| `settings.rs` | The settings file and hotkey names |
| `sound.rs` | Makes the thuds and booms from scratch. There are no sound files |
| `effect.rs` | Draws the explosion and the black hole |
| `windows/`, `linux/` | Everything that talks to the system. Both offer the same functions, and `main.rs` picks one as `system` |
| `examples/demo-windows/` | Made-up windows for tests and screenshots. The words `slow`, `busy` and `maximized` make them behave that way |

## Putting windows back

This is the one thing that must never fail.

- Places are written to `before.txt` before anything moves, in `%LOCALAPPDATA%\Window Gravity` or `~/.local/state/window-gravity`. If the app is killed, the next start puts the windows back from that file. A crash does it straight away.
- Moves are asynchronous, so the app checks that every window arrived and asks again every 300 ms, for 1.5 seconds at most.
- A window only counts as back if its app answers a message too. A busy app looks like it is home simply because it hasn't done its first move yet.
- A window that is still on its way after that keeps its line in `before.txt`. If you drop again within 10 seconds, that line counts as its place, not wherever it happens to be. So pressing the hotkey quickly can't lose a place.
- The app puts windows back from what it remembers itself. The file is only for the next start after a crash or a kill.
- Positions may be 2 pixels off, because old apps on scaled screens round their sizes.
- The front-to-back order is set after all windows arrived, and checked until it holds. Slow apps would otherwise end up in front. Each window goes directly behind the one before it, because Windows doesn't always let a background app raise a window.
- Window handles get reused, so a window only goes back if it still belongs to the same process.
- If the saved spot is no longer on any screen, the window goes to the nearest one.
- If a monitor is added, removed or changes size while windows are loose, everything goes back at once.
- A maximized window goes back to the monitor it was on, even if its normal size belongs to another one.
- A window that closed to the tray gets its place back without being shown. A minimized one stays minimized.
- A snapped window goes back to the same place and size, but Windows no longer treats it as snapped.

## Physics

- Real windows can't turn. One whose middle hangs past the edge it rests on slides off instead of tipping, which keeps piles from looking like shelves. If something blocks its way, it shoves the window below it out from under it. If it is truly jammed for 0.9 seconds, it moves to a free layer and falls from there.
- Windows shrink until together they cover half of the screen, otherwise there is no room for a pile. Some apps refuse to get that small. Once windows cover 70% of a screen, the next ones go to a new layer. Layers fall together but don't touch each other, so a drop never becomes a tower above the screen.
- For the first quarter of a second windows fly from where they were to the nearest free spot in their layer. The space above the screen counts as free, unless another monitor is there. Each one starts with a small kick so the drop isn't stiff.
- Monitors side by side are one space. A window can cross if it is above the other monitor's floor. Where floors differ, the lower monitor has a step. Monitors above or below each other are separate, or everything would end up on the lowest one.
- The top is open only while gravity points down.
- Each step is 1/240 of a second. When nothing moves for 0.4 seconds the physics sleeps until something happens. Sliding stops 8 seconds after the last touch, so a pile always comes to rest. A resting pile is checked less often, to save power.

## Keys and mouse

- Only one copy runs at a time. A second one says so and leaves, before it touches anything.
- The hotkey is Win+Shift+G because Ctrl+Alt is the same as AltGr, which several European keyboards need for typing.
- Esc only ever puts things back. Orders that arrive while windows are on their way back are ignored, so pressing Esc twice can't drop them again.
- Esc, Space and the arrow keys are only taken while windows are loose. With "Grab by the title bar only" on, only Esc is, so you can type. The app you are using then also keeps the focus when everything goes back.
- The mouse is watched only while windows are loose. On Windows the hook has its own thread, because Windows makes the whole mouse wait for it. It replaces normal dragging, which would trigger snapping to the screen edges.
- Right and middle clicks work on loose windows and on the empty desktop. The taskbar always works normally.

## Moving real windows

- Windows puts an invisible border around most windows. The physics uses the visible part, and the border is added back when moving.
- A slow app gets its next move once the last one arrived or 100 ms passed. A frozen one is only asked every 2 seconds.
- On Windows, the menu, hotkeys and icon live on their own thread, so an open menu doesn't freeze the pile.
- A window that opens while others are loose falls in once it has been there for two checks, half a second apart. Apps often move their own window while opening.

## Linux

- It needs X11 and a window manager that follows the usual rules (EWMH). Wayland doesn't let apps move each other's windows. In a Wayland session only apps that run through XWayland fall.
- X11 can't say what size a maximized window had before. It goes back to maximized, but un-maximizing it later gives a size the app chose.
- Explosions and black holes are only drawn if a compositor runs. They work either way.
- Sound goes through `pacat` or `aplay`, whichever is there.
- Window managers place old apps with an X11 border, such as xterm, 1 pixel off. The app sees that and asks again with the difference taken off.
- There is no icon or menu. Settings are in `~/.config/window-gravity/settings.txt`, read at the start.

## Left alone on purpose

Full-screen games and videos, minimized windows, windows parked off the screen, windows on other virtual desktops, frozen apps, the taskbar and the desktop. Apps running as administrator can't be moved, because Windows doesn't allow it.

## Tests

`cargo test` runs everything that needs no screen. On Windows it also opens test windows, some slow, some busy and some maximized, drops them and checks that every place and the order come back. On Linux those need `cargo build --examples` and `cargo test -- --include-ignored`.

The Build workflow does all of that on real Windows and Linux machines. The Pictures workflow plays with the made-up windows on Windows and saves screenshots to the `pictures` branch.

## Releasing

Raise the version in `Cargo.toml`, update `docs/release-notes.md`, and push a tag like `v1.0.0`. The Release workflow tests, builds and publishes both downloads.
