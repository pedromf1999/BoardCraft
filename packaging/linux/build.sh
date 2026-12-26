#!/bin/bash
# Makes what a release has for Linux, in target/package: a .deb for Debian,
# Ubuntu and those made from them, and a .tar.gz that runs from its folder on
# the others. It publishes nothing.
#
# Build it on the oldest system it should run on: the C library of that one
# is the oldest that it works with.
set -euo pipefail
cd "$(dirname "$0")/../.."

target=x86_64-unknown-linux-gnu
cargo build --release --locked --target $target -p boardcraft -p boardcraft-cli

id=io.github.pedromf1999.boardcraft
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
name="boardcraft-$version-linux-x64"
out=target/package
rm -rf "$out"

root="$out/deb"
install -Dm755 -t "$root/usr/bin" target/$target/release/boardcraft target/$target/release/boardcraft-cli
install -Dm644 -t "$root/usr/share/applications" "packaging/linux/$id.desktop"
install -Dm644 -t "$root/usr/share/mime/packages" "packaging/linux/$id.xml"
install -Dm644 assets/app-icon/boardcraft-256.png "$root/usr/share/icons/hicolor/256x256/apps/$id.png"
doc="$root/usr/share/doc/boardcraft"
install -Dm644 -t "$doc" LICENSE-MIT LICENSE-APACHE
python3 packaging/third_party.py "$doc/THIRD-PARTY.txt" $target

folder="$out/boardcraft-$version"
mkdir "$folder"
cp "$root"/usr/bin/* "$doc"/* "packaging/linux/$id.desktop" "$folder/"
cp assets/app-icon/boardcraft-256.png "$folder/$id.png"
tar -C "$out" --owner=0 --group=0 -czf "$out/$name.tar.gz" "boardcraft-$version"
rm -r "$folder"

mkdir "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<CONTROL
Package: boardcraft
Version: $version
Architecture: amd64
Maintainer: pedromf1999 <216287021+pedromf1999@users.noreply.github.com>
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: libc6 (>= 2.35), libgcc-s1, libxkbcommon0, libxkbcommon-x11-0, libwayland-client0, libx11-6, libxcursor1, libxi6
Recommends: mesa-vulkan-drivers | vulkan-icd, xdg-desktop-portal, xdg-utils
Section: graphics
Priority: optional
Homepage: https://github.com/pedromf1999/BoardCraft
Description: Endless board for pictures and notes
 Collect references, write notes and task lists, draw, group and arrange,
 all on one canvas saved in one file.
CONTROL
dpkg-deb --root-owner-group --build "$root" "$out/$name.deb"
rm -r "$root"
(cd "$out" && sha256sum "$name".* > SHA256SUMS-linux.txt)
ls -l "$out"
