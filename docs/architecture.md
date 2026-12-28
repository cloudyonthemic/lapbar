# How it works

`crates/core` decides, and has no window or macOS code in it. `crates/app` connects that to macOS.

| In `crates/core/src` | |
|---|---|
| `words.rs` | Which words sound like paying, sending, deleting or giving access |
| `rules.rs` | What you chose, and how it starts out |
| `judge.rs` | Pass, ask or refuse, for one thing an agent is about to do |
| `gate.rs` | Keeps the parts of a click together while it’s held |
| `timeline.rs` | What happened |

| In `crates/app/src` | |
|---|---|
| `guard.rs` | Sees simulated input, and holds, repeats or drops it |
| `gateway.rs`, `mcp.rs` | The way in for connected agents |
| `hub.rs` | Open questions, answers, stopping |
| `mac/` | Accessibility, events and processes |
| `ui/` | The window and the panel that asks |

## One click, from start to end

1. An agent makes a click. Every simulated event carries the ID of the process that made it, and events from a real mouse carry 0.
2. An event tap gets it before the app does. There are two, because events sent straight to a process with `CGEventPostToPid` only pass the second. The tap takes the event out and hands it to a worker, so your own input never waits.
3. The worker asks Accessibility what is under the pointer: the role, the label, the app, and the text of the dialog around it.
4. `judge` decides. Harmless clicks go on their way.
5. A risky one is held, and the panel asks you.
6. After a yes, the worker looks at the button again. If it’s still the same, it makes the click, in Lapbar’s name, so that its own taps let it pass.

[The input experiment](experiments/input-routes/README.md) has the measurements behind this.

## Whose click is it?

An answer counts only if the click behind it came from hardware, less than half a second ago. The same goes for changing a rule and for letting agents go on.

## Stopping

The stop key is handled inside the tap, so nothing gets through from that moment. After that, open questions are refused, and agents seen in the last ten minutes are paused with `SIGSTOP`. Which ones are paused is kept in a file, so that they go on when Lapbar opens again after a crash.

## The gateway

`lapbar mcp` is a small MCP server that passes each call to the running app over a socket. The app applies the same rules and presses the button with `AXPress`.

## When something is unknown

Not being able to read a button is a reason to ask, never to let it through. If the rules file is broken, Lapbar asks about everything, since a lost rule may have said that an app is off limits.
