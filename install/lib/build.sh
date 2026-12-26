# Building snake, efny-dock, efny-menubar, cabbie, the GTK 4 menus module
# and the extension from this checkout. Sourced by
# install/install.sh, which sets everything used here; not run on its own
# and not installed.
#
# Every install builds into a directory of its own, made new for the run
# under $CACHE (outside the repository, so outside any synced folder) and
# removed when the run exits. Nothing is reused from an earlier build, so
# cargo's mtime-based freshness cannot link a stale crate into what gets
# installed (docs/cabbie-logout-displaychords.md), and no other checkout
# ever builds there. The binaries must then report this tree's version.

# The `version` of the root Cargo.toml's [workspace.package] table.
workspace_version() {
    awk '
        /^\[/ { table = $0; next }
        table == "[workspace.package]" && $1 == "version" && $2 == "=" {
            gsub(/"/, "", $3); print $3; exit
        }
    ' "$root/Cargo.toml"
}

# The extension's `version-name` in its metadata.json.
extension_version() {
    sed -n 's/^[[:space:]]*"version-name":[[:space:]]*"\([^"]*\)".*/\1/p' \
        "$root/extension/resources/metadata.json" | head -n 1
}

# Refuses, before anything has been built or changed, a checkout that
# cannot be built here or whose parts disagree on the version.
check_build() {
    version=$(workspace_version)
    [ -n "$version" ] || die "$root/Cargo.toml has no [workspace.package] version; nothing was changed"
    [ -f "$root/extension/resources/metadata.json" ] ||
        die "no extension at $root/extension; nothing was changed"
    ext_version=$(extension_version)
    [ "$ext_version" = "$version" ] ||
        die "the extension's version-name is '$ext_version', not the workspace's $version; nothing was changed"
    command -v cargo >/dev/null || die "no cargo on PATH; install Rust (rustup.rs), then run this again; nothing was changed"
    tsc=$root/extension/node_modules/.bin/tsc
    [ -x "$tsc" ] || die "no $tsc; run \`npm ci\` in $root/extension, then run this again; nothing was changed"
    command -v glib-compile-schemas >/dev/null ||
        die "no glib-compile-schemas on PATH (libglib2.0-bin); nothing was changed"
}

# Refuses a built binary that does not report this tree's version.
check_version() {
    got=$("$build/cargo/release/$1" --version) ||
        die "$build/cargo/release/$1 --version failed; nothing was changed"
    [ "$got" = "$1 $version" ] ||
        die "the $1 just built reports '$got', not '$1 $version'; nothing was changed"
}

# Builds snake, efny-dock and efny-menubar (and cabbie, for the keys; the
# GTK 4 menus module, for that option), then the extension, into a new
# $build. A dry run plans the commands under a placeholder name.
build_all() {
    echo "# build EscapeFromNY $version from $root"
    run mkdir -p "$CACHE"
    if [ "$dry" = 1 ]; then
        build=$CACHE/build.XXXXXX
        echo "+ mktemp -d $build"
    else
        build=$(mktemp -d "$CACHE/build.XXXXXX")
        echo "+ mktemp -d $CACHE/build.XXXXXX: $build"
    fi
    set -- -p escapefromny -p efny-dock -p efny-menubar
    [ "$keys" = 0 ] || set -- "$@" -p cabbie
    [ "$gtk4" = 0 ] || set -- "$@" -p gtk4-menus
    run cargo build --release --locked --manifest-path "$root/Cargo.toml" \
        --target-dir "$build/cargo" "$@"
    if [ "$dry" = 0 ]; then
        check_version snake
        check_version efny-dock
        check_version efny-menubar
        [ "$keys" = 0 ] || check_version cabbie
    fi
    [ "$gtk4" = 0 ] || check_gtk4_built
    src=$root/extension
    out=$build/extension
    run "$tsc" -p "$src/tsconfig.json" --outDir "$out"
    run cp -R "$src/resources/." "$out/"
    set -- "$src"/src/roundedCorners/effect/shader/*.frag
    if present "$1"; then
        run mkdir -p "$out/roundedCorners/effect/shader"
        run cp "$@" "$out/roundedCorners/effect/shader/"
    fi
    run mkdir -p "$out/schemas"
    run cp "$src"/schemas/*.xml "$out/schemas/"
    run glib-compile-schemas --strict "$out/schemas"
}
