# Changelog

Notable changes to this project are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project
follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.1.1] - 2026-12-27

### Fixed

- `git-koi collect --output FILE` and `git-koi render` now create their own
  temporary files beside the outputs. They leave unrelated files and symbolic
  links at the old `NAME.tmp` paths untouched (#143).
- The Action leaves unrelated files and symbolic links at the old `NAME.tmp`
  path untouched when updating the README. It preserves the README's read,
  write, and execute permissions (#172).

## [1.1.0] - 2026-12-26

### Added

- `git-koi render` writes `koi-line.txt` to the output directory: one line
  describing the day's koi, such as "cruise today · 13-week streak · 5,212
  contributions". The streak segment is omitted when no streak is active. The
  Action's new `readme-path` input patches that line into a README between
  `<!-- koi-line:start -->` and `<!-- koi-line:end -->` markers; leave it empty
  (the default) to skip the README update (#101).
- `git-koi render --size WIDTHxHEIGHT` draws the koi in a pond of any size, each
  side at least 256 native pixels and the area at most 2048 by 256, and
  `--scale N` exports it at 1 through 4 pixels per native pixel instead of 2. In
  a pond that is not square the koi usually swims a new track each day, an oval
  or a figure-eight swum either way round, with loop-the-loops and S-wiggles; in
  a nearly square pond it may repeat one path instead. A longer track makes a
  longer loop, at a pace usually faster than in the default pond, most of all
  for a large koi. A large koi whose track would carry it to the pond's edge
  swims the next of the day's tracks that keeps it inside, or circles the center
  (#78). Without the options, the pond and scale are as before. The Action takes
  them as the `size` and `scale` inputs, and the library as `pond::PondSize`,
  `render::SwimLoop`, `output::ExportScale`, and the `_scaled` encoders.
- `git-koi render` takes its options in any order. `--body` used to be accepted
  only after `--output-dir`.
- The Action runs on Windows runners, downloading and checking the release's
  `.zip` (#36).
- The library names its bodies and behaviors: `coat::KoiBody::ALL` and
  `behavior::Behavior::ALL` list them, and both read and write their names
  (#82).
- The library's `history::LanguageColor` implements `FromStr`, so
  `"#dea584".parse()` reads a color. `TryFrom<&str>` still works.

### Changed

- Markings can land anywhere on the body. Language patches, spots, and gin-rin
  glints reach from the nose to the tail, blue patches can cover the head, and
  the Asagi body carries its scale net to the nose instead of a white head.
  Patches no longer lean toward a variety's classic layout, such as Kohaku
  plates, Shiro Utsuri lightning, Asagi sides, or a solid yellow or orange coat,
  so koi led by yellow or orange show more white. The sheen band and the fin
  marks are unchanged (#71, #110).
- `git-koi render` prints nothing when it succeeds. The line it printed named
  the behavior, date, and body, which `preview.html` already shows (#43).
- `git-koi render` is faster, from about 1.8 times for a small koi to about 1.2
  times for a fully grown one: the coat is worked out once per loop instead of
  once per frame (#79).
- When `gh` fails, `git-koi collect` prints `gh`'s own message without adding a
  sign-in hint, so a mistyped login reads as `gh`'s "Could not resolve to a
  User…" (#76).
- `git-koi render` encodes each frame before drawing the next, so it no longer
  keeps all the uncompressed frames in memory. It still buffers the encoded GIF
  (#80).
- `git-koi render` refuses an empty `--output-dir` as invalid usage. It used to
  write its files into the current directory (#150).

### Fixed

- The library's GIF encoder no longer panics on the 9,831st frame of a long
  animation.
- The largest koi keeps a clear pixel from the edge while it rests, deeply or
  lightly, or feeds; its open mouth used to reach the edge of the frame (#78).
- When GitHub's contribution calendar has a gap before the last reported day or
  gives conflicting counts for the same day, `git-koi collect` now asks you to
  try again (#56).
- A `git-koi render` that fails while writing its files, on a full disk for
  example, keeps every previous file instead of leaving the new GIF beside the
  old still and preview (#77).
- `git-koi collect` exits quietly when standard output closes early, as in
  `git-koi collect LOGIN | head`, instead of printing a broken pipe error and
  exiting 1 (#147).
- `git-koi render` reads a snapshot that Windows PowerShell saved from
  `git-koi collect`'s standard output: UTF-16 from `>`, or UTF-8 after a
  byte-order mark from `Out-File -Encoding utf8`. It failed with "stream did not
  contain valid UTF-8" or "expected value at line 1 column 1" (#153).
- When `git-koi render` refuses a `--body`, `--size`, or `--scale` value, it
  prints the reason and points to `--help`. It used to print only the usage text
  (#142).

### Security

- The Action runs the downloaded binary only after GitHub's attestation shows
  this repository's release workflow built it from the version's tag, and it
  always downloads from this repository, whatever `Cargo.toml` names. Releases
  are published immutable, and the crate is published only from a protected
  environment (#57, #58, #59).

## [1.0.2] - 2026-10-31

### Fixed

- `git-koi collect` requests again any contribution days GitHub leaves out of an
  answer, instead of failing with "missing contribution date". GitHub left out
  days for some accounts whose history crosses a February 29 (#52).

## [1.0.1] - 2026-10-28

### Changed

- The Action is listed as `git-profile-koi`, since a GitHub user already holds
  the name `git-koi`, and its description fits the Marketplace limit.

## [1.0.0] - 2026-10-28

### Added

- `git-koi collect`, which gathers an account's public snapshot through the
  GitHub CLI, and `--help` and `--version` on the command.
- `git-koi render`, which draws the day's koi as a looping GIF, a still PNG, and
  a preview page, in six bodies.
- A GitHub Action that downloads the release binary and runs both inside a
  profile repository's workflow.
- The `git-koi` library: account history, koi development, behavior, motion,
  markings, rendering, and encoding.

[Unreleased]: https://github.com/yalongwastaken/git-koi/compare/v1.1.1...HEAD
[1.1.1]: https://github.com/yalongwastaken/git-koi/compare/v1.1.0...v1.1.1
[1.1.0]: https://github.com/yalongwastaken/git-koi/compare/v1.0.2...v1.1.0
[1.0.2]: https://github.com/yalongwastaken/git-koi/compare/v1.0.1...v1.0.2
[1.0.1]: https://github.com/yalongwastaken/git-koi/compare/v1.0.0...v1.0.1
[1.0.0]: https://github.com/yalongwastaken/git-koi/releases/tag/v1.0.0
