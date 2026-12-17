<div align="center">

<img src="assets/cursor-neutral.svg" alt="The autoscroll cursor: an up arrow, a dot and a down arrow" width="96" height="96">

# linux-autoscroll-rs

**Windows-like middle-click autoscroll for Linux on X11.**

Click the middle button, move the mouse, and the page scrolls.<br>
It works in any application and uses less than 1 MB of memory.

[![Release](https://img.shields.io/github/v/release/habibiahmada/linux-autoscroll-rs)](https://github.com/habibiahmada/linux-autoscroll-rs/releases/latest)
[![CI](https://github.com/habibiahmada/linux-autoscroll-rs/actions/workflows/ci.yml/badge.svg)](https://github.com/habibiahmada/linux-autoscroll-rs/actions/workflows/ci.yml)
[![License: GPL-3.0](https://img.shields.io/github/license/habibiahmada/linux-autoscroll-rs)](LICENSE)

[Install](#install) · [How to use it](#how-to-use-it) · [Settings](#settings) · [How it works](#how-it-works) · [Credits](#credits)

</div>

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/habibiahmada/linux-autoscroll-rs/main/install.sh | sh
```

You need an x86_64 computer and an X11 session. You do not need Rust or a copy of this repository.

The script:

1. downloads the program from the [latest release](https://github.com/habibiahmada/linux-autoscroll-rs/releases/latest), checks its SHA-256 sum and puts it in `~/.local/bin`;
2. starts it at every login;
3. [remaps the middle button](#remap-the-middle-button) of your mice, which asks for your `sudo` password.

Run the same command again to update. To remap the button yourself, or to remove everything:

```sh
curl -fsSL https://raw.githubusercontent.com/habibiahmada/linux-autoscroll-rs/main/install.sh | sh -s -- --no-remap
curl -fsSL https://raw.githubusercontent.com/habibiahmada/linux-autoscroll-rs/main/install.sh | sh -s -- --uninstall
```

> [!NOTE]
> After the remap, applications no longer receive middle clicks. Pasting with the middle button and closing a tab with it stop working.

## How to use it

Click the middle button once to start and once more to stop. While it is on, the cursor shows the scroll direction:

<div align="center">

| Just clicked | Moving up | Moving down |
| :---: | :---: | :---: |
| <img src="assets/cursor-neutral.svg" alt="Up arrow, dot and down arrow" width="64" height="64"> | <img src="assets/cursor-up.svg" alt="Up arrow and dot" width="64" height="64"> | <img src="assets/cursor-down.svg" alt="Dot and down arrow" width="64" height="64"> |

</div>

- A short movement scrolls slowly, and a long one scrolls fast.
- Turning back scrolls the other way at once, slowly at first, wherever the pointer is.
- Holding the mouse still keeps the current speed.

## Settings

The settings are constants in the source. Change them, then [build from source](#build-from-source).

| Constant | File | Meaning |
| --- | --- | --- |
| `SPEED` | `src/scroll.rs` | Scroll speed, higher is faster |
| `ACCELERATION` | `src/scroll.rs` | How sharply speed grows with the length of the movement |
| `MIN_SPEED`, `MAX_SPEED` | `src/scroll.rs` | Slowest and fastest wheel steps per second |
| `DEAD_AREA` | `src/scroll.rs` | Pixels to move after the click before scrolling starts |
| `TURN_AREA` | `src/scroll.rs` | Pixels to move back before the direction turns around |
| `SIZE` | `src/arrow.rs` | Size of the arrow cursor in pixels |
| `SCROLL_BUTTON` | `src/main.rs` | Button that starts and stops scrolling |

### Build from source

With [Rust](https://rustup.rs) installed:

```sh
git clone https://github.com/habibiahmada/linux-autoscroll-rs
cd linux-autoscroll-rs
cargo install --locked --path . --root ~/.local
```

### Remap the middle button

The program listens on button 10. The installer remaps every mouse through `/etc/X11/xorg.conf.d/40-mouse-middle-to-10.conf`. To remap only one mouse, find its name with `xinput list` and write that file yourself before you run the installer:

```
Section "InputClass"
    Identifier "mouse middle button to 10"
    MatchIsPointer "on"
    MatchIsTouchpad "off"
    MatchDriver "libinput"
    MatchProduct "NAME OF YOUR MOUSE"
    Option "ButtonMapping" "1 10 3 4 5 6 7 8 9"
EndSection
```

It takes effect at the next login.

## How it works

The program talks to the X server directly, without a GUI toolkit.

- It asks for mouse movement only while autoscroll is on. The rest of the time, moving the mouse does not wake it up.
- It scrolls by sending wheel steps to whatever is under the pointer. The arrow cursor is a small window that lets clicks and wheel steps pass through.
- If the program stops, the X server brings the normal cursor back.

Wayland is not supported, because it does not let a program read and send mouse input for other applications this way.

## Credits

<div align="center">

Made by **Habibi Ahmad Aziz**

[habibiahmada.dev](https://www.habibiahmada.dev) · [GitHub](https://github.com/habibiahmada) · [LinkedIn](https://www.linkedin.com/in/habibiahmada) · [Instagram](https://www.instagram.com/habibiahmad.a)

Based on the idea and the Python code of [TWolczanski/linux-autoscroll](https://github.com/TWolczanski/linux-autoscroll).

Licensed under [GPL-3.0](LICENSE), like the original.

</div>
