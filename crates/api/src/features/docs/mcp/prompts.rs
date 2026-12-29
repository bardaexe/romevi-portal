// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The prompts: port a resource, write a new one.
//!
//! The porting prompt was first called `port_fivem_resource`: that name still answers
//! ([`ALIASES`]) but is not listed.

use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{PromptMessage, Role};
use rmcp::{prompt, prompt_router, schemars};
use serde::Deserialize;

use super::DocsServer;
use crate::features::docs::links::SITE;

/// Former prompt names that still answer, unlisted: (old, current).
pub const ALIASES: &[(&str, &str)] = &[("port_fivem_resource", "port_resource")];

/// Which servers do not read `manifest.toml` yet; to delete once no server of build 14 is left.
const OLD_SERVERS: &str = "A server of build 14 or older reads only `manifest.lua`, the same keys written as Lua calls \
(`scripts { 'server.lua' }`): write that one instead when the server is that old.";

/// The prompt a name asks for: the current name for a former one.
pub fn current_name(name: &str) -> &str {
    ALIASES
        .iter()
        .find(|(old, _)| *old == name)
        .map_or(name, |(_, current)| current)
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PortArgs {
    /// The resource written for another platform: its manifest, client and server scripts and page pasted in, or what it does.
    pub resource: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct WriteArgs {
    /// What the resource should do.
    pub idea: String,
}

impl DocsServer {
    /// A guide's Markdown, or nothing when it is missing.
    fn guide_body(&self, path: &str) -> String {
        self.docs
            .current()
            .guide(path)
            .map(|guide| guide.body.trim_start().to_owned())
            .unwrap_or_default()
    }
}

#[prompt_router(vis = "pub(super)")]
impl DocsServer {
    #[prompt(
        name = "port_resource",
        description = "Port a resource written for another platform to ROME VI's API: what each part becomes, checked against the reference, with the porting guide at hand."
    )]
    pub async fn port_resource(
        &self,
        Parameters(args): Parameters<PortArgs>,
    ) -> Vec<PromptMessage> {
        let text = format!(
            "Port this resource, written for another platform, to ROME VI.\n\n\
A resource written for another platform does not run on ROME VI as it is: port it by writing it again against \
ROME VI's API, the same behaviour in classes, groups and hooks. Never write a compatibility layer, a shim or \
wrappers that recreate the other platform's names.\n\n\
- A ROME VI resource is one program on the server: there are no client scripts, no `source` and no named server \
events. What a client script did goes to a class's method or hook (what the server keeps: health, armour, the \
weapon, positions, seats, buckets, doors), to `player.Native.<Domain>.<NAME>(...)` (one native in that player's \
game), to an in-game function (what must run in the game every frame) or to a page (anything shown).\n\
- A dot on a class or a group (`Player.Get(3)`), a colon on an object (`player:SetArmour(100)`), properties \
without a call (`player.Name`). Hooks hand their handler the object (`Player.OnDied(function(player, death) ... \
end)`), and every handler runs as a thread, so `Thread.Wait` and `:Await()` work in it.\n\
- Natives are called by the game's own name under their domain: `Native.<Domain>.<NAME>(...)` in an in-game \
function, `player.Native.<Domain>.<NAME>(...)` from the server (sent, returns nothing), \
`player.Native.Await.<Domain>.<NAME>(...)` from the server in a thread (waits for the result). There is no other \
spelling and no call by hash.\n\
- Its manifest becomes `manifest.toml`, a TOML file (`scripts = [\"server.lua\"]`), with only these keys: `scripts`, `files`, `dependencies`, `ui_page`, \
`ui_sites`, `description`, `author`, `version`. Any other key stops the resource. {OLD_SERVERS} Scripts are Pluto (a superset of Lua 5.5) in `.lua` files.\n\
- Game names (models, weapons, weapon attachments, vehicle parts, clothing, blips, markers, animations, coordinates) are GTA VI's: look them up with get_catalog and never \
translate GTA V's.\n\n\
Look every name up before you use it: get_reference for a class (`ref:class/Player` gives every member with its \
example) or a member (`ref:method/Player:SetHealth`), get_native for a native (its domain, its arguments, its call \
forms). GTA VI's natives are not GTA V's. A name that is not in the reference does not exist: say so and leave that \
feature out. Cite reference ids.\n\n\
Give the new manifest.toml and every script in full, then list what moved to the server, what became in-game \
functions and pages, what was dropped and why, and what must be tested in the game.\n\n\
The porting guide ({SITE}/developers/porting):\n\n{}\n\nThe resource:\n\n{}",
            self.guide_body("developers/porting"),
            args.resource
        );
        vec![PromptMessage::new_text(Role::User, text)]
    }

    #[prompt(
        name = "write_resource",
        description = "Write a new ROME VI resource from an idea, checked against the reference."
    )]
    pub async fn write_resource(
        &self,
        Parameters(args): Parameters<WriteArgs>,
    ) -> Vec<PromptMessage> {
        let text = format!(
            "Write a ROME VI resource that does this: {}\n\n\
- A resource is a folder with a `manifest.toml` and Pluto scripts (`.lua`; Pluto is a superset of Lua 5.5) that run on the server. The manifest lists \
them under `scripts` (`scripts = [\"server.lua\"]`); its only other keys are `files`, `dependencies`, `ui_page`, \
`ui_sites`, `description`, `author` and `version`. {OLD_SERVERS}\n\
- The API is classes and groups: a dot on a class or a group (`Player.Get(3)`, `Timer.Every(1000, fn)`), a colon \
on an object (`player:SetHealth(200)`), properties without a call (`player.Name`), hooks that take a handler \
(`Player.OnSpawned(function(player) ... end)`). Every handler runs as a thread, so `Thread.Wait` and \
`promise:Await()` work in it. A resource keeps its own data in tables keyed by the object.\n\
- What the server keeps (health, armour, weapons, positions, seats, buckets, doors) is changed with the class's \
methods. A native runs in one player's game: `player.Native.<Domain>.<NAME>(...)` sends it, \
`player.Native.Await.<Domain>.<NAME>(...)` waits for its result in a thread. What must run in the game every frame \
is an `InGameFunction`, where natives are `Native.<Domain>.<NAME>(...)`. Anything shown on screen is a page \
(`ui_page`, `Nui.Send`).\n\
- Look up every class, member and native you use (search_docs, get_reference, get_native) instead of assuming: \
get_reference of `ref:class/<Name>` gives every member with its example, and GTA VI's natives are not GTA V's. Game \
names (models, weapons, weapon attachments, vehicle parts, clothing, blips, markers) are GTA VI's: look them up with get_catalog. A name that is not in the reference does not \
exist. Cite reference ids.\n\
- Four spaces, single quotes, `local` for every variable.\n\n\
Give the manifest and the scripts in full, and how to install it: the folder in the server's `resources` folder \
and its name in the list `start` under `[resources]` in server.toml.\n\n\
Your first resource ({SITE}/developers/first-resource):\n\n{}",
            args.idea,
            self.guide_body("developers/first-resource")
        );
        vec![PromptMessage::new_text(Role::User, text)]
    }
}
