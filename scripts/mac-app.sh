#!/bin/bash
# Builds dist/Picha.app, which runs from wherever it sits: double-click it, or `open` it.
#
#   scripts/mac-app.sh               for this Mac's chip
#   scripts/mac-app.sh --universal   for Apple silicon and Intel Macs both, in one program
#
# It's signed ad hoc, for this Mac only, and isn't notarized, so it's for running here, not for
# handing out. With SIGN_IDENTITY naming a Developer ID Application certificate in the keychain,
# it's signed for handing out, ready to notarize: .github/workflows/release.yml does both.
set -euo pipefail
cd "$(dirname "$0")/.."
# Where rustup puts cargo, for shells that haven't added it to PATH.
command -v cargo >/dev/null || PATH="$HOME/.cargo/bin:$PATH"

universal=false
for arg in "$@"; do
  case $arg in
    --universal) universal=true ;;
    *) echo "Usage: $0 [--universal]" >&2; exit 2 ;;
  esac
done
identity=${SIGN_IDENTITY:--}

# One program for each chip, joined into one by lipo below; or just this Mac's.
programs=()
if $universal; then
  targets=(aarch64-apple-darwin x86_64-apple-darwin)
  rustup target add "${targets[@]}"
  for target in "${targets[@]}"; do
    cargo build --release --locked --target "$target"
    programs+=("target/$target/release/picha")
  done
else
  cargo build --release --locked
  programs+=(target/release/picha)
fi
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)

app=dist/Picha.app
resources="$app/Contents/Resources"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$resources"
lipo -create "${programs[@]}" -output "$app/Contents/MacOS/Picha"
strip "$app/Contents/MacOS/Picha"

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
  xcrun actool assets/Picha.icon --compile "$icon" --app-icon Picha --platform macosx \
    --minimum-deployment-target 13.0 --output-partial-info-plist "$icon/info.plist" >&2
  cp "$icon/Assets.car" "$resources/Assets.car"
  plutil -insert CFBundleIconName -string Picha "$plist"
else
  echo "No actool (it comes with Xcode), so the icon has no dark variant." >&2
fi
plutil -lint -s "$plist"

# Stripping undid the linker's signature, which Apple silicon needs to run the program at all.
if [[ $identity == - ]]; then
  # Signed ad hoc.
  codesign --force --sign - "$app"
else
  # Signed with a Developer ID, with the hardened runtime and a secure timestamp, as notarizing
  # needs.
  codesign --force --sign "$identity" --options runtime --timestamp "$app"
fi
# A bundle rebuilt where an older one was keeps that one's icon in Finder and the Dock until
# LaunchServices reads it afresh. A CI machine has no Finder or Dock to tell.
touch "$app"
if [[ -z ${CI:-} ]]; then
  /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$app"
fi
du -sh "$app"
# The program inside the bundle opens in Terminal if double-clicked, so point at the bundle.
echo "Open the whole app, not the program inside it: double-click $app in Finder, or run: open $app"
