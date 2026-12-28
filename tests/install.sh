#!/bin/sh
# Offline tests for install.sh.
set -eu

REPO_ROOT=$(CDPATH='' cd -- "$(dirname "$0")/.." && pwd)
INSTALLER=$REPO_ROOT/install.sh
ARCHIVE=autoscroll-rs-x86_64-linux.tar.gz

WORK=$(mktemp -d)
cleanup() { rm -rf "$WORK"; }
trap cleanup EXIT
trap 'exit 129' HUP
trap 'exit 130' INT
trap 'exit 143' TERM

passed=0

fail() {
    printf 'FAIL: %s\n' "$*" >&2
    exit 1
}

assert_eq() {
    if [ "$1" != "$2" ]; then
        fail "$3: expected '$2', got '$1'"
    fi
}

assert_file() {
    [ -f "$1" ] || fail "expected file to exist: $1"
}

assert_not_exists() {
    [ ! -e "$1" ] || fail "expected path not to exist: $1"
}

assert_contains() {
    grep -qF "$2" "$1" || fail "expected '$1' to contain '$2'"
}

assert_tmpdir_empty() {
    leftover=$(find "$1" -mindepth 1 -maxdepth 1)
    [ -z "$leftover" ] || fail "expected temp dir '$1' to be empty, found: $leftover"
}

make_release() {
    dir=$1
    payload=$2
    mkdir -p "$dir/src"
    cat >"$dir/src/autoscroll-rs" <<EOF
#!/bin/sh
printf '%s\n' '$payload'
EOF
    chmod 755 "$dir/src/autoscroll-rs"
    tar -czf "$dir/$ARCHIVE" -C "$dir/src" autoscroll-rs
    (cd "$dir" && sha256sum "$ARCHIVE" >"$ARCHIVE.sha256")
}

setup_env() {
    case_dir=$WORK/$1
    mkdir -p "$case_dir/home" "$case_dir/config" "$case_dir/xorg" "$case_dir/tmp" "$case_dir/stubs" "$case_dir/state"
    TEST_HOME=$case_dir/home
    TEST_CONFIG=$case_dir/config
    TEST_XORG=$case_dir/xorg/40-mouse-middle-to-10.conf
    TEST_TMP=$case_dir/tmp
    TEST_STUBS=$case_dir/stubs
    TEST_STATE=$case_dir/state

    printf '%s\n' '1 2 3 4 5 6 7' >"$TEST_STATE/map-10"
    printf '%s\n' '1 2 3 4 5 6 7 8 9 10 11 12' >"$TEST_STATE/map-11"
    printf '%s\n' '1 2 3 4 5 6 7' >"$TEST_STATE/map-12"

    cat >"$TEST_STUBS/sudo" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >>"$TEST_STATE/sudo.log"
exec "$@"
EOF
    chmod 755 "$TEST_STUBS/sudo"

    cat >"$TEST_STUBS/pkill" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >>"$TEST_STATE/pkill.log"
EOF
    chmod 755 "$TEST_STUBS/pkill"

    cat >"$TEST_STUBS/setsid" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >"$TEST_STATE/started.tmp"
mv "$TEST_STATE/started.tmp" "$TEST_STATE/started"
EOF
    chmod 755 "$TEST_STUBS/setsid"

    cat >"$TEST_STUBS/xinput" <<'EOF'
#!/bin/sh
case $1 in
list)
    cat <<'OUT'
⎡ Virtual core pointer                    	id=2	[master pointer  (3)]
⎜   ↳ Virtual core XTEST pointer              	id=4	[slave  pointer  (2)]
⎜   ↳ Logitech USB Optical Mouse              	id=10	[slave  pointer  (2)]
⎜   ↳ Gaming Mouse                            	id=11	[slave  pointer  (2)]
⎜   ↳ ELAN Touchpad                           	id=12	[slave  pointer  (2)]
⎣ Virtual core keyboard                   	id=3	[master keyboard (2)]
OUT
    ;;
list-props)
    if [ "$2" = 12 ]; then
        printf '%s\n' '	libinput Tapping Enabled (312):	1'
    else
        printf '%s\n' '	Device Enabled (150):	1'
    fi
    ;;
get-button-map)
    cat "$TEST_STATE/map-$2"
    ;;
set-button-map)
    id=$2
    shift 2
    printf '%s\n' "$*" >"$TEST_STATE/map-$id"
    printf 'set %s %s\n' "$id" "$*" >>"$TEST_STATE/xinput.log"
    ;;
*)
    exit 1
    ;;
esac
EOF
    chmod 755 "$TEST_STUBS/xinput"
}

run_installer() {
    HOME=$TEST_HOME \
    XDG_CONFIG_HOME=$TEST_CONFIG \
    AUTOSCROLL_BASE_URL=$TEST_BASE_URL \
    AUTOSCROLL_XORG_CONF=$TEST_XORG \
    TMPDIR=$TEST_TMP \
    TEST_STATE=$TEST_STATE \
    DISPLAY=${TEST_DISPLAY-} \
    XDG_SESSION_TYPE=${TEST_SESSION_TYPE-x11} \
    PATH=$TEST_STUBS:$PATH \
    sh "$INSTALLER" "$@"
}

