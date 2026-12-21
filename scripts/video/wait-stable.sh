#!/usr/bin/env bash
# Wait until a file is non-empty and its size has not changed for six polls, 30 s apart.
#
#   scripts/video/wait-stable.sh <file>
#
# Useful when PowerPoint was asked to export by hand. Exits 0 when stable, 1 after three hours.
f="${1:?usage: wait-stable.sh <file>}"
last=-1; same=0; start=$(date +%s)
while :; do
  s=$(stat -f %z "$f" 2>/dev/null || echo 0)
  if [ "$s" -gt 0 ] && [ "$s" -eq "$last" ]; then same=$((same + 1)); else same=0; fi
  last=$s
  [ "$same" -ge 6 ] && { echo "stable at $s bytes after $(($(date +%s) - start)) s"; exit 0; }
  [ $(($(date +%s) - start)) -gt 10800 ] && { echo "timeout, size $s"; exit 1; }
  sleep 30
done
