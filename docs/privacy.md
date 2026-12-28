# Privacy

Lapbar never goes online. It has no account, no analytics and no update check.

## What it keeps

Everything is in `~/Library/Application Support/Lapbar`, which only your user account can open:

| File | What’s in it |
|---|---|
| `rules.json` | What you chose for each app and agent |
| `timeline.jsonl` | What agents did, and what you answered |
| `frozen.json` | Which agents are paused, so they can go on after a crash |
| `gateway.sock` | Where connected agents talk to Lapbar |

The timeline has the names of agents, apps and buttons, and the times. A button’s name can say something private, such as “Message Sara”. Typed text is never in it.

**Clear** on the Timeline page empties it.

## What it sees

Lapbar looks at simulated input and at the buttons and dialogs that input is meant for. Your own clicks and keys pass by it: the only thing it looks for there is the stop key.

## What an agent sees

An agent that you [connect](connect.md) can read the text in your open apps through Lapbar, except in those that are off limits. Where that text goes is up to the agent.
