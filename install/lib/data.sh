# The data snapshot from the configs checkout: snake's menus/, accels/ and
# borders/ (their *.json) and cabbie's keys/ (its *.toml), each under
# $SHARE. Sourced by install/install.sh, which sets everything used here;
# not run on its own and not installed.

# The configs checkout, as an absolute path: EFNY_CONFIGS_DIR, which must
# be absolute, or configs/ next to this repository. Refuses, before
# anything has been changed, one that is missing or has no menus/, accels/
# or borders/.
configs_dir() {
    if [ -n "${EFNY_CONFIGS_DIR+set}" ]; then
        [ -n "$EFNY_CONFIGS_DIR" ] ||
            die "EFNY_CONFIGS_DIR is set but empty; name a configs checkout, or unset it to use $(dirname "$root")/configs; nothing was changed"
        dir=$EFNY_CONFIGS_DIR
        # As tools/configs_dir.rs: a relative path would mean something
        # else from each directory it is used in.
        case $dir in
            /*) ;;
            *) die "EFNY_CONFIGS_DIR must be an absolute path: '$dir'; nothing was changed" ;;
        esac
    else
        dir=$(dirname "$root")/configs
        [ -d "$dir" ] ||
            die "no configs checkout at $dir; clone the configs repository there, or set EFNY_CONFIGS_DIR to one; nothing was changed"
    fi
    for name in $DATA; do
        [ -d "$dir/$name" ] ||
            die "$dir is not a configs checkout: it has no $name/ directory (EFNY_CONFIGS_DIR names the checkout); nothing was changed"
    done
    CDPATH= cd -- "$dir" && pwd -P
}

# Refuses, before anything has been changed, a keys/ that is missing or
# holds no .toml files.
check_keys_data() {
    [ -d "$configs/keys" ] || die "no keys data at $configs/keys; nothing was changed"
    [ -n "$(find "$configs/keys" -type f -name '*.toml' | head -n 1)" ] ||
        die "$configs/keys holds no .toml files; nothing was changed"
}

# copy_json <from> <to>: the *.json files directly in <from>, nothing else.
copy_json() {
    to=$2
    set -- "$1"/*.json
    present "$1" || set --
    run $sudo install -d -m 0755 "$to" &&
        { [ $# -eq 0 ] || run $sudo install -m 0644 "$@" "$to/"; }
}

# copy_toml <from> <to>: the tree with only the files cabbie reads (regular
# *.toml files whose names do not start with a dot), with system modes.
copy_toml() {
    run $sudo cp -RP "$1" "$2" &&
        run $sudo find "$2" ! -type d ! -type f -exec rm -f {} + &&
        run $sudo find "$2" -type f \( ! -name '*.toml' -o -name '.*' \) -exec rm -f {} + &&
        run $sudo find "$2" -type d -exec chmod 0755 {} + &&
        run $sudo find "$2" -type f -exec chmod 0644 {} +
}

# install_tree <name> <copy function>: replaces $SHARE/<name> as a whole
# with the checkout's <name>/, so files dropped from the data do not
# linger. The copy is staged next to the tree and swapped in, so a failed
# copy never leaves a partial tree in place, and a failed swap puts the
# previous tree back. Between the two moves the tree is briefly absent.
install_tree() {
    src=$configs/$1
    tree=$SHARE/$1
    new=$SHARE/.$1.new
    old=$SHARE/.$1.old
    echo "# replace $tree with $src"
    run $sudo rm -rf "$dest$new" "$dest$old"
    run $sudo install -d -m 0755 "$dest$SHARE"
    if ! "$2" "$src" "$dest$new"; then
        $sudo rm -rf "$dest$new"
        die "copying $src to $new failed; $tree was left as it was"
    fi
    if present "$dest$tree"; then
        run $sudo mv "$dest$tree" "$dest$old"
    fi
    if ! run $sudo mv "$dest$new" "$dest$tree"; then
        if present "$dest$old"; then
            $sudo mv "$dest$old" "$dest$tree"
        fi
        $sudo rm -rf "$dest$new"
        die "moving the new tree into $tree failed; the previous tree, if any, was put back"
    fi
    run $sudo rm -rf "$dest$old"
}

install_data() {
    for name in $DATA; do
        install_tree "$name" copy_json
    done
}

# remove_tree <name>: the tree and its staging names.
remove_tree() {
    found=0
    for path in "$SHARE/$1" "$SHARE/.$1.new" "$SHARE/.$1.old"; do
        if present "$dest$path"; then
            run $sudo rm -rf "$dest$path"
            found=1
        fi
    done
    [ "$found" = 1 ] || echo "absent: $SHARE/$1"
}

# Whether $SHARE holds anything besides the trees this installer puts there
# and their staging names.
share_has_others() {
    for entry in "$dest$SHARE"/* "$dest$SHARE"/.[!.]* "$dest$SHARE"/..?*; do
        present "$entry" || continue
        ours=0
        for name in $DATA keys; do
            case ${entry##*/} in
                "$name" | ".$name.new" | ".$name.old") ours=1 ;;
            esac
        done
        [ "$ours" = 1 ] || return 0
    done
    return 1
}

# Removes every tree, then $SHARE itself only if nothing else is in it.
remove_data() {
    [ -d "$dest$SHARE" ] || {
        echo "absent: $SHARE"
        return 0
    }
    for name in $DATA keys; do
        remove_tree "$name"
    done
    if share_has_others; then
        echo "kept: $SHARE holds more than EscapeFromNY's data"
    else
        run $sudo rmdir "$dest$SHARE"
    fi
}
