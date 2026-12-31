# The film

Half a minute about Smooth, and a short silent loop for the top of a page. Everything you see is drawn by code:
the program paints its own views (`smooth --render layers`), and `src/stage.py` puts them on glass.

## Building it

You need Git Bash, Python with `numpy scipy pillow moderngl soundfile playwright`, ffmpeg, Edge and a graphics card.
Save the music as `film/audio/kv-pool.mp3`, then:

```sh
cargo build --release
sh film/build.sh
```

The result is in `film/out`, and the loop also becomes `docs/images/banner.webp`. A look at a part of it takes seconds:

```sh
python film/src/still.py a.png 960 2 1.0 b4.2 b17        # single frames; b4.2 is the beat 4.2
python film/src/proxy.py a.mp4 1280 6 b16 b28 film/audio/master.wav
```

## Where things are

- `src/film.py`: the shots, from the first to the last. Times are beats of the music, 129 to the minute.
- `src/stage.py`: the camera, the glass, the words, light and exposure. Movement uses the springs of `crates/motion`.
- `src/silk.glsl`: the wallpapers.
- `src/sound.py`: clicks, pops and air, all made from noise and sines. `src/music.py` edits the music.
- `win/w.html`: the made-up windows.

## What is staged

The views are the real ones with made-up data. The camera, the light, the colour that spreads in a ring and the way the islands
pour out of the pill are the film's. The windows, their owners and the messages do not exist.

## Music

"Pool" by KV | https://www.youtube.com/c/KVmusicprod
Royalty Free Music by https://www.free-stock-music.com/kv-pool.html
Creative Commons Attribution 4.0 International (CC BY 4.0), https://creativecommons.org/licenses/by/4.0/

Shortened: bars 7–15, 30–33 and 70 to the end. The credit has to go wherever the film goes.

## The tour of Glide Island

`tour` is the film of the modification: the same idea, drawn on a canvas by Edge without the graphics card. It needs Git Bash, node, ffmpeg and Edge.

```sh
cargo build --release
sh film/tour/layers.sh en                                   # the program paints its views
node film/tour/make.mjs film film/out/tour-en.mp4 en        # all of it, or: … en 12.5 16
node film/tour/make.mjs still film/out/a.jpg en 12.5,40     # single frames
sh film/tour/cut.sh en                                      # the pictures of the README
```

`FILM=short` before `node` makes the short film (`film/out/short-en.mp4`), `FILM=snip` the one about screenshots (`film/out/snip-en.mp4`); `cut.sh` wants all three.
`FILM=reel` makes a quarter of a minute for posts: `FILM=reel node film/tour/make.mjs film film/out/reel-en.mp4 en 0 15 60`.
`make.mjs times - en` says when every scene begins. The sign of the program comes from `crates/shell/res/signs.bin`; `film/tour/logo.py` writes it as `logo.svg`.

`en` can be `ru`. The scenes and their times are in `tour/tour.js`. All names, messages and devices in it are made up.
