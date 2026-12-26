# Contributing

Thanks for helping. This page says how to build the project, how to check a
change, and what a pull request looks like.

## Requirements

- [rustup](https://rustup.rs), which installs the Rust version pinned in
  [rust-toolchain.toml](rust-toolchain.toml), with rustfmt and Clippy.
- Node.js, which runs Prettier for documentation and configuration files.
- The [GitHub CLI](https://cli.github.com), authenticated, to run
  `git-koi collect` against a real account.

## Build

```sh
cargo build --release --locked
./target/release/git-koi --help
```

`--locked` keeps `Cargo.lock` as committed.

## Gates

Every pull request passes seven checks. On the pinned Rust, run rustfmt, Clippy
with warnings denied, the tests, a release build, and rustdoc with warnings
denied. Run Prettier over the whole tree and check all targets with
`cargo check --locked --all-targets` on the minimum Rust version specified in
`Cargo.toml`. The exact commands live in the CI workflow,
[.github/workflows/ci.yml](.github/workflows/ci.yml); run them locally before
pushing. To fix formatting rather than check it:

```sh
cargo fmt --all
npx prettier@3.9.10 --write .
```

## Pull Requests

- One topic per pull request. Independent changes travel separately.
- The commit subject is `area: lowercase imperative phrase stating the change`,
  where the area is the module or workflow, such as `render:` or `ci:`. The body
  says why in a few lines.
- Tests sit at public boundaries and fail under the bug they name. They do not
  pin incidental details.
- Documentation changes with the behavior it describes: doc comments, the
  README, and the guide in `docs/`. A change a user would notice gets a line
  under Unreleased in [CHANGELOG.md](CHANGELOG.md).
- Formatting changes touch only the lines the change touches.

## Reviewing Rendering Changes

The koi library shows every body across growth samples, language mixes, and
streak marks, as transparent PNG and SVG pairs plus light and dark comparison
sheets. Generate it from the repository root, then open `library/README.md`; Git
ignores the generated files, and CI attaches a fresh library to every pull
request as the `koi-library` artifact.

```sh
cargo run --release --locked --example generate-library -- library
```

When a change alters how the koi looks, copy `library/bodies-light.png` and
`library/bodies-dark.png` into `docs/` so the README's sheet matches the code.
The koi library workflow fails until they match.

## Releasing

A release is a version tag, and the release workflow does the rest.

1. Set `version` in [Cargo.toml](Cargo.toml) and run `cargo build --offline` so
   `Cargo.lock` follows; `--locked` would refuse to change it. Move the
   Unreleased entries in [CHANGELOG.md](CHANGELOG.md) under a heading for the
   version with the day's date, and keep the link references at the bottom
   current.
2. Merge that through a pull request, then tag the merge commit `vX.Y.Z` and
   push the tag. A tag ruleset lets only the repository's admin create, move, or
   delete `v*` tags, so the admin cuts releases.
3. Approve the `release` environment's deployment when the workflow asks.
4. Move the major tag, such as `v1`, with the command the workflow's summary
   gives.

The workflow checks the tag against the manifest and the changelog. Each build
runner uses [the Action's extraction script](scripts/unpack-archive.sh) to
unpack its archive into an empty directory. It compares the extracted binary
byte for byte with the one it built. Linux and macOS also check execute
permission. The workflow then attests each archive's build provenance and checks
it with [the Action's verification script](scripts/verify-archive.sh).

These checks must pass before the workflow creates a release. For a temporary
failure, rerun all jobs. If the code needs a fix and the release is still
unpublished, delete the tag and any draft release, merge the fix, and push the
tag again.

The workflow drafts the release with the changelog section as its notes, uploads
the assets, and then publishes it. Publication locks the assets and the tag, so
fixing a broken release requires a new version. The workflow runs the Action on
Linux and Windows against the published release. Once both checks pass, the
`release` environment waits for approval to publish the crate through crates.io
trusted publishing. This cannot be undone. Move the major tag only after the
crate is published. Reruns skip publication of an existing GitHub release or
crate version.

The Action downloads the release named in its own `Cargo.toml`. Reference it at
a release tag, the major tag, or the commit of either. A commit between releases
may need files the named release lacks.

## Issues and Security

Open bugs and feature requests through the issue forms. Report vulnerabilities
privately as [SECURITY.md](SECURITY.md) describes, never in a public issue.

## Code of Conduct

This project follows the [Contributor Covenant](CODE_OF_CONDUCT.md).
