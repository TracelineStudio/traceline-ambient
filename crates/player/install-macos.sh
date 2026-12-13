#!/bin/bash
set -euo pipefail

if [[ $# -gt 0 ]]; then
    if [[ $# -eq 1 && $1 == --help ]]; then
        echo 'Usage: crates/player/install-macos.sh'
        echo 'Install Traceline Score at ~/Applications/Traceline Ambient.app (macOS only).'
        echo 'Requires Xcode and Rust 1.100.0 through rustup.'
        echo 'Set RUSTUP_TOOLCHAIN to use another installed Rust 1.100 or later.'
        exit 0
    fi
    echo 'Unknown argument. Run with --help for usage.' >&2
    exit 1
fi
if [[ $(uname -s) != Darwin ]]; then
    echo 'This installer needs macOS. See crates/player/README.md for other platforms.' >&2
    exit 1
fi
if ! command -v rustup >/dev/null; then
    echo 'Install Rust through rustup, then run this command again.' >&2
    exit 1
fi
export RUSTUP_TOOLCHAIN=${RUSTUP_TOOLCHAIN:-1.100.0}
if ! version=$(rustup run "$RUSTUP_TOOLCHAIN" rustc --version); then
    echo "Install Rust with: rustup toolchain install $RUSTUP_TOOLCHAIN" >&2
    exit 1
fi
read -r _ version _ <<< "$version"
IFS=. read -r major minor _ <<< "$version"
if (( major < 1 || (major == 1 && minor < 100) )); then
    echo 'The player needs Rust 1.100 or later. Select it with RUSTUP_TOOLCHAIN.' >&2
    exit 1
fi

root=$(cd "$(dirname "$0")/../.." && pwd)
app="$HOME/Applications/Traceline Ambient.app"
if [[ -L $HOME/Applications ]]; then
    echo 'Use a real ~/Applications directory, not a symbolic link.' >&2
    exit 1
fi
if [[ -L $app ]] || { [[ -e $app ]] && [[ ! -d $app ]]; }; then
    echo "Refusing to replace a link or file at: $app" >&2
    exit 1
fi
if [[ -d $app ]] && [[ $(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$app/Contents/Info.plist" 2>/dev/null || true) != org.traceline.ambient.player ]]; then
    echo "Refusing to replace an unrecognized application at: $app" >&2
    exit 1
fi

# Keep the output location predictable even when Cargo has a configured target directory.
export CARGO_TARGET_DIR="$root/target/player-install"
cd "$root"
rustup run "$RUSTUP_TOOLCHAIN" cargo build -p traceline-player --release --locked \
    --features gpui_platform/runtime_shaders

mkdir -p "$HOME/Applications"
staging=$(mktemp -d "$HOME/Applications/.traceline-player.XXXXXX")
cleanup() {
    # Preserve the old app if restoration ever fails (for example, a full disk).
    if [[ -d $staging/previous.app ]]; then
        printf 'Previous app preserved at: %s/previous.app\n' "$staging" >&2
    else
        rm -rf "$staging"
    fi
}
trap cleanup EXIT
bundle="$staging/Traceline Ambient.app"
mkdir -p "$bundle/Contents/MacOS" "$bundle/Contents/Resources"
cp "$CARGO_TARGET_DIR/release/traceline-player" "$bundle/Contents/MacOS/"
chmod 755 "$bundle/Contents/MacOS/traceline-player"
cp "$root/LICENSE" "$root/NOTICE" "$bundle/Contents/Resources/"
cp "$root/crates/ambient/assets/lofi/README.md" "$bundle/Contents/Resources/Sample-credits.md"
cp "$root/crates/ambient/assets/lofi/LICENSE-jRhodes.txt" "$bundle/Contents/Resources/"
cat > "$bundle/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>traceline-player</string>
    <key>CFBundleIdentifier</key><string>org.traceline.ambient.player</string>
    <key>CFBundleName</key><string>Traceline Score</string>
    <key>CFBundleDisplayName</key><string>Traceline Score</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key><string>Traceline Score</string>
            <key>CFBundleTypeRole</key><string>Viewer</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key><array><string>org.traceline.score</string></array>
        </dict>
    </array>
    <key>UTExportedTypeDeclarations</key>
    <array>
        <dict>
            <key>UTTypeIdentifier</key><string>org.traceline.score</string>
            <key>UTTypeDescription</key><string>Traceline Score</string>
            <key>UTTypeConformsTo</key><array><string>public.plain-text</string></array>
            <key>UTTypeTagSpecification</key>
            <dict>
                <key>public.filename-extension</key><array><string>tlscore</string></array>
            </dict>
        </dict>
    </array>
</dict>
</plist>
PLIST
# Build and assemble first: a failed build must leave the installed app alone.
if [[ -d $app ]]; then
    mv "$app" "$staging/previous.app"
fi
if ! mv "$bundle" "$app"; then
    if [[ -d $staging/previous.app ]]; then
        mv "$staging/previous.app" "$app"
    fi
    exit 1
fi
rm -rf "$staging/previous.app"
printf 'Installed: %s\nLaunch: open "%s"\n' "$app" "$app"
