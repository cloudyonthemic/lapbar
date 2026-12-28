# Install

You need an Apple silicon Mac with macOS 14 or later. So far it has only been run on macOS 27.

1. Download [Lapbar.dmg](https://github.com/cloudyonthemic/lapbar/releases/latest/download/Lapbar.dmg), open it, and drag Lapbar to Applications.
2. Open Lapbar. macOS says it can’t check the app, because we don’t pay for an Apple Developer ID. Click **Done**, not Move to Trash.
3. In **System Settings › Privacy & Security**, scroll down to the message about Lapbar and click **Open Anyway**.
4. Lapbar shows one more step. Click **Open Accessibility settings**, and switch on **Lapbar** in the list.

Go back to Lapbar. It says “Watching. Nothing has happened yet.”

## Why it needs Accessibility

That permission lets Lapbar take simulated clicks out of the stream before an app gets them, and read what the button under one says. It’s a powerful permission: an app that has it can control your Mac. The code is open, so you can check what this one does with it, or [build it yourself](build.md).

## Check the download

```sh
cd ~/Downloads && shasum -a 256 Lapbar.dmg
```

Compare the result with `Lapbar.dmg.sha256` on the [release page](https://github.com/cloudyonthemic/lapbar/releases/latest).

## Update

Lapbar doesn’t look for updates, since it never goes online. Download the new version and replace the old one.

Then give it permission again: in the Accessibility list, select Lapbar, remove it with **−**, and open Lapbar to add it back. macOS ties the permission to the exact app, and without a Developer ID every version counts as a different one.

## Remove it

Quit Lapbar, move it to the Trash, and remove it from the Accessibility list. Your rules and timeline are in `~/Library/Application Support/Lapbar`. Delete that folder too if you don’t want them.
