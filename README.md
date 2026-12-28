<img src="docs/images/icon.png" width="92" alt="A white lap bar with a red pad, on a dark tile">

# Lapbar

**Your AI agent’s risky clicks wait for you.** When an agent on your Mac is about to click Pay, Send or Delete, Lapbar holds the click until you allow or refuse it. Free and open source, and everything stays on your Mac.

<img src="docs/images/question.png" width="400" alt="The question: demo-agent wants to click “Pay $49.00” in Corner Shop. It says “pay”, so it could spend money. Refuse, or allow once.">

[Website](https://cloudyonthemic.github.io/lapbar/) · [Install](#install) · [What it can’t stop](#what-it-cant-stop) · [Docs](docs/README.md) · [Contribute](CONTRIBUTING.md)

## What it does

- **Asks first.** Paying, sending, deleting and giving access wait for you. So does a click on something it can’t read.
- **Works with any agent.** It catches simulated clicks and keys from every program, so agents need no plug-in.
- **Follows your rules.** Each app can be off limits, always ask, ask if risky, or never ask.
- **Notices changes.** If the button says something else by the time you answer, the click isn’t made.
- **Keeps a timeline** of what agents did and what you answered, without the text they typed.
- **Stops everything with one key.** Press `⌃⌥⌘.` and nothing more gets through. Agents that were clicking are paused.
- **Listens only to you.** A simulated click on “Allow once” doesn’t count.

<img src="docs/images/timeline.png" width="820" alt="Lapbar’s timeline of what demo-agent did: a payment that was blocked, one that was allowed, a deletion that was refused, and typing and searches that were let through.">

## What it can’t stop

Lapbar is for agents that make mistakes. It isn’t a wall.

- **Buttons pressed through Accessibility.** An agent with that permission can press a button without clicking it, and many can. Lapbar doesn’t see that. The way round is to take the permission away and let the agent [press buttons through Lapbar](docs/connect.md).
- **Anything without a click:** terminal commands, scripts, network requests, browser automation.
- **Forged input,** made to look like it comes from a real mouse, and probably virtual mouse and keyboard drivers.
- **Labels that don’t say what they do.** It goes by the words on a button, so “Go” gets through.

[The whole list](docs/limits.md) says what was tested and what wasn’t.

## Install

You need an Apple silicon Mac with **macOS 14** or later.

1. Get [**Lapbar.dmg**](https://github.com/cloudyonthemic/lapbar/releases/latest/download/Lapbar.dmg), open it, and drag Lapbar to Applications.
2. Open Lapbar. macOS says it can’t check the app, because it isn’t signed with an Apple Developer ID. Click **Done**, not Move to Trash.
3. Go to **System Settings › Privacy & Security**, scroll down to the message about Lapbar, and click **Open Anyway**.
4. Click **Open Accessibility settings** in Lapbar, and switch on **Lapbar**.

[The steps in full](docs/install.md), with how to check the download.

### Build it yourself

You need Xcode’s command line tools and [rustup](https://rustup.rs).

```sh
./build.sh          # build/Lapbar.app
cargo test          # the rules
./testing/run.sh    # the real app, a dummy shop, and a fake agent that tries every way in
```

[More about building and testing](docs/build.md)

## Where it stands

Version 0.1 is new. It holds the clicks of a made-up agent in a made-up shop, in 56 automatic checks on macOS 27. It hasn’t been tried yet with real agents, in Chrome or Electron apps, on older versions of macOS, or with several displays.

[Tell us](https://github.com/cloudyonthemic/lapbar/issues) how it does with yours.

## Licence

[MIT](LICENSE)
