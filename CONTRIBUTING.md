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

The workflow checks the tag against the manifest and the changelog, builds the
binaries for Linux, macOS, and Windows, attests each archive's build provenance,
verifies each archive with the script the Action uses, and publishes the GitHub
Release with the changelog section as its notes. An archive that cannot be
verified stops the run before it creates or publishes a release. If the cause
was temporary, rerun all jobs; otherwise delete the tag and any draft release,
merge a fix, and push the tag again. The workflow drafts the release, uploads
the assets, and only then publishes it, because releases are immutable: once
published, neither the assets nor the tag can change, so a broken release is
fixed by the next version, never in place. It then runs the Action against that
release, which checks the attestation. Only once that passes does the `release`
environment, after approval, publish the crate through crates.io trusted
publishing, which cannot be undone, and only then is the major tag moved, so the
Action follows the release. Every step skips what already exists, so rerunning a
failed release is safe. The Action downloads the release whose version its own
`Cargo.toml` names, so reference it at a release tag, the major tag, or the
commit of either; a commit between releases may need files the named release
lacks.

## Issues and Security

Open bugs and feature requests through the issue forms. Report vulnerabilities
privately as [SECURITY.md](SECURITY.md) describes, never in a public issue.

## Code of Conduct

This project follows the [Contributor Covenant](CODE_OF_CONDUCT.md).
