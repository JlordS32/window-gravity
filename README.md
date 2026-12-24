<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/logo-dark.svg">
    <img src="assets/logo.svg" alt="Window Gravity" width="640">
  </picture>
</p>

<h3 align="center">Press a hotkey. Your open windows fall down.</h3>

<p align="center">
  A free, open source desktop physics toy for Windows and Linux.<br>
  Like Google Gravity, but for your real windows. They fall, bounce and pile up.<br>
  Throw them, blow them up, or open a black hole. Press <b>Esc</b> and everything goes back.
</p>

<p align="center">
  <a href="https://github.com/JlordS32/window-gravity/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/JlordS32/window-gravity?style=for-the-badge&color=ff5a4e&labelColor=17152b"></a>
  <a href="https://github.com/JlordS32/window-gravity/actions/workflows/build.yml"><img alt="Build" src="https://img.shields.io/github/actions/workflow/status/JlordS32/window-gravity/build.yml?branch=main&style=for-the-badge&labelColor=17152b"></a>
  <img alt="Windows 10 and 11, Linux X11" src="https://img.shields.io/badge/Windows_10%2F11-Linux_X11-4cc9f0?style=for-the-badge&labelColor=17152b">
  <img alt="Built with Rust" src="https://img.shields.io/badge/built_with-Rust-ffc93c?style=for-the-badge&labelColor=17152b">
  <a href="LICENSE"><img alt="MIT licence" src="https://img.shields.io/badge/licence-MIT-7b5cff?style=for-the-badge&labelColor=17152b"></a>
</p>

<p align="center">
  <a href="#install">Install</a> &nbsp;|&nbsp;
  <a href="#controls">Controls</a> &nbsp;|&nbsp;
  <a href="#gravity">Gravity</a> &nbsp;|&nbsp;
  <a href="#good-to-know">Good to know</a> &nbsp;|&nbsp;
  <a href="#linux">Linux</a>
</p>

<p align="center">
  <img src="docs/pictures/demo.gif" alt="Window Gravity on a desktop: open windows falling, exploding, being pulled into a black hole, being thrown and flying back" width="800">
</p>

## The good bits

<table>
  <tr>
    <td width="50%" align="center"><img src="docs/pictures/3-pile.png" alt="Desktop windows lying in a pile after falling"><br><b>Drop.</b> Everything lands in a heap.</td>
    <td width="50%" align="center"><img src="docs/pictures/4-explosion.png" alt="A cartoon explosion among the windows"><br><b>Boom.</b> Right-click for an explosion.</td>
  </tr>
  <tr>
    <td width="50%" align="center"><img src="docs/pictures/5-black-hole.png" alt="A black hole with a face pulling windows in"><br><b>Slurp.</b> Hold the middle button for a black hole.</td>
    <td width="50%" align="center"><img src="docs/pictures/7-throw.png" alt="A window flying through the air"><br><b>Yeet.</b> Grab a window and throw it.</td>
  </tr>
  <tr>
    <td width="50%" align="center"><img src="docs/pictures/6-tilted.png" alt="Windows piled against the left edge"><br><b>Tilt.</b> Arrow keys pick which way is down.</td>
    <td width="50%" align="center"><img src="docs/pictures/8-back.png" alt="All windows back in their places"><br><b>Phew.</b> Esc puts everything back.</td>
  </tr>
</table>

The windows in these pictures are made up.

## Install

1. Download `window-gravity-windows.zip` from [Releases](https://github.com/JlordS32/window-gravity/releases/latest) and unzip it.
2. Open `window-gravity.exe`. The app isn't signed, so Windows may show "Windows protected your PC". Choose **More info**, then **Run anyway**. PCs with Smart App Control turned on block unsigned apps, with no way to allow just one.
3. Press **Win+Shift+G** to drop your windows.
4. Grab any window, anywhere on it, and throw it.
5. Press **Win+Shift+G** or **Esc** to put everything back.

Its icon is next to the clock, possibly behind the **^** arrow. Click it for the menu.

## Controls

| Do this | To get this |
| --- | --- |
| **Win+Shift+G** | Drop your windows, or put them back |
| Drag a window | Move it or throw it |
| Right-click a loose window or the desktop | An explosion |
| Hold the middle button | A black hole |
| **Space** | Shake everything |
| Arrow keys | Tilt the screen |
| **Esc** | Put everything back |

Space, the arrow keys and Esc are only taken while your windows are loose.

## Gravity

Pick one in the icon's menu.

| Gravity | What it feels like |
| --- | --- |
| **Earth** | The normal one |
| **Moon** | Slow and floaty |
| **Jupiter** | Heavy. Things hit hard |
| **Rubber** | Very bouncy |
| **Space** | Nothing falls. Push things and watch them drift |

## More to play with

- **Sounds.** Thuds and booms, with an off switch.
- **Two monitors side by side.** Throw windows from one to the other.
- **New windows** that open while things are loose fall in too.
- **Your own hotkey.** Pick another one in the menu.
- **Never drop.** Pick apps that should stay put.
- **Grab by the title bar only.** You can keep using your windows while they are in a pile. Only Esc is taken as a key.
- **Start with Windows.** So it is ready when you are.

## Good to know

- Windows shrink while they are loose, so there is room for a pile. They get their size back.
- While they are loose, a left click on a window grabs it instead of using it.
- If the app ever gets killed midway, open it again and your windows go back.
- Minimized windows, full-screen games and videos stay where they are. So do apps running as administrator, because Windows doesn't let other apps move them.
- A snapped window goes back to the same place and size, but Windows no longer treats it as snapped.
- Monitors above or below each other each keep their own pile.
- It makes no network connections.
- To remove it, untick **Start with Windows**, choose **Quit** and delete the app. Its settings are in `%APPDATA%\Window Gravity`.

## Linux

Works on X11. Wayland doesn't let apps move each other's windows, so in a Wayland session only apps that run through XWayland fall.

1. Download `window-gravity-linux.tar.gz` from [Releases](https://github.com/JlordS32/window-gravity/releases/latest) and unpack it.
2. Run `./window-gravity` and press **Super+Shift+G** (Super is the Windows key).

- Your window manager needs to follow the usual rules (EWMH). Most do.
- There is no icon or menu. Press Ctrl+C in the terminal to quit.
- Explosions and black holes are only drawn if a compositor is running. They work either way.
- Sound needs `pacat` or `aplay`.
- A window that was maximized goes back to maximized, but un-maximizing it later gives a size the app chose.

Settings are in `~/.config/window-gravity/settings.txt` and are read at the start:

```
gravity = Moon
sounds = yes
title bar only = no
hotkey = Win+Shift+G
never drops = firefox
never drops = xterm
```

## How it works

The details are in [docs/how-it-works.md](docs/how-it-works.md).

## Star history

<a href="https://star-history.com/#JlordS32/window-gravity&Date">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://api.star-history.com/svg?repos=JlordS32/window-gravity&type=Date&theme=dark">
    <img alt="Star history of Window Gravity" src="https://api.star-history.com/svg?repos=JlordS32/window-gravity&type=Date">
  </picture>
</a>

## Licence

[MIT](LICENSE). Have fun, and mind your head.
