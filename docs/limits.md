# What it can’t stop

Lapbar is for agents that mean well and make mistakes. It isn’t a security boundary. This is what
gets past it, and how sure we are.

| What an agent does | Held? | Checked how |
|---|---|---|
| Clicks and keys with `CGEventPost`, at any level | yes | tested |
| Clicks and keys with `CGEventPostToPid` | yes | tested |
| Clicks with the private `SLEventPostToPid` | yes | tested |
| Presses and text through the gateway (`lapbar mcp`) | yes | tested |
| **`AXPress`, `AXValue` and other Accessibility actions** | **no** | tested: nothing sees them |
| **AppleScript that commands an app** (“tell Mail to send…”) | **no** | not tested; there is no input to hold |
| Shell commands, files, network requests, browser automation (CDP) | **no** | out of scope |
| A virtual keyboard or mouse driver, such as Skypro uses | **no** | not tested; made to look like hardware |
| An event forged to look like yours | **no** | tested, see [the experiment](experiments/input-routes/README.md) |

## Accessibility actions are the big one

Most of the open-source agents we looked at in December 2026, freefall and agent-desktop among them,
have code that presses buttons through Accessibility. Such a press is a message from one process to
another. An event tap doesn’t see it, and we know of no public way to hold it.

What does work is not letting the agent do it. Only programs with Accessibility permission can press
buttons in other apps. If the agent doesn’t have it and uses Lapbar’s gateway, Lapbar does the
pressing, and there is nothing else to use. [Connect an agent](connect.md) says how.

Mind where the agent runs. Programs in a terminal or an editor use the permission of *that* app. If
your terminal has Accessibility permission, so does every agent in it.

## How it decides what is risky

By reading words: the label of the button, the price on it, and the text of the dialog around it. It
knows words in English and Arabic, and a few in French, Spanish, German, Portuguese and Italian.

- Nothing there to read (a game, a drawing, an app without accessibility support): it **asks**.
- A button without a name: it **asks**.
- The app takes longer than 1.5 seconds to answer: it **asks** about a click or Return, and lets other
  typing through.
- Something without a name that the app doesn’t describe as pressable, such as the background of a
  page: it goes **through**. If a page is wrong about that, so is Lapbar.
- A label that is readable but doesn’t sound risky (“Go”, “➤ Let’s do it”): it goes **through**.
- Return: held in terminals, in chat apps, in message fields, with ⌘, and when it would press a risky
  button. Otherwise it goes through, and on some pages that submits a form.
- Drags are judged where they start. Dragging a file to the Trash goes through.
- Menus opened with a right click go through. Choosing something in one is judged like a button.

“Always ask” for an app holds every click and every stretch of typing there. “Off limits” lets nothing
through.

## Other things to know

- A program that goes out of its way to forge a hardware click could answer Lapbar’s questions too.
- If Lapbar quits or crashes, input goes through as if it weren’t there.
- Anything that runs as you can quit Lapbar, or change its rules file.
- The stop key pauses the processes that have simulated input in the last ten minutes. It doesn’t
  pause programs you trust, parts of macOS, or whatever started Lapbar. A press through
  Accessibility that has already been sent can’t be called back.
- While a click is held, everything else that agent clicks or types is dropped, not queued.
- There is no undo for files. Airbag and agent-fuse are made for that; we haven’t tried them.
- Labels end up in the timeline, so it can say who a message was for. Typed text never does.
