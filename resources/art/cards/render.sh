#!/usr/bin/env bash
# Renders the card art in this folder into the PNGs the game serves.
#
# Cards are drawn 34–72px wide, where browsers draw thin SVG lines unevenly, so every card ships as a PNG instead:
# 300px wide for sharp screens and 160px for 1x ones. Each is rendered large, then shrunk with a high-quality filter.
#
# Needs rsvg-convert (librsvg) and ImageMagick. Usage: resources/art/cards/render.sh [card.svg|card.png ...]
set -euo pipefail

art="$(cd "$(dirname "$0")" && pwd)"
public="$art/../../../public/assets/cards"
large="$(mktemp -t card).png"
trap 'rm -f "$large"' EXIT

if [ $# -eq 0 ]; then
    set -- "$art"/*.png "$art"/classic/*.svg "$art"/vengeance/*.svg "$art"/vengeance/*.png
fi

for source in "$@"; do
    relative="${source#"$art"/}"
    name="${relative%.*}"
    case "$source" in
        *.svg) rsvg-convert -w 1200 "$source" -o "$large" ;;
        *) cp "$source" "$large" ;;
    esac
    magick "$large" -filter Lanczos -resize 300x -strip "$public/$name.png"
    magick "$large" -filter Lanczos -resize 160x -strip "$public/$name-160.png"
    echo "$name"
done
