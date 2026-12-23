#!/bin/bash
# Builds dist/Photofix.app, which runs from wherever it sits: double-click it, or `open` it. It's
# signed for this Mac only and isn't notarized, so it's for running here, not for handing out.
set -euo pipefail
cd "$(dirname "$0")/.."
# Where rustup puts cargo, for shells that haven't added it to PATH.
command -v cargo >/dev/null || PATH="$HOME/.cargo/bin:$PATH"
cargo build --release --locked
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)

app=dist/Photofix.app
resources="$app/Contents/Resources"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$resources"
cp target/release/photofix "$app/Contents/MacOS/Photofix"
strip "$app/Contents/MacOS/Photofix"

plist="$app/Contents/Info.plist"
cp assets/Info.plist "$plist"
plutil -replace CFBundleShortVersionString -string "$version" "$plist"
plutil -replace CFBundleVersion -string "$version" "$plist"

# The icon every macOS shows, from assets/icon.png.
set=$(mktemp -d)/icon.iconset
mkdir "$set"
for size in 16 32 128 256 512; do
  sips -z $size $size assets/icon.png --out "$set/icon_${size}x$size.png" >/dev/null
  sips -z $((size * 2)) $((size * 2)) assets/icon.png --out "$set/icon_${size}x$size@2x.png" >/dev/null
done
iconutil -c icns "$set" -o "$resources/icon.icns"

# The light and dark icon that macOS 26 and later show, compiled into an asset catalog. Only Xcode
# brings actool; without it, the app keeps icon.icns everywhere, and its Info.plist names no icon
# in a catalog it doesn't have.
if xcrun --find actool >/dev/null 2>&1; then
  icon=$(mktemp -d)
  xcrun actool assets/Photofix.icon --compile "$icon" --app-icon Photofix --platform macosx \
    --minimum-deployment-target 13.0 --output-partial-info-plist "$icon/info.plist" >&2
  cp "$icon/Assets.car" "$resources/Assets.car"
  plutil -insert CFBundleIconName -string Photofix "$plist"
else
  echo "No actool (it comes with Xcode), so the icon has no dark variant." >&2
fi
plutil -lint -s "$plist"

# Signed ad hoc, which Apple silicon needs to run it at all. Stripping undid the linker's signature.
codesign --force --sign - "$app"
# A bundle rebuilt where an older one was keeps that one's icon in Finder and the Dock until
# LaunchServices reads it afresh.
touch "$app"
/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$app"
du -sh "$app"
# The program inside the bundle opens in Terminal if double-clicked, so point at the bundle.
echo "Open the whole app, not the program inside it: double-click $app in Finder, or run: open $app"
