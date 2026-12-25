#!/usr/bin/env bash
set -euo pipefail

# Check that a release archive was built by this repository's release workflow from
# its version's tag, on a GitHub-hosted runner, and is intact. The release workflow
# checks every archive with this before publishing, and the Action before running one.
# Usage: verify-archive.sh ARCHIVE VERSION, with ARCHIVE.sigstore.json beside ARCHIVE.
#
# The attestation's signature is what is trusted, not where the bundle came from, and
# reading it from disk needs neither the attestation API nor any token permission.
archive=$1
version=$2
# Written here rather than read from Cargo.toml, so a change to the crate's metadata
# cannot send the verification anywhere else.
repository=yalongwastaken/git-koi

if ! gh attestation verify "$archive" --bundle "$archive.sigstore.json" --repo "$repository" \
  --signer-workflow "$repository/.github/workflows/release.yml" \
  --source-ref "refs/tags/v$version" --deny-self-hosted-runners > /dev/null; then
  echo "could not verify that $archive was built by $repository's release workflow from v$version" >&2
  exit 1
fi
