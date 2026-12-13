---
title: Use with AI
description: Connect Claude, Cursor or VS Code to ROME VI's documentation through its MCP server, so your assistant looks up functions, natives and guides itself.
audience: all
order: 0
section: Tools
---

# Use with AI

ROME VI's documentation has an MCP server (Model Context Protocol): an AI assistant connected to
it can search these guides, read any reference entry and look up any of the game's natives by
itself, instead of guessing from what it remembers of FiveM or GTA V.

```text
https://api.romevi.net/mcp
```

It is free and read-only, and needs no account or key. It speaks MCP's Streamable HTTP
transport.

## Claude Code

```sh
claude mcp add --transport http romevi https://api.romevi.net/mcp
```

Add `--scope project` to share it with everyone working in the repository (it is written to
`.mcp.json`). Check it with `claude mcp list`, or `/mcp` in a session.

## Claude Desktop and claude.ai

Settings › Connectors › **Add custom connector**: name `ROME VI`, URL
`https://api.romevi.net/mcp`. Leave the OAuth fields empty.

## Cursor

In `~/.cursor/mcp.json` (every project) or `.cursor/mcp.json` (one project):

```json
{
  "mcpServers": {
    "romevi": { "url": "https://api.romevi.net/mcp" }
  }
}
```

## VS Code

In `.vscode/mcp.json`, then **Start** above the server's name:

```json
{
  "servers": {
    "romevi": { "type": "http", "url": "https://api.romevi.net/mcp" }
  }
}
```

Or from a terminal: `code --add-mcp '{"name":"romevi","type":"http","url":"https://api.romevi.net/mcp"}'`.

## Other clients

Any client that speaks Streamable HTTP takes the address as it is. A client that only starts
local (stdio) servers can reach it through a bridge such as `mcp-remote`:

```json
{
  "mcpServers": {
    "romevi": { "command": "npx", "args": ["-y", "mcp-remote", "https://api.romevi.net/mcp"] }
  }
}
```

## What it offers

| Tool | What it does |
| --- | --- |
| `search_docs(query, audience?, kind?)` | Searches guides, reference entries and natives; ranked results with ids, titles and snippets |
| `get_page(path)` | A guide's Markdown, by its path (`owners/install`) |
| `get_reference(id)` | Any reference entry (`ref:function/SpawnPlayer`) as JSON, with a readable summary |
| `list_reference(kind)` | Every entry of a kind: `function`, `event`, `command`, `setting`, `manifest`… |
| `search_natives(query, namespace?, documented_only?)` | Natives by name, FiveM spelling or hash |
| `get_native(name_or_hash)` | One native: parameters, result, hash, how sure its name is, examples |
| `list_namespaces()` | The natives' namespaces and how many each has |
| `get_catalog(kind, query?)` | Vehicles, weapons, peds and props, once the game catalog is published |

The guides are also there as resources (`romevi://docs/owners/install`), and two prompts start
common jobs: **port a FiveM resource** and **write a resource**.

## Ask it

- "Port this FiveM resource to ROME VI" (and paste its files).
- "Which native turns a vehicle's engine on, and how do I call it from the server?"
- "What does `sv_maxclients` do, and can I change it while the server runs?"

The answers cite reference ids (`ref:function/InvokeNative`); every one is a page on this site.
The server answers from the same data as this site, of ROME VI's latest documentation.
