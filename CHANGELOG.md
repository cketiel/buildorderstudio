# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-04

First version.

### Added

- Replay reader for every version: classic up to 1.16 (PKWARE DCL), Remastered 1.18–1.20 (zlib) and
  1.21+ (`seRS`), checked against screp on a 31-replay corpus.
- Build order extraction with heuristics for full queues, missing larvae or supply, repeated
  placements and cancelled orders.
- Shared timeline and separate column views, filters, time limit, zoom and order details on hover.
- English and Spanish interface, chosen from the Windows display language or `--lang`.
- Single executable of about 750 KB with its own icon and version information.

[Unreleased]: https://github.com/cketiel/buildbase/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/cketiel/buildbase/releases/tag/v0.1.0
