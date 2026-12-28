#!/bin/sh
# Installs the latest autoscroll-rs release for the current user.
#
#   install.sh              install or update
#   install.sh --no-remap   leave the mouse buttons alone
#   install.sh --uninstall  remove everything this script added
set -eu

REPO=habibiahmada/linux-autoscroll-rs
ARCHIVE=autoscroll-rs-x86_64-linux.tar.gz
# Can point elsewhere to test an unpublished build.
BASE_URL=${AUTOSCROLL_BASE_URL:-https://github.com/$REPO/releases/latest/download}

BIN=$HOME/.local/bin/autoscroll-rs
AUTOSTART=${XDG_CONFIG_HOME:-$HOME/.config}/autostart/autoscroll-rs.desktop
XORG_CONF=${AUTOSCROLL_XORG_CONF:-/etc/X11/xorg.conf.d/40-mouse-middle-to-10.conf}
MARKER='# Added by the autoscroll-rs installer.'
tmp=""

say() { printf '%s\n' "$*"; }
fail() { printf 'Error: %s\n' "$*" >&2; exit 1; }
has() { command -v "$1" >/dev/null 2>&1; }
cleanup() { [ -z "$tmp" ] || rm -rf "$tmp"; }

check_system() {
    [ "$(uname -s)" = Linux ] || fail "this program only runs on Linux."
    [ "$(uname -m)" = x86_64 ] || fail "only x86_64 builds are available. Build from source instead: https://github.com/$REPO#build-from-source"
    has curl || fail "curl is required."
    has sha256sum || fail "sha256sum is required."
    has tar || fail "tar is required."
    if [ "${XDG_SESSION_TYPE:-}" = wayland ]; then
        fail "this is a Wayland session. Log in to an X11 session first."
    fi
}

install_binary() {
    tmp=$(mktemp -d)
    trap cleanup EXIT
    trap 'exit 129' HUP
    trap 'exit 130' INT
    trap 'exit 143' TERM
    say "Downloading the latest release..."
    curl -fsSL -o "$tmp/$ARCHIVE" "$BASE_URL/$ARCHIVE" || fail "download failed."
    curl -fsSL -o "$tmp/$ARCHIVE.sha256" "$BASE_URL/$ARCHIVE.sha256" || fail "download failed."
    (cd "$tmp" && sha256sum -c "$ARCHIVE.sha256" >/dev/null) || fail "the checksum does not match. Nothing was installed."
    tar -xzf "$tmp/$ARCHIVE" -C "$tmp" autoscroll-rs
    mkdir -p "$(dirname "$BIN")"
    install -m 755 "$tmp/autoscroll-rs" "$BIN.new"
    mv -f "$BIN.new" "$BIN"
    say "Installed $BIN"
}

install_autostart() {
    mkdir -p "$(dirname "$AUTOSTART")"
    cat >"$AUTOSTART" <<EOF
[Desktop Entry]
Type=Application
Name=Autoscroll
Comment=Windows-like middle-click autoscroll
Exec="$BIN"
EOF
    say "It will start at login ($AUTOSTART)"
}

as_root() {
    if [ "$(id -u)" = 0 ]; then "$@"; else sudo "$@"; fi
}

# The middle button becomes button 10, so applications never see a middle click.
remap_after_login() {
    if [ -e "$XORG_CONF" ]; then
        say "Keeping the existing $XORG_CONF"
        return
    fi
    say "Remapping the middle button of your mice to button 10. This needs sudo to write"
    say "$XORG_CONF"
    cat >"$tmp/xorg.conf" <<EOF
$MARKER
Section "InputClass"
    Identifier "mouse middle button to 10"
    MatchIsPointer "on"
    MatchIsTouchpad "off"
    MatchDriver "libinput"
    Option "ButtonMapping" "1 10 3 4 5 6 7 8 9"
EndSection
EOF
    as_root install -D -m 644 "$tmp/xorg.conf" "$XORG_CONF" ||
        say "Could not write it. The remap will be lost at the next login: see https://github.com/$REPO#remap-the-middle-button"
}

# set_middle_button FROM TO: changes the mice that are plugged in right now.
set_middle_button() {
    [ -n "${DISPLAY:-}" ] && has xinput || return 0
    xinput list --short | grep 'slave  pointer' | grep -v XTEST |
        sed 's/.*id=\([0-9]*\).*/\1/' |
        while read -r id; do
            # Only touchpads have a tapping setting.
            if xinput list-props "$id" | grep -q 'Tapping Enabled'; then continue; fi
            # Swap the two numbers, because a map may not repeat one.
            map=$(xinput get-button-map "$id" | awk -v from="$1" -v to="$2" '$2 == from {
                for (i = 1; i <= NF; i++) if ($i == to) $i = from
                $2 = to
                print
            }')
            # shellcheck disable=SC2086 # one argument per button
            [ -z "$map" ] || xinput set-button-map "$id" $map || true
        done
}

stop() {
    has pkill || return 0
    pkill -u "$(id -u)" -x autoscroll-rs || true
}

start() {
    if [ -z "${DISPLAY:-}" ]; then
        say "Done. Autoscroll starts at your next login."
        return
    fi
    stop
    setsid "$BIN" >/dev/null 2>&1 </dev/null &
    say "Done. Click the middle button and move the mouse to scroll."
}

uninstall() {
    stop
    rm -f "$BIN" "$AUTOSTART"
    if [ -e "$XORG_CONF" ] && grep -qF "$MARKER" "$XORG_CONF"; then
        say "Removing $XORG_CONF (needs sudo)"
        as_root rm -f "$XORG_CONF" || say "Could not remove it. Delete it yourself to restore the middle button."
    elif [ -e "$XORG_CONF" ]; then
        say "Kept $XORG_CONF, because this script did not create it."
    fi
    set_middle_button 10 2
    say "Autoscroll is removed."
}

main() {
    remap=yes
    [ $# -le 1 ] || fail "too many arguments."
    case ${1:-} in
    "") ;;
    --no-remap) remap=no ;;
    --uninstall) uninstall; return ;;
    *) fail "unknown option: $1" ;;
    esac
    check_system
    install_binary
    install_autostart
    if [ "$remap" = yes ]; then
        remap_after_login
        set_middle_button 2 10
        has xinput || say "xinput is not installed, so the remap starts working at your next login."
    fi
    start
}

main "$@"
