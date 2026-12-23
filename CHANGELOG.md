# Changelog

All notable changes to calcbench are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.1] - 2026-12-23

### Fixed
- The Arch package depends on the window libraries, so calcbench no longer panics at start on a clean install.

### Added
- Arch package `calcbench-bin` on the AUR, and Debian packages from apt.v0l.io.
- Desktop file and icon in the Linux archive.
- Rotating log of failed conversions and formula errors, with `calcbench log` to find, read, export and set its level.
- Window settings (units system, precision, kept log files) are saved, and `calcbench config` reads and changes them. The CLI uses the same precision.

## [0.1.0] - 2026-11-17

### Added
- Unit conversion and expressions with units on fend-core, with temperature offsets, fuel economy, dB scales and dimension errors.
- CODATA 2022 constants checked against the NIST table, plus maths, earth, astronomy, atmosphere and material tables.
- 138 formula cards in TOML for electronics, physics and maths, each solvable for any one variable.
- Calculator with history, variables and complex numbers, plots with units on the axes, and bases, IEEE-754, bitwise, E-series, colour code and capacitor code tools.
- CLI for all of it, and an agent skill.
