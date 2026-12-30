#!/bin/sh
# Requires librsvg and icoutils. Run only when changing the vector artwork.
set -eu
cd "$(dirname "$0")"
work=$(mktemp -d .render.XXXXXXXX)
trap 'rm -rf "$work"' EXIT
rsvg-convert biser-ok.svg > biser-ok.png
# Below 24 px use eight solid beads, as their holes would be subpixel.
for size in 16 20; do
    sed -e 's/r="16.5"/r="22"/' -e '/r="4.5"/d' \
        -e 's/x="155" y="74"/x="168.5" y="87.5"/' -e '/x="182"/d' \
        -e '/r="7.5"/d' -e 's/rx="59"/rx="52"/' biser-ok.svg |
        rsvg-convert -w "$size" > "$work/$size.png"
done
for size in 24 32 40 48 64 128; do
    rsvg-convert -w "$size" biser-ok.svg > "$work/$size.png"
done
icotool -c -o biser-ok.ico "$work"/??.png -r "$work/128.png" -r biser-ok.png
