# Use it

Leave Lapbar open while an agent works. You can close its window: it stays in the menu bar as a small hand.

## Answer a question

When an agent is about to do something risky, a small panel comes up in the corner. It says which agent it is, what it wants to click, and why that was held.

![The question: demo-agent wants to click “Pay $49.00” in Corner Shop, with the buttons Refuse and Allow once](images/question.png)

- **Allow once** makes the click. Lapbar looks at the button again first, and if it now says something else, the click isn’t made.
- **Refuse** drops it.
- No answer within two minutes counts as a refusal.

Anything else the agent clicks or types in the meantime is dropped, not saved up for later. The agent isn’t told: it sees that nothing happened.

If the panel says **I checked, allow**, Lapbar couldn’t read what is there. Look at the screen before you answer.

Only a real click answers. An agent that clicks **Allow once** itself gets nowhere, and neither does a click within half a second of the question, which you probably meant for something else.

## Choose what agents may do in each app

Under **Apps**, each app has one of four rules:

| Rule | What happens |
|---|---|
| Off limits | Nothing gets through |
| Always ask | Every click and every stretch of typing waits for you |
| Ask if risky | Paying, sending, deleting and giving access wait for you, and so does anything it can’t read |
| Never ask | Everything gets through |

Apps start with **Ask if risky**. System Settings, Passwords, Keychain Access, 1Password and Bitwarden start with **Always ask**.

## Choose who is an agent

Any program that makes simulated input shows up under **Agents** the first time it does. That includes harmless tools, such as a text expander or a window manager.

- **Guard** follows your rules. New ones start here.
- **Trust** leaves a program alone. It isn’t held, recorded or stopped.
- **Block** lets nothing through.

## Stop everything

Press **⌃⌥⌘.** (Control, Option, Command and the full stop), or click **Stop all agents**.

From then on no simulated input gets through, except from programs you trust. Open questions are refused, and agents that clicked or typed in the last ten minutes are paused. **Let agents go on** ends it.

## Look back

The **Timeline** shows what agents clicked and typed, in which app, what was held and what you answered. It shows the names of buttons, but never the text that was typed.

![Lapbar’s timeline of what demo-agent did: a payment that was blocked, one that was allowed, a deletion that was refused, and typing and searches that were let through.](images/timeline.png)

Some things never show up there, because Lapbar doesn’t see them. Read [what it can’t stop](limits.md).
