# Helpers every part uses, and the scratch files the run cleans up.
# Sourced by install/install.sh, which sets everything used here; not run
# on its own and not installed.

# Prints a command, then runs it unless this is a dry run.
run() {
    echo "+ $*"
    [ "$dry" = 1 ] || "$@"
}

# Runs a command that acts on the live system; skipped under DESTDIR.
live() {
    if [ -n "$dest" ]; then
        echo "skip (DESTDIR): $*"
    else
        run "$@"
    fi
}

# Whether a path exists, counting a dangling symlink.
present() {
    [ -e "$1" ] || [ -L "$1" ]
}

# The quirks file without cabbie's block ($tmp) and the build directory
# ($build) are this run's own; both go when it exits, however it exits.
tmp=
build=
cleanup() {
    [ -z "$tmp" ] || rm -f "$tmp"
    [ -z "$build" ] || [ "$dry" = 1 ] || rm -rf "$build"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
tmp=$(mktemp)

# The local quirks file without cabbie's block, and with trailing blank
# lines dropped, so adding the block again is idempotent. Fails, writing
# nothing usable, when a begin line has no end line after it (a hand edit
# or a truncated write): everything after it may be someone else's.
quirks_without_block() {
    [ -f "$dest$QUIRKS" ] || return 0
    awk -v begin="$BEGIN" -v end="$END" '
        $0 == begin { if (skip) exit 3; skip = 1; next }
        $0 == end { skip = 0; next }
        skip { next }
        /^[[:space:]]*$/ { blank++; next }
        { while (blank > 0) { print ""; blank-- } print }
        END { if (skip) exit 3 }
    ' "$dest$QUIRKS"
}

# Puts the quirks file without cabbie's block in $tmp, or refuses before
# anything has been changed. awk exits 3 for an unclosed block; any other
# failure (an unreadable file, say) is not about the markers.
quirks_to_tmp() {
    status=0
    quirks_without_block >"$tmp" || status=$?
    case $status in
        0) ;;
        3) die "$QUIRKS has a \`$BEGIN\` line with no \`$END\` after it; fix the file by hand (cabbie's section is between those lines), then run this again" ;;
        *) die "cannot read $QUIRKS; nothing was changed" ;;
    esac
}
