#!/usr/bin/env bash
# Export a .pptx to an MP4 with PowerPoint for Mac itself, so Morph, effects, timings and sounds
# render as PowerPoint plays them.
#
#   scripts/video/export-movie.sh <deck.pptx> [<out.mp4>]
#
# PowerPoint is sandboxed and only writes where it has been granted access. The deck is copied to
# $MOVIE_DIR/$MOVIE_NAME.pptx and exported next to it as $MOVIE_NAME.mp4, then copied to <out.mp4>
# when one is given. Grant that file or folder once, in the Grant File Access dialog PowerPoint
# shows the first time, and keep using the same path. The defaults are the path granted on the
# machine that made the cookbook films.
#
#   MOVIE_DIR      default /tmp/ev-mp4c
#   MOVIE_NAME     default escape-velocity
#   MOVIE_TIMEOUT  seconds, default 2700
#
# Safety: it refuses to start while PowerPoint has any presentation open, acts only on the
# presentation it opened (checked by name), and closes only that one, without saving.
# It prints one of DONE, FAILED, REFUSED or TIMEOUT, and exits 0, 1, 2 or 3.
set -u

here="$(cd "$(dirname "$0")" && pwd)"
src="${1:?usage: export-movie.sh <deck.pptx> [<out.mp4>]}"
dest="${2:-}"
dir="${MOVIE_DIR:-/tmp/ev-mp4c}"
name="${MOVIE_NAME:-escape-velocity}"
limit="${MOVIE_TIMEOUT:-2700}"
pptx="$dir/$name.pptx"
out="$dir/$name.mp4"

open_count="$(osascript -e 'tell application "Microsoft PowerPoint" to count presentations')"
if [ "$open_count" != "0" ]; then
  echo "REFUSED: PowerPoint has presentations open"
  exit 2
fi
mkdir -p "$dir"
rm -f "$out"
cp "$src" "$pptx" || { echo "FAILED: could not copy the deck to $pptx"; exit 1; }

close_mine() {
  osascript "$here/close-presentation.applescript" "$pptx" >/dev/null 2>&1
}

start=$(date +%s)
osascript "$here/export-movie.applescript" "$pptx" "$name.pptx" "$out" >/dev/null ||
  { echo "FAILED to start"; exit 1; }

# PowerPoint writes the movie in place. It is finished once the file has stopped growing for four
# polls and PowerPoint is idle; a file that appears and then disappears means the export failed.
seen=0; last=-1; same=0
while [ $(($(date +%s) - start)) -lt "$limit" ]; do
  sleep 5
  if [ -e "$out" ]; then seen=1; size=$(stat -f %z "$out"); else size=-1; fi
  if [ "$seen" = 1 ] && [ "$size" = -1 ]; then
    echo "FAILED after $(($(date +%s) - start)) s (output removed)"
    close_mine
    exit 1
  fi
  if [ "$size" -gt 0 ] && [ "$size" = "$last" ]; then same=$((same + 1)); else same=0; fi
  last=$size
  cpu=$(ps -o %cpu= -p "$(pgrep -x 'Microsoft PowerPoint')" | awk '{printf "%d", $1}')
  if [ "$same" -ge 4 ] && [ "$cpu" -lt 5 ]; then
    echo "DONE after $(($(date +%s) - start)) s, $size bytes: $out"
    close_mine
    if [ -n "$dest" ]; then cp "$out" "$dest" && echo "copied to $dest"; fi
    exit 0
  fi
done
echo "TIMEOUT"
exit 3
