# How it works

The code has no comments. What it can't say for itself is here.

## One fall

1. `Fall::start` finds the windows, writes down where they are, shrinks them so they fit in a pile, and adds a body for each.
2. Every frame it reads the mouse, checks for windows that closed or changed size, moves the physics on, and moves the real windows.
3. Dropping the `Fall` value puts everything back.

## Files

| File | Job |
| --- | --- |
| `app.rs` | Hotkeys, the icon next to the clock, the main loop |
| `fall.rs` | One fall, from drop to put back |
| `physics.rs` | Falling, bouncing and piling. Knows nothing about Windows and runs in tests anywhere |
| `hand.rs` | Grabbing windows with the mouse |
| `desktop.rs` | Finding, shrinking, moving and restoring real windows |

## Putting windows back

- Places are written to `%LOCALAPPDATA%\Window Gravity\before.txt` before anything moves. If the app is killed, the next start puts the windows back from that file. A crash does it straight away.
- Moves are asynchronous, so the app checks that every window arrived and asks again every 300 ms, for 1.5 seconds at most.
- A window that is still on its way after that keeps its line in `before.txt`. If you drop again within 10 seconds, that line counts as its place, not wherever it happens to be. So pressing the hotkey quickly can't lose a place.
- The front-to-back order is set after all windows arrived, and checked until it holds. Slow apps would otherwise end up in front.
- Window handles get reused, so a window only goes back if it still belongs to the same process.
- If the saved spot is no longer on any screen, the window goes to the nearest monitor.
- If a monitor is added, removed or changes size while windows are loose, everything goes back at once.
- A window that closed to the tray gets its place back without being shown. A minimized one stays minimized.
- A snapped window goes back to the same place and size, but Windows no longer treats it as snapped.

## The hotkey

- It is Win+Shift+G because Ctrl+Alt is the same as AltGr, which several European keyboards need for typing.
- Esc only ever puts things back. Hotkeys pressed while windows are on their way back are ignored, so pressing Esc twice can't drop them again.

## Physics

- Real windows can't turn. One whose middle hangs past the edge it rests on slides off instead of tipping, which keeps piles from looking like shelves. If something blocks its way, it shoves the window below it out from under it. After 8 seconds the sliding stops, so a pile always comes to rest. A window that is truly jammed between others stays wedged.
- Windows shrink until together they cover half of the screen, otherwise there is no room for a pile. Some apps refuse to get that small. Once windows cover 70% of a screen, the next ones go to a new layer. Layers fall together but don't touch each other, so a pile never becomes a tower above the screen.
- For the first quarter of a second windows fly from where they were to the nearest free spot in their layer. The space above the screen counts as free, unless another monitor is there. Each one starts with a small kick so the drop isn't stiff.
- Each step is 1/240 of a second. When nothing moves for 0.4 seconds the physics sleeps until you grab something.

## Moving real windows

- Windows puts an invisible border around most windows. The physics uses the visible part, and the border is added back when moving.
- A slow app gets its next move once the last one arrived or 100 ms passed. A frozen one is only asked every 2 seconds.
- The mouse hook has its own thread because Windows makes the whole mouse wait for it. It only exists while windows are loose.
- The hook replaces normal dragging because that would trigger snapping to the screen edges.

## Tests

`cargo test` runs the physics anywhere. On Windows it also opens test windows, some slow and some maximized, drops them and checks that every place and the order come back. The Pictures workflow drops the made-up windows of `examples/demo-windows.rs` on a real Windows machine and saves screenshots to the `pictures` branch.

## Left alone on purpose

Full-screen games and videos, minimized windows, windows on other virtual desktops, frozen apps, the taskbar and the desktop. Apps running as administrator can't be moved, because Windows doesn't allow it.
