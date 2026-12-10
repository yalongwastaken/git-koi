#!/usr/bin/env bash
set -euo pipefail

# Replace whatever sits between the README's start and end marker lines with
# koi-line.txt. Each marker must be a whole line, once; a line ending in a carriage
# return still counts, and the new line keeps the start marker's line ending. A README
# with any other arrangement of markers is left untouched and the step fails.
START_MARKER='<!-- koi-line:start -->'
END_MARKER='<!-- koi-line:end -->'

KOI_LINE=$(cat "$KOI_OUTPUT_DIR/koi-line.txt")
export KOI_LINE

if ! awk -v start_marker="$START_MARKER" -v end_marker="$END_MARKER" '
  { marker_text = $0; sub(/\r$/, "", marker_text) }
  marker_text == start_marker { start_count++; start_lines = start_lines " " NR; start_line = NR }
  marker_text == end_marker   { end_count++; end_lines = end_lines " " NR; end_line = NR }
  END {
    if (start_count == 0) { print "no line is exactly " start_marker > "/dev/stderr"; exit 1 }
    if (end_count == 0)   { print "no line is exactly " end_marker > "/dev/stderr"; exit 1 }
    if (start_count > 1)  { print start_marker " is on more than one line:" start_lines > "/dev/stderr"; exit 1 }
    if (end_count > 1)    { print end_marker " is on more than one line:" end_lines > "/dev/stderr"; exit 1 }
    if (end_line < start_line) {
      print end_marker " on line " end_line " comes before " start_marker " on line " start_line > "/dev/stderr"
      exit 1
    }
  }
' "$KOI_README_PATH"; then
  exit 1
fi

awk -v start_marker="$START_MARKER" -v end_marker="$END_MARKER" '
  { marker_text = $0; line_ending = sub(/\r$/, "", marker_text) ? "\r" : "" }
  marker_text == start_marker { print; print ENVIRON["KOI_LINE"] line_ending; in_section = 1; next }
  marker_text == end_marker   { in_section = 0 }
  !in_section { print }
' "$KOI_README_PATH" > "$KOI_README_PATH.tmp" \
  && mv "$KOI_README_PATH.tmp" "$KOI_README_PATH"
