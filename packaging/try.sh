#!/bin/bash
# Opens the packaged program on the sample board, writes and draws with it,
# and takes pictures of its window, for someone to look at.
set -euo pipefail
cd "$(dirname "$0")/.."

out="$PWD/target/pictures"
mkdir -p "$out"
if [ "$1" = macos ]; then
    program=(target/package/BoardCraft.app/Contents/MacOS/boardcraft)
else
    mkdir -p target/unpacked
    tar -C target/unpacked -xzf target/package/*.tar.gz
    program=(xvfb-run -a target/unpacked/*/boardcraft)
fi

cat > "$out/try.txt" <<SCRIPT
wait 15
picture $out/sample.png
key Ctrl+N
wait 10
move 300,200
key Ctrl+T
type Uma nota com acentos: ação, coração, à, é, ü, ñ. Привет. Ελληνικά ✓ →
key Escape
wait 5
tool check
click 330,212
key Escape
run insert.arrow
drag 200,400 400,500
key Escape
wait 10
picture $out/written.png
save $out/written.bcraft
key Ctrl+N
wait 15
picture $out/welcome.png
settings General
wait 10
picture $out/settings.png
print
SCRIPT

"${program[@]}" amostra/sample.blk --size 1280,760 --view 1550,200,1.2 --play "$out/try.txt" &
running=$!
for _ in $(seq 60); do
    if ! kill -0 $running 2> /dev/null; then
        wait $running
        ls -l "$out"
        test -s "$out/settings.png"
        exit
    fi
    sleep 1
done
kill $running
echo "The window did not finish in a minute."
exit 1
