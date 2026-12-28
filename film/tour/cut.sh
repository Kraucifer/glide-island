#!/bin/sh
# Cuts the films into the pictures of the README: sh film/tour/cut.sh en|ru
set -e
l=${1:-en}; in=film/out/tour-$l.mp4; to=docs/media
mkdir -p $to
clip() { ffmpeg -y -v error -ss "$2" -t "$3" -i $in -vf "fps=20,scale=960:-2:flags=lanczos" -an -c:v libwebp_anim -quality 66 -compression_level 4 -loop 0 "$to/$1-$l.webp"; }
clip island 4.3 9.2 &
clip looks 13.7 7.4 &
clip start 21.3 6.2 &
clip tasks 27.7 7.0 &
clip magnifier 34.9 7.2 &
clip snip 42.3 10.0 &
clip clean 52.5 5.8 &
clip widgets 58.5 6.6 &
ffmpeg -y -v error -i $in -c:v libx264 -preset slow -crf 27 -pix_fmt yuv420p -movflags +faststart -an "$to/tour-$l.mp4" &
wait
# The top of the page: the best second or two of every scene.
if [ "$l" = en ]; then
    keep="between(t,0.7,3.2)+between(t,6.4,8.6)+between(t,14.9,19.6)+between(t,23.6,25.6)+between(t,29.6,32.2)+between(t,36.7,40.2)+between(t,46.0,51.2)+between(t,55.0,57.2)+between(t,67.2,69.8)"
    ffmpeg -y -v error -i $in -vf "select='$keep',setpts=N/30/TB,fps=20,scale=1200:-2:flags=lanczos" -an -c:v libwebp_anim -quality 66 -compression_level 4 -loop 0 "$to/glide-island.webp"
fi