wait_for_file() {
    tries=0
    while [ ! -f "$1" ] && [ "$tries" -lt 20 ]; do
        sleep 0.1 2>/dev/null || sleep 1
        tries=$((tries + 1))
    done
    assert_file "$1"
}

run_test() {
    name=$1
    "$name"
    passed=$((passed + 1))
    printf 'ok - %s\n' "$name"
}

test_fresh_install_and_remap() {
    setup_env fresh
    make_release "$WORK/rel-fresh" "v1"
    TEST_BASE_URL="file://$WORK/rel-fresh"
    TEST_DISPLAY=":0"
    TEST_SESSION_TYPE="x11"

    run_installer >/dev/null

    bin=$TEST_HOME/.local/bin/autoscroll-rs
    desktop=$TEST_CONFIG/autostart/autoscroll-rs.desktop
    assert_file "$bin"
    [ -x "$bin" ] || fail "installed binary is not executable"
    assert_eq "$("$bin")" "v1" "installed binary output"
    assert_file "$desktop"
    assert_contains "$desktop" "Exec=\"$bin\""
    assert_file "$TEST_XORG"
    assert_contains "$TEST_XORG" "# Added by the autoscroll-rs installer."
    assert_contains "$TEST_XORG" 'Option "ButtonMapping" "1 10 3 4 5 6 7 8 9"'

    assert_eq "$(cat "$TEST_STATE/map-10")" "1 10 3 4 5 6 7" "7-button mouse remap"
    assert_eq "$(cat "$TEST_STATE/map-11")" "1 10 3 4 5 6 7 8 9 2 11 12" "12-button mouse remap"
    assert_eq "$(cat "$TEST_STATE/map-12")" "1 2 3 4 5 6 7" "touchpad left untouched"
    if grep -q '^set 4 ' "$TEST_STATE/xinput.log"; then
        fail "XTEST pointer should not be remapped"
    fi

    assert_file "$TEST_STATE/pkill.log"
    wait_for_file "$TEST_STATE/started"
    assert_eq "$(cat "$TEST_STATE/started")" "$bin" "daemon started"
    assert_tmpdir_empty "$TEST_TMP"
}

test_update_preserves_custom_xorg_conf() {
    setup_env update
    make_release "$WORK/rel-update" "v2"
    TEST_BASE_URL="file://$WORK/rel-update"
    TEST_DISPLAY=""
    TEST_SESSION_TYPE="x11"

    mkdir -p "$TEST_HOME/.local/bin"
    printf '%s\n' "old" >"$TEST_HOME/.local/bin/autoscroll-rs"
    printf '%s\n' "# custom user config" >"$TEST_XORG"

    run_installer >/dev/null

    assert_eq "$("$TEST_HOME/.local/bin/autoscroll-rs")" "v2" "updated binary output"
    assert_eq "$(cat "$TEST_XORG")" "# custom user config" "existing xorg.conf preserved"
    assert_not_exists "$TEST_STATE/started"
    assert_tmpdir_empty "$TEST_TMP"
}

test_checksum_mismatch_installs_nothing() {
    setup_env badsum
    make_release "$WORK/rel-badsum" "bad"
    printf '0000000000000000000000000000000000000000000000000000000000000000  %s\n' "$ARCHIVE" >"$WORK/rel-badsum/$ARCHIVE.sha256"
    TEST_BASE_URL="file://$WORK/rel-badsum"
    TEST_DISPLAY=""
    TEST_SESSION_TYPE="x11"

    mkdir -p "$TEST_HOME/.local/bin"
    printf '%s\n' "existing" >"$TEST_HOME/.local/bin/autoscroll-rs"

    if run_installer >/dev/null 2>"$TEST_STATE/err"; then
        fail "expected checksum mismatch to fail"
    fi
    assert_contains "$TEST_STATE/err" "checksum does not match"
    assert_eq "$(cat "$TEST_HOME/.local/bin/autoscroll-rs")" "existing" "existing binary untouched"
    assert_not_exists "$TEST_CONFIG/autostart/autoscroll-rs.desktop"
    assert_not_exists "$TEST_XORG"
    assert_tmpdir_empty "$TEST_TMP"
}

test_no_remap_skips_xorg_and_xinput() {
    setup_env noremap
    make_release "$WORK/rel-noremap" "v1"
    TEST_BASE_URL="file://$WORK/rel-noremap"
    TEST_DISPLAY=":0"
    TEST_SESSION_TYPE="x11"

    run_installer --no-remap >/dev/null

    assert_file "$TEST_HOME/.local/bin/autoscroll-rs"
    assert_file "$TEST_CONFIG/autostart/autoscroll-rs.desktop"
    assert_not_exists "$TEST_XORG"
    assert_not_exists "$TEST_STATE/xinput.log"
    assert_not_exists "$TEST_STATE/sudo.log"
    wait_for_file "$TEST_STATE/started"
    assert_tmpdir_empty "$TEST_TMP"
}

