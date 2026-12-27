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

# Keep the failed command's status even if cleanup also fails.
fail() {
	local status=$?
	printf 'failed to %s\n' "$1" >&2
	exit "$status"
}

# mktemp creates a private file. Restore the README's permissions after writing.
if [[ $OSTYPE == darwin* ]]; then
	readme_mode=$(stat -Lf '%OLp' "$KOI_README_PATH")
else
	readme_mode=$(stat -Lc '%a' -- "$KOI_README_PATH")
fi

readme_directory=$(dirname -- "$KOI_README_PATH")
temporary=$(mktemp -- "$readme_directory/.git-koi-XXXXXXXX") ||
	fail "create a temporary file for $KOI_README_PATH"
trap 'rm -f -- "$temporary" || :' EXIT

awk -v start_marker="$START_MARKER" -v end_marker="$END_MARKER" '
  { marker_text = $0; line_ending = sub(/\r$/, "", marker_text) ? "\r" : "" }
  marker_text == start_marker { print; print ENVIRON["KOI_LINE"] line_ending; in_section = 1; next }
  marker_text == end_marker   { in_section = 0 }
  !in_section { print }
' "$KOI_README_PATH" >"$temporary" || fail "write $temporary"

chmod -- "$readme_mode" "$temporary" || fail "set permissions on $temporary"
mv -f -- "$temporary" "$KOI_README_PATH" || fail "replace $KOI_README_PATH"
trap - EXIT
