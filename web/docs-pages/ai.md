---
title: Use with AI
description: Connect Claude, Cursor or VS Code to ROME VI's documentation through its MCP server, so your assistant reads the classes, natives and guides itself before it writes a line.
audience: all
order: 0
section: Tools
---

# Use with AI

ROME VI's documentation has an MCP server (Model Context Protocol). An AI assistant connected to
it searches these guides, reads any class of the scripting API with all its functions, methods,
properties and hooks, and looks up any of the game's natives with the way to call it, by itself.
It writes ROME VI's API from the reference, not from what it guesses.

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
| `search_docs` | Searches the guides, the classes and their members, the other reference entries and the natives: ranked results with ids, titles and snippets. `Player:GetHealth` and `GetHealth` both find the method. |
| `get_page` | A guide's Markdown, by its path (`developers/players`). |
| `get_reference` | Any entry by its id. A class (`ref:class/Player`) comes with all its functions, methods, properties and hooks; a member (`ref:method/Player:SetHealth`) on its own, with its parameters, results, the reasons it gives with `false`, and its example. |
| `list_reference` | Every entry of a kind: `class`, `function`, `method`, `property`, `hook`, `shape` (a plain table), `event`, `command`, `setting`, `manifest`, `convar`, `ace`, `principal`. |
| `search_natives` | Natives by name, words (`entity health`) or hash, in every domain or in one. |
| `get_native` | One native: its domain, its three call forms, its parameters and result, its hash, how sure its name is, and its example. |
| `list_namespaces` | The natives' domains (`Entity`, `Ped`, `Vehicle`…) and how many natives each has. |
| `get_catalog` | The game's vehicles, weapons, peds, clothing and objects, its blips (icons, styles, modifiers, colours) and its markers (types, colours), with their names and keys: a search of any length over a kind, or a key (`0x…`), a page at a time. Clothing the game holds no name for is there too, as `Unnamed <category> 0x…`: use it by its hash, and blips whose names are not known by their key; a garment lists the peds whose wardrobes hold it. A ped carries its wardrobe: how many outfits it has and their names (`outfit_03`, or a hash where the game spells none). |

The guides are also there as resources (`romevi://docs/developers/players`). Two prompts start
common jobs: **write a resource**, from what it should do, and **port a resource** written for
another platform, from its files.

## What it knows

Everything a script calls lives in a class or a group, and the reference describes each one in
full; the assistant reads it rather than inventing a name. The rules it follows are the API's:

- **A dot on a class or a group, a colon on an object.** `Player.Get(id)`, `Vehicle.Create(...)`,
  `Thread.Wait(500)`; `player:Spawn(position)`, `vehicle:SetLocked(true)`.
- **Hooks take a function.** `Player.OnDied(function(player, death) ... end)`. Each handler runs as
  its own thread, so it may wait.
- **When the world says no, a method returns `false, reason`**, a word such as `'dead'` or
  `'gone'`, instead of raising. A player who left reads as gone, never as an error.
- **Natives run in a player's game.** From the server, `player.Native.Ped.SET_PED_ARMOUR(player, 50)`
  sends one, and `player.Native.Await.Entity.GET_ENTITY_HEALTH(player)` waits for the answer.
  Inside an in-game function it is `Native.Entity.GET_ENTITY_HEALTH(ped)`, called at once. Where a
  class does the same thing, the class is used: `player:SetArmour(50)`.
- **Waiting needs a thread**: a hook's handler, a command, a timer or `Thread.Create`.
  `Http.Get(url):Await()` waits; `:Then(fn)` does not.

## Ask it

- "Write a resource that spawns every player who joins and gives them a pistol."
- "How do I lock a vehicle so only its owner can get in?"
- "Which native clears the blood off a player's ped, and how do I call it from the server?"
- "What does `sv_maxclients` do, and can I change it while the server runs?"
- "Port this resource to ROME VI" (and paste its files).

The answers cite reference ids: `ref:method/Player:GiveWeapon`, `ref:hook/Vehicle.OnEntering`,
`ref:native/CLEAR_PED_BLOOD_DAMAGE`. Every one is a page on this site; a member is on its class's
page. The server answers from the same data as this site, of ROME VI's latest documentation.
