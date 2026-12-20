# Changelog

This changelog follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
The project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.2.0] - 2026-12-20

### Changed

- `chain_if` and `chain_if_else` now call `into_iter()` on the selected input before returning. Side effects in `into_iter()` can run even if the chain is never consumed. Use `chain_if_lazy` or `chain_if_else_lazy` to defer construction until the tail is first accessed.
- Eager and lazy tails may retain an exhausted fused iterator until the tail is dropped. This can delay the release of resources held by that iterator.
- The `Debug` output of `ChainIfTail` and `ChainIfLazyTail` has changed.
- Eager tails use the selected iterator's `size_hint()` immediately. This can avoid reallocations when collecting into a `Vec`.
- Eager tails require only the resulting iterator to implement `Clone` or `Debug` for the corresponding trait implementation.
- Eager and lazy tails store fewer iterator slots. See the [benchmark report](https://github.com/Imagination12357/chain-if/blob/caef9be/benchmarks/tail-experiment.md) for measured sizes and timings.

## [0.1.0] - 2026-10-22

### Added

- Added `ChainIfExt` with `chain_if`, `chain_if_else`, and their lazy variants for conditional iterator chaining.

[0.2.0]: https://github.com/Imagination12357/chain-if/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/Imagination12357/chain-if/releases/tag/v0.1.0
