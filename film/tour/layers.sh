#!/bin/sh
# Lets the program paint its views for the tour. In Git Bash, in the root of the repository: sh film/tour/layers.sh en
set -e
lang=${1:-en}
app=${APP:-./target/release/glide-island.exe}
to=film/layers/tour-$lang
mkdir -p "$to"
export SMOOTH_ROUND=capsule SMOOTH_AIR=airy
[ "$lang" = en ] && word= || word=$lang
layers() { name=$1; shift; "$app" --render layers "$(cygpath -w "$to/$name")" scale=3 $word "$@"; }
pills="bar pill-music pill-toast pill-timer:590"
layers violet accent=#8b7bff $pills charge-color home start quick calendar clips "search:t" "search:ti" "search:tim" "search:time" "search:timer" \
    "search:timer " "search:timer 1" "search:timer 10" widget-system widget-system-find weather-big widget-charge-color settings-clean settings-look switcher:1 planner-note planner-reminders bar-upright widget-system-held-0 widget-system-held-1 widget-system-held \
    start-make-edit start-make-name-0 start-make-name-1 start-make-name-2 start-make-name-3 start-make-name-4 start-make-name-5 start-make-name-6 start-make-named \
    start-make-tinted start-make-none-away start-make-none-over start-make-one start-make-one-away start-make-one-over \
    start-make-two start-make-done menu-make &
layers coral accent=#ff7d5c $pills start quick calendar &
layers mint accent=#2fd0b0 $pills start quick calendar &
layers light light accent=#7a5af0 $pills start quick calendar &
layers tile accent=#8b7bff start-make-none-tile start-make-one-tile &
# The same panel with every radius there is on the slider.
for from in 4 16 28; do
    for r in 0 2 4 6 8 10; do
        r=$((from + r)); [ $r -gt 36 ] || SMOOTH_RADIUS=$r SMOOTH_ROUND= layers round$r accent=#8b7bff quick
    done &
done
node film/tour/make.mjs desk "$to/desk.png" "$lang"
wait
# One more mark on every picture: marker, arrow, box, oval, number, blur, words.
i=0
for marks in "" 1 12 123 1234 12345 123456 1234568; do
    "$app" --check-snip "$to/snip$i.png" "$to/desk.png" "file-$marks,big" "$lang"
    i=$((i + 1))
done
# What opens over the tools.
for tool in "colour 1234568,colour" "layers 1234568,layers" "layer3 1234568,layers,layer3" "seek 1234568,seek" "read 1234568,read" "hint 1234,hint-blur"; do
    set -- $tool; "$app" --check-snip "$to/tool-$1.png" "$to/desk.png" "file-$2,big" "$lang" &
done
wait
# Then words are chosen in it: the line lights up, and one word after another is taken.
if [ "$lang" = ru ]; then set -- Бесплатная отмена до пятницы; else set -- Free cancellation until Friday; fi
first=$1
"$app" --check-snip "$to/pick0.png" "$to/desk.png" "file-1234568,pick-over,words-$first,big" "$lang"
i=1
for w in "$@"; do
    "$app" --check-snip "$to/pick$i.png" "$to/desk.png" "file-1234568,pick,words-$first-$w,big" "$lang"
    i=$((i + 1))
done
