# The plan after the small version

The core stays one idea: your real windows, loose. Everything here makes the drop funnier, or makes the app nicer to live with. It must always be possible to ignore every option and just press the hotkey.

## Version 1.0

All of this is built.

| What | Why |
| --- | --- |
| **Gravity choices**: Earth, Moon, Jupiter, rubber, space, and the arrow keys to tilt which way is down | The same trick feels new again |
| **Things to do to the pile**: shake, explosion, black hole at the mouse | Something to do after the first throw |
| **Sounds**: thuds that match how hard and how big the hit is, with an off switch | A pile without a thud feels weightless |
| **Throwing between monitors** | The first thing anyone with two monitors tries |
| **Windows opened while loose fall in too** | Otherwise they float there |
| **A smooth way home** | Windows fly back instead of jumping |
| **Settings in the icon's menu**: hotkey, gravity, sounds, how to grab, start with Windows, apps that never fall | Nobody should have to edit a file |
| **Grab by the title bar only**, as an option | Lets you keep using windows while they are in a pile |
| **Linux, on X11** | The only other system that lets an app move other apps' windows freely |

## After 1.0

- A signed app, so Windows stops warning about it.
- An icon and menu on Linux.
- One shared pile for monitors above each other.
- macOS, see below.

## Other platforms

| Platform | Answer |
| --- | --- |
| Linux on X11 | Yes, in 1.0 |
| Linux on Wayland | No. It doesn't let apps move each other's windows |
| macOS | Later. It is possible with the Accessibility permission, but it needs a Mac to build and try it on |

## Not doing

- Windows that turn or break. That needs pictures of windows instead of the real ones, and real windows are the point.
- Scores, accounts, updates in the background, anything online.
- Physics that runs all day. It is a thing you switch on for a minute.
