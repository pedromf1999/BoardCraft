#!/bin/bash
# Makes what a release has for macOS, in target/package: a disk image with
# the app for Apple and Intel processors. It publishes nothing.
#
# The app is not signed with an Apple developer account, so macOS asks before
# it opens it the first time.
set -euo pipefail
cd "$(dirname "$0")/../.."

export MACOSX_DEPLOYMENT_TARGET=11.0
targets=(aarch64-apple-darwin x86_64-apple-darwin)
for target in "${targets[@]}"; do
    cargo build --release --locked --target "$target" -p boardcraft -p boardcraft-cli
done

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name="boardcraft-$version-macos-universal"
out=target/package
rm -rf "$out"
app="$out/disk/BoardCraft.app/Contents"
mkdir -p "$app/MacOS" "$app/Resources"

for program in boardcraft boardcraft-cli; do
    lipo -create -output "$app/MacOS/$program" \
        "target/${targets[0]}/release/$program" "target/${targets[1]}/release/$program"
done
sed "s/@VERSION@/$version/g" packaging/macos/Info.plist > "$app/Info.plist"
cp LICENSE-MIT LICENSE-APACHE "$app/Resources/"
python3 packaging/third_party.py "$app/Resources/THIRD-PARTY.txt" "${targets[@]}"

icons="$out/boardcraft.iconset"
mkdir "$icons"
for size in 16 32 128 256 512; do
    for scale in 1 2; do
        suffix=$([ $scale = 2 ] && echo "@2x" || true)
        sips -z $((size * scale)) $((size * scale)) assets/app-icon/boardcraft-1024.png \
            --out "$icons/icon_${size}x${size}$suffix.png" > /dev/null
    done
done
iconutil -c icns -o "$app/Resources/boardcraft.icns" "$icons"
rm -r "$icons"

# Apple processors run nothing without a signature. This one says nothing
# about who made it.
codesign --force --sign - "$app/MacOS/boardcraft-cli"
codesign --force --sign - "$out/disk/BoardCraft.app"
codesign --verify --strict "$out/disk/BoardCraft.app"

ln -s /Applications "$out/disk/Applications"
hdiutil create -volname BoardCraft -srcfolder "$out/disk" -format UDZO -ov "$out/$name.dmg"
mv "$out/disk/BoardCraft.app" "$out/"
rm -r "$out/disk"
(cd "$out" && shasum -a 256 "$name.dmg" > SHA256SUMS-macos.txt)
ls -l "$out"
