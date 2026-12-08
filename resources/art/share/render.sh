#!/usr/bin/env bash
# Renders share.html into the image link previews and search results show for the site.
#
# Needs Google Chrome and ImageMagick. Usage: resources/art/share/render.sh
set -euo pipefail

art="$(cd "$(dirname "$0")" && pwd)"
public="$art/../../../public/assets"
chrome="${CHROME:-/Applications/Google Chrome.app/Contents/MacOS/Google Chrome}"
work="$(mktemp -d)"
shot="$work/share.png"
trap 'rm -rf "$work"' EXIT

"$chrome" --headless --disable-gpu --hide-scrollbars --allow-file-access-from-files \
    --window-size=1200,630 --virtual-time-budget=5000 --screenshot="$shot" "file://$art/share.html" 2>/dev/null

# Chat apps skip previews over a few hundred kilobytes, so the photo-like felt ships as a JPEG.
magick "$shot" -strip -quality 86 -sampling-factor 4:2:0 "$public/share.jpg"
echo "$public/share.jpg"
