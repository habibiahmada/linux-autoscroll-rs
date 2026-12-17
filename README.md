# linux-autoscroll-rs

Windows-like middle-click autoscroll for Linux on X11, as one small native program.

Click the middle button, move the mouse up or down to scroll, and click again to stop.
A short movement scrolls slowly and a long one scrolls fast. Turning back scrolls the other way at once, starting slowly again, wherever the pointer is.

- The real cursor turns into an arrow cursor that shows the scroll direction.
- Scrolling goes to whatever is under the pointer, in any application.
- About 2.6 MB of memory. It does not process mouse movement while scroll mode is off.

Wayland is not supported: it does not let a program read or send global mouse input this way.

## Setup

### 1. Remap the middle button to button 10

The program listens on button 10, so applications never see the middle click (no accidental paste or closed tab).
Find the name of your mouse with `xinput list`, then create `/etc/X11/xorg.conf.d/40-mouse-middle-to-10.conf`:

```
Section "InputClass"
    Identifier "external mouse middle button to 10"
    MatchIsPointer "on"
    MatchIsTouchpad "off"
    MatchDriver "libinput"
    MatchProduct "NAME OF YOUR MOUSE"
    Option "ButtonMapping" "1 10 3 4 5 6 7 8 9"
EndSection
```

It takes effect at the next login. To try it right away:

```sh
xinput set-button-map "pointer:NAME OF YOUR MOUSE" 1 10 3 4 5 6 7 8 9
```

### 2. Install

```sh
cargo install --locked --git https://github.com/habibiahmada/linux-autoscroll-rs --root ~/.local
```

This puts the program at `~/.local/bin/autoscroll-rs`.

### 3. Start it at login

Create `~/.config/autostart/autoscroll-rs.desktop`, with your own home folder in `Exec`:

```
[Desktop Entry]
Type=Application
Name=Autoscroll
Comment=Windows-like middle-click autoscroll
Exec=/home/YOU/.local/bin/autoscroll-rs
```

## Configuration

The settings are constants in the source. Change them and install again:

| Constant | File | Meaning |
| --- | --- | --- |
| `SPEED` | `src/scroll.rs` | Scroll speed, higher is faster |
| `ACCELERATION` | `src/scroll.rs` | How sharply speed grows with the length of the movement |
| `MIN_SPEED`, `MAX_SPEED` | `src/scroll.rs` | Slowest and fastest wheel steps per second |
| `DEAD_AREA` | `src/scroll.rs` | Pixels to move after the click before scrolling starts |
| `TURN_AREA` | `src/scroll.rs` | Pixels to move back before the direction turns around |
| `SIZE` | `src/arrow.rs` | Size of the arrow cursor in pixels |
| `SCROLL_BUTTON` | `src/main.rs` | Button that starts and stops scrolling |

## Credits

Based on [TWolczanski/linux-autoscroll](https://github.com/TWolczanski/linux-autoscroll), a Python program with the same idea.

Licensed under [GPL-3.0](LICENSE), like the original.
