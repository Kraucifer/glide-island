#!/bin/sh
# Cuts the films into the pictures of the README: sh film/tour/cut.sh en|ru
set -e
l=${1:-en}; in=film/out/tour-$l.mp4; [ "$l" = en ] && top=glide-island || top=glide-island-$l; to=docs/media
mkdir -p $to
node film/tour/make.mjs times - $l > film/out/times-$l.txt
# The start and the length of a scene; the first and the last moments belong to its neighbours.
clip() {
    set -- "$1" $(awk -v a="$2" -v b="$3" '$1 == a {s = $2} $1 == b {e = $2 + $3} END {print s + .1, e - s - .2}' film/out/times-$l.txt)
    ffmpeg -y -v error -ss "$2" -t "$3" -i $in -vf "fps=20,scale=960:-2:flags=lanczos" -an -c:v libwebp_anim -quality 62 -compression_level 4 -loop 0 "$to/$1-$l.webp"
}
clip island island island & clip groups groups apart & clip edges edges hide & clip looks looks looks & clip shape shape shape &
wait
clip signs signs signs & clip start start start & clip bento bento bento & clip notes notes notes & clip clips clips clips &
wait
clip tasks tasks tasks & clip magnifier magnifier magnifier & clip snip snip snip & clip clean clean clean & clip widgets widgets widgets &
wait
for f in tour short snip-film; do
    ffmpeg -y -v error -i film/out/${f%-film}-$l.mp4 -c:v libx264 -preset slow -crf 26 -pix_fmt yuv420p -movflags +faststart -an "$to/$f-$l.mp4" &
done
wait
# The top of the page: the best second or two of every scene.
keep=$(awk '{at[$1] = $2} END {n = split("intro 1 4 island 2.5 4.6 groups 3.2 5.6 edges 1 4.2 hide 1.7 2.9 looks 1.6 5.4 shape 0.9 5.6 signs 1.2 5.2 start 2.2 4 snip 3.6 6 end 2 4.4", w, " ")
    for (i = 1; i < n; i += 3) printf "%sbetween(t,%.2f,%.2f)", (i > 1 ? "+" : ""), (at[w[i]] + w[i + 1]), (at[w[i]] + w[i + 2])}' film/out/times-$l.txt)
ffmpeg -y -v error -i $in -vf "select='$keep',setpts=N/30/TB,fps=20,scale=1200:-2:flags=lanczos" -an -c:v libwebp_anim -quality 60 -compression_level 4 -loop 0 "$to/$top.webp"
