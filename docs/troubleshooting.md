# When something’s wrong

## It still says “One switch to turn on”

Lapbar is probably in the Accessibility list from an earlier version. In **System Settings › Privacy & Security › Accessibility**, select Lapbar, remove it with **−**, and click **Open Accessibility settings** in Lapbar again.

## “macOS isn’t letting it watch”

The permission is there but doesn’t work. Switch Lapbar off and on in the same list, then reopen it.

## An agent clicked something and I wasn’t asked

Look at the timeline.

- **It’s there, as “Let through”.** The button’s name didn’t sound risky. Set the app to **Always ask**, and [tell us](https://github.com/cloudyonthemic/lapbar/issues) what the button said.
- **It isn’t there.** The agent most likely pressed it through Accessibility, which Lapbar can’t see. [Connect the agent](connect.md) instead.

## My own tool stopped working

Text expanders, window managers and remote desktops simulate input too. Find the tool under **Agents** and choose **Trust**.

## It asks too often

Some apps don’t tell macOS what their buttons are, so Lapbar asks about every click. If you don’t mind what an agent does in such an app, set it to **Never ask**.

## The agent keeps trying

It isn’t told that a click was refused. Tell it, or press **⌃⌥⌘.** to stop it. Agents that are [connected](connect.md) do get told.

## An agent is still paused

Agents go on when you click **Let agents go on** or quit Lapbar. If Lapbar crashed, open it again and it lets them go.

## Something else

[Open an issue](https://github.com/cloudyonthemic/lapbar/issues/new/choose). If it’s a way for an agent to get past Lapbar that isn’t on [the list](limits.md), please [report it privately](https://github.com/cloudyonthemic/lapbar/security/advisories/new).
