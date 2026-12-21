#!/bin/bash
# Run the PowerPoint columns of the template contract matrix (CONTRACT.md) on a built probe deck.
#
#   powerpoint_probe.sh probe-rev1.pptx fixture-rev1.potx fixture-rev2.potx OUTDIR
#
# Needs PowerPoint for Mac and pdftoppm. Works only on copies inside PowerPoint's own container
# (no file-access grants needed), refuses to start while any presentation is open, and closes only
# the documents it opened. For each operation it writes OUTDIR/<op>.pptx (as PowerPoint saved it),
# OUTDIR/<op>.txt (measure.py) and OUTDIR/<op>/s-NN.png (rendered by PowerPoint).
#
# Operations:
#   render     open and save unchanged
#   master     the master edited in XML (title 28 -> 32 pt, accent1 and accent3, major font), then
#              rendered by PowerPoint: what inherits from the master and theme
#   layout     Change Layout: slide 1 -> the Dark master's Title and Content, slide 2 -> Title Only
#              (no content slot), slide 3 -> Two Pictures (two slots of one type), slide 4 -> Accent
#              Band, slide 7 -> Title and Content, slide 10 -> Title and Content
#   theme      Design > Browse for Themes with fixture-rev2.potx (apply template)
#   reset      a copy for Reset Slide by hand (PowerPoint's AppleScript has no Reset Slide)
set -u
SRC="$1"; REV1="$2"; REV2="$3"; OUT="$4"
HERE="$(cd "$(dirname "$0")" && pwd)"
C=~/Library/Containers/com.microsoft.Powerpoint/Data/Documents/presentlib-contract
mkdir -p "$C" "$OUT"
hfs() { osascript -e "return (POSIX file \"$1\") as text"; }

OPEN=$(timeout 20 osascript -e 'tell application "Microsoft PowerPoint" to return count of presentations')
if [ "$OPEN" != "0" ]; then echo "ABORT: $OPEN presentation(s) open in PowerPoint; close them first"; exit 2; fi

# The master edit, in XML: what a user changing the master and theme would leave in the file.
python3 -I - "$SRC" "$C/master-src.pptx" <<'PY'
import sys, zipfile
src, dst = sys.argv[1:3]
zin = zipfile.ZipFile(src)
with zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED) as zout:
    for item in zin.infolist():
        data = zin.read(item.filename)
        if item.filename == "ppt/slideMasters/slideMaster1.xml":
            text = data.decode()
            head, sep, tail = text.partition("<p:titleStyle>")
            data = (head + sep + tail.replace('sz="2800"', 'sz="3200"', 1)).encode()
        elif item.filename == "ppt/theme/theme1.xml":
            data = (data.decode().replace('<a:accent1><a:srgbClr val="0B6E99"/>', '<a:accent1><a:srgbClr val="7A3E9D"/>')
                    .replace('<a:accent3><a:srgbClr val="1F3A5F"/>', '<a:accent3><a:srgbClr val="2E8B57"/>')
                    .replace('<a:majorFont><a:latin typeface="Arial"/>', '<a:majorFont><a:latin typeface="Trebuchet MS"/>')).encode()
        zout.writestr(item, data)
PY
for op in render layout theme reset; do cp "$SRC" "$C/$op-src.pptx"; done
cp "$REV2" "$C/fixture-rev2.potx"

run_op() {
  local op="$1" body="$2"
  rm -f "$C/$op.pptx" "$C/$op.pdf"
  timeout 240 osascript <<OSA || echo "  $op: AppleScript failed"
tell application "Microsoft PowerPoint"
  open "$(hfs "$C/$op-src.pptx")"
  delay 5
  set p to presentation "$op-src.pptx"
  $body
  save p in "$(hfs "$C/$op.pptx")" as save as Open XML presentation
  delay 2
  set p to presentation "$op.pptx"
  save p in "$(hfs "$C/$op.pdf")" as save as PDF
  delay 2
  close p saving no
end tell
OSA
  if [ -f "$C/$op.pptx" ]; then
    cp "$C/$op.pptx" "$OUT/$op.pptx"
    python3 -I "$HERE/measure.py" "$OUT/$op.pptx" > "$OUT/$op.txt"
  fi
  if [ -f "$C/$op.pdf" ]; then
    mkdir -p "$OUT/$op"; rm -f "$OUT/$op"/s-*.png
    pdftoppm -r 54 -png "$C/$op.pdf" "$OUT/$op/s"
    echo "  $op: $(ls "$OUT/$op" | grep -c '^s-') slides"
  else
    echo "  $op: no PDF written"
  fi
}

run_op render "-- unchanged"
run_op master "-- edited in XML before opening"
run_op layout "
  set darkLayout to custom layout of slide 8 of p
  set custom layout of slide 1 of p to darkLayout
  set custom layout of slide 2 of p to custom layout 5 of slide master of p
  set custom layout of slide 3 of p to custom layout 4 of slide master of p
  set custom layout of slide 4 of p to custom layout 7 of slide master of p
  set custom layout of slide 7 of p to custom layout 2 of slide master of p
  set custom layout of slide 10 of p to custom layout 2 of slide master of p"
run_op theme "
  apply template p file name \"$(hfs "$C/fixture-rev2.potx")\"
  delay 3"
cp "$SRC" "$OUT/reset-by-hand.pptx"
echo "reset: open $OUT/reset-by-hand.pptx, select every slide, Home > Reset, save as reset.pptx in $OUT"
