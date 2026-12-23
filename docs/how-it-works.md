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
- Window handles get reused, so a window only goes back if it still belongs to the same process.
- They are restored back to front, so the front window ends up in front again.
- A snapped window goes back to the same place and size, but Windows no longer treats it as snapped.

## Physics

- Real windows can't turn. One whose middle hangs past the edge it rests on slides off instead of tipping, which keeps piles from looking like shelves.
- A window starts at the nearest free spot, and the space above the screen counts as free. Extra windows rain in from the top.
- Windows shrink until together they cover half of the screen, otherwise there is no room for a pile.
- Each step is 1/240 of a second. When nothing moves for 0.4 seconds the physics sleeps until you grab something.

## Moving real windows

- Windows puts an invisible border around most windows. The physics uses the visible part, and the border is added back when moving.
- A slow app gets its next move only once the last one arrived, or after 100 ms, so moves never queue up. All moves are asynchronous, so a frozen app can't freeze this one.
- The mouse hook has its own thread because Windows makes the whole mouse wait for it. It only exists while windows are loose.
- The hook replaces normal dragging because that would trigger snapping to the screen edges.

## Left alone on purpose

Full-screen games and videos, minimized windows, windows on other virtual desktops, frozen apps, the taskbar and the desktop. Apps running as administrator can't be moved, because Windows doesn't allow it.
