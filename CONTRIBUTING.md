# Contributing to URIBridge

Thanks for your interest in contributing to URIBridge! Contributions of all kinds — bug reports, documentation improvements, tests, and pull requests — are welcome.

## Design Principles

Before starting a larger change, please keep these project constraints in mind:

- **macOS stays pure Swift / AppKit with zero external dependencies.** The macOS implementation (`Sources/`, `Tests/`, `Resources/`, `Makefile`, `scripts/install.sh`) is intentionally small, fast, dependency-free, and exits when idle (0 MB idle RAM). Do not replace it with another runtime or add third-party packages.
- **Other platforms live in their own directories.** Support for other operating systems (such as `windows/` or `linux/`) should be isolated in a dedicated top-level directory, share the same [`config.json` schema](docs/configuration.md), and run in an independent job in `.github/workflows/ci.yml`. Because the maintainer primarily develops on macOS, non-macOS ports are community-maintained and verified via GitHub Actions.
- **Keep routing logic pure and testable.** Rule matching, parameter stripping, and URL rewriting should remain decoupled from OS-specific launch APIs so they can be unit-tested cleanly.
- **Security first.** Never interpolate untrusted URLs into shell commands, and preserve scheme/host validation on rewrites and deep-link bridges (see [Architecture & Security](docs/architecture.md)).

## Local Development (macOS)

### Prerequisites

- macOS with Xcode Command Line Tools (`swiftc`)

### Build & Test

```sh
# Run unit tests
make test

# Build URIBridge.app into build/URIBridge.app
make build

# Validate example configs and smoke-test CLI routing
BIN="build/URIBridge.app/Contents/MacOS/URIBridge"
for config in examples/*.json; do "$BIN" validate --config "$config"; done
"$BIN" test 'https://github.com' --config examples/minimal.json
```

To install your local build to `/Applications/URIBridge.app` and symlink `~/.local/bin/uribridge`:

```sh
make install
```

## Pull Requests

1. **Discuss big changes first.** For new features, config schema changes, or new platform ports, open an issue to align on scope before writing a lot of code.
2. **Keep PRs focused.** One logical change per pull request makes review faster and cleaner.
3. **Include tests.** Add or update unit tests in `Tests/RouterTests.swift` (or your platform's test suite) for any routing, parsing, or validation change.
4. **Update docs when needed.** If you add a config field, matcher, or CLI flag, update [docs/configuration.md](docs/configuration.md) and relevant files in [examples/](examples/).
5. **Verify CI checks locally** (`make test` and `make build` on macOS, or the corresponding toolchain commands for other platforms).

## Reporting Bugs

When opening an issue, please include:

- OS version and URIBridge version (`uribridge --version`)
- A minimal, sanitized `config.json` that reproduces the issue
- The output of `uribridge test '<url>'` (and whether the issue occurs in CLI dry-run or only when clicking links from an app)
