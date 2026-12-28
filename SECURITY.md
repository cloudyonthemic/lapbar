# Security

Please don’t open a public issue for a security problem. Report it [privately on GitHub](https://github.com/cloudyonthemic/lapbar/security/advisories/new) instead, with the steps to see it happen.

Only the newest version gets fixes.

## What counts

- an agent that answers a question, changes a rule or clears the timeline by itself
- a click that is held but reaches the app anyway
- a connected agent that reads or presses something in an app that is off limits
- another user account on the Mac that gets at the timeline, the rules or the gateway

## What we already know

[What it can’t stop](docs/limits.md) lists what gets past Lapbar by design, such as buttons pressed through Accessibility and forged events. Lapbar is for agents that make mistakes. It isn’t a security boundary against a program that is out to get you.

Lapbar isn’t signed with an Apple Developer ID, so macOS can’t check who made it. No security company has reviewed it.
