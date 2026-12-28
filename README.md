# Seatbelt

Holds an AI agent’s risky clicks on your Mac until you say yes. *(Seatbelt is a working name.)*

Agents that use your computer see the screen and click for you. Seatbelt sits in between, whichever
agent it is:

- **Asks first.** A click on “Pay $49.00”, “Send” or “Delete” waits until you allow or refuse it. So
  does a click on something it can’t read.
- **Your apps, your rules.** Each app can be off limits, always ask, ask if risky, or never ask.
- **A timeline** of what agents clicked and typed, what was held, and what you said. It has no typed text.
- **One key stops everything:** ⌃⌥⌘. (Control, Option, Command, full stop).

It runs on your Mac only: no account, no network, no telemetry.

> **It can’t catch everything.** Agents that have Accessibility permission can press buttons without
> clicking, and Seatbelt can’t hold that from outside. Read [what it can’t stop](docs/limits.md)
> before you rely on it.

## Install

There is no download yet. To build it, you need Xcode’s command line tools and Rust 1.101 with
[rustup](https://rustup.rs):

```sh
./build.sh
open build/Seatbelt.app
```

Then switch on Seatbelt in System Settings, under Privacy & Security, Accessibility. It’s signed ad hoc,
so after each new build you have to remove it from that list and add it again.

## Two ways in

**Around any agent.** Nothing to set up. Seatbelt catches simulated mouse and keyboard events from any
program, and a program shows up under *Agents* the first time it makes one. Set your own tools, such as
a text expander, to *Trust*.

**As the agent’s hands.** Better, where the agent allows it. Connect it to Seatbelt with MCP, and don’t
give it Accessibility permission. Then it can press buttons through Seatbelt or not at all:

```sh
claude mcp add seatbelt -- "$PWD/build/Seatbelt.app/Contents/MacOS/seatbelt" mcp
```

Seatbelt has to be open. The agent gets four tools: `list_apps`, `read_app`, `press` and `set_text`.

## How it works

`crates/core` decides, and has no UI or macOS code: the words that sound risky, the rules, the gate that
holds the pieces of a click together, and the timeline. `crates/app` connects that to macOS.

Two event taps see every simulated event, take it out of the stream, and hand it to a worker. That asks
Accessibility what is under the pointer, and passes it on, holds it, or drops it. When you say yes, it
looks again: if the button now says something else, the click isn’t made.

Only a real click can answer a question. One that a program simulates doesn’t count.

## Test

```sh
cargo test          # the rules, without touching anything
./testing/run.sh    # the real app, a dummy shop, and a fake agent that tries every way in
```

The second needs Accessibility permission for your terminal. For a few checks it moves the pointer, but
only while nobody is using the Mac, and it only ever clicks in its own window.

Your data is in `~/Library/Application Support/Seatbelt`: `rules.json` and `timeline.jsonl`.

MIT licensed.
