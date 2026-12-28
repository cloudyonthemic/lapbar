# Connect an agent

Lapbar holds clicks from any agent without any set-up. But an agent with Accessibility permission can press buttons without clicking, and Lapbar [can’t see that](limits.md#accessibility-actions-are-the-big-one).

So where you can, turn it around: don’t give the agent the permission, and let it press buttons through Lapbar. Then it has no other way to press them.

## Claude Code

With Lapbar in your Applications folder, run this in a terminal:

```sh
claude mcp add lapbar -- /Applications/Lapbar.app/Contents/MacOS/lapbar mcp
```

The same command for where your copy is, with a **Copy** button, is in Lapbar under **Agents**.

## Other agents

Any agent that can start an MCP server over standard input and output should work. Many read a file like this:

```json
{
  "mcpServers": {
    "lapbar": {
      "command": "/Applications/Lapbar.app/Contents/MacOS/lapbar",
      "args": ["mcp"]
    }
  }
}
```

This has only been tested with our own test client, not yet with Claude Code or another real agent. [Tell us](https://github.com/cloudyonthemic/lapbar/issues) how it goes.

## Take the permission away

Look in **System Settings › Privacy & Security › Accessibility**. An agent that runs in a terminal or an editor uses the permission of *that* app. If your terminal is switched on in the list, so is every agent in it.

## What the agent gets

| Tool | What it does |
|---|---|
| `list_apps` | Lists the open apps, and which are off limits |
| `read_app` | Lists the buttons, links, texts and fields an app shows |
| `press` | Presses one of them |
| `set_text` | Replaces the text in a field, without pressing Return |

Your rules apply here too. A risky press waits for your answer, and the agent is told if you refuse.

`read_app` gives the agent the text an app shows, and a cloud agent sends that to its provider. Set an app to **Off limits** if an agent shouldn’t read it.

Lapbar has to be open. If it isn’t, the agent is told to ask you to open it.
