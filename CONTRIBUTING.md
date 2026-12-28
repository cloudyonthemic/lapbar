# Contributing

Bug reports, ideas and pull requests are welcome. For a larger change, open an issue first, so that nobody works on something that doesn’t fit.

[Build it yourself](docs/build.md) explains how to build and test, and [How it works](docs/architecture.md) where things are.

## What helps most

- **Words.** A risky button that got through, in any language. The list is in `crates/core/src/words.rs`.
- **Real agents.** Which one you use, and whether Lapbar held its clicks.
- **Other Macs.** It has only been run on macOS 27, with one display.

## What fits

- **Honest.** If something can get past Lapbar, it goes in [What it can’t stop](docs/limits.md). No claim without a test.
- **Ask when unsure.** What can’t be read is asked about, not let through.
- **Local.** No account, no network, no tracking.
- **Rules without windows.** What is decided belongs in `crates/core`, with a test.
- **Harmless tests.** Test against the dummy shop, never against a real app of yours.

Found a way for an agent to get past Lapbar that isn’t on the list? Please [report it privately](https://github.com/cloudyonthemic/lapbar/security/advisories/new) first.