test_uninstall_removes_files_and_restores_buttons() {
    setup_env uninstall
    make_release "$WORK/rel-uninstall" "v1"
    TEST_BASE_URL="file://$WORK/rel-uninstall"
    TEST_DISPLAY=":0"
    TEST_SESSION_TYPE="x11"

    run_installer >/dev/null
    wait_for_file "$TEST_STATE/started"
    rm -f "$TEST_STATE/pkill.log"

    run_installer --uninstall >/dev/null

    assert_not_exists "$TEST_HOME/.local/bin/autoscroll-rs"
    assert_not_exists "$TEST_CONFIG/autostart/autoscroll-rs.desktop"
    assert_not_exists "$TEST_XORG"
    assert_file "$TEST_STATE/pkill.log"
    assert_eq "$(cat "$TEST_STATE/map-10")" "1 2 3 4 5 6 7" "7-button mouse restored"
    assert_eq "$(cat "$TEST_STATE/map-11")" "1 2 3 4 5 6 7 8 9 10 11 12" "12-button mouse restored"
}

test_uninstall_keeps_custom_xorg_conf_and_restores_xorg_map() {
    setup_env uninstall-custom
    TEST_BASE_URL="file://$WORK/unused"
    TEST_DISPLAY=":0"
    TEST_SESSION_TYPE="x11"

    mkdir -p "$TEST_HOME/.local/bin" "$TEST_CONFIG/autostart"
    : >"$TEST_HOME/.local/bin/autoscroll-rs"
    : >"$TEST_CONFIG/autostart/autoscroll-rs.desktop"
    printf '%s\n' "# user-managed config" >"$TEST_XORG"
    printf '%s\n' '1 10 3 4 5 6 7 8 9 10 11 12' >"$TEST_STATE/map-11"

    run_installer --uninstall >/dev/null

    assert_not_exists "$TEST_HOME/.local/bin/autoscroll-rs"
    assert_not_exists "$TEST_CONFIG/autostart/autoscroll-rs.desktop"
    assert_file "$TEST_XORG"
    assert_eq "$(cat "$TEST_XORG")" "# user-managed config" "user xorg.conf kept"
    assert_eq "$(cat "$TEST_STATE/map-11")" "1 2 3 4 5 6 7 8 9 10 11 12" "xorg-mapped mouse restored"
}

test_wayland_rejected_on_install_allowed_on_uninstall() {
    setup_env wayland
    TEST_BASE_URL="file://$WORK/unused"
    TEST_DISPLAY=""
    TEST_SESSION_TYPE="wayland"

    if run_installer >/dev/null 2>"$TEST_STATE/err"; then
        fail "expected install on Wayland to fail"
    fi
    assert_contains "$TEST_STATE/err" "Wayland"

    run_installer --uninstall >/dev/null
}

test_invalid_and_extra_arguments_rejected() {
    setup_env args
    TEST_BASE_URL="file://$WORK/unused"
    TEST_DISPLAY=""
    TEST_SESSION_TYPE="x11"

    if run_installer --bogus >/dev/null 2>"$TEST_STATE/err1"; then
        fail "expected unknown option to fail"
    fi
    assert_contains "$TEST_STATE/err1" "unknown option"

    if run_installer --no-remap --uninstall >/dev/null 2>"$TEST_STATE/err2"; then
        fail "expected conflicting extra arguments to fail"
    fi
    assert_contains "$TEST_STATE/err2" "too many arguments"

    if run_installer --uninstall --bogus >/dev/null 2>"$TEST_STATE/err3"; then
        fail "expected extra argument after --uninstall to fail"
    fi
    assert_contains "$TEST_STATE/err3" "too many arguments"
}

test_signal_cleans_up_temp_dir() {
    setup_env signal
    TEST_BASE_URL="file://$WORK/unused"
    TEST_DISPLAY=""
    TEST_SESSION_TYPE="x11"

    cat >"$TEST_STUBS/curl" <<'EOF'
#!/bin/sh
kill -TERM "$PPID"
exit 143
EOF
    chmod 755 "$TEST_STUBS/curl"

    rc=0
    run_installer >/dev/null 2>&1 || rc=$?
    assert_eq "$rc" "143" "SIGTERM exit status"
    assert_tmpdir_empty "$TEST_TMP"
}

run_test test_fresh_install_and_remap
run_test test_update_preserves_custom_xorg_conf
run_test test_checksum_mismatch_installs_nothing
run_test test_no_remap_skips_xorg_and_xinput
run_test test_uninstall_removes_files_and_restores_buttons
run_test test_uninstall_keeps_custom_xorg_conf_and_restores_xorg_map
run_test test_wayland_rejected_on_install_allowed_on_uninstall
run_test test_invalid_and_extra_arguments_rejected
run_test test_signal_cleans_up_temp_dir

printf 'All %s installer tests passed.\n' "$passed"
