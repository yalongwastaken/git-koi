#!/usr/bin/env bash
set -euo pipefail

# Unpack a release archive into the current directory. The build checks its own
# archive here. The Action verifies the downloaded archive before calling this.
archive=$1
case "$archive" in
  # Git Bash can have a different tar on PATH. Windows ships one that reads ZIP.
  *.zip) "$SYSTEMROOT/System32/tar.exe" -xf "$archive" ;;
  *.tar.gz) tar -xzf "$archive" ;;
  *)
    echo "unsupported archive: $archive" >&2
    exit 1
    ;;
esac
