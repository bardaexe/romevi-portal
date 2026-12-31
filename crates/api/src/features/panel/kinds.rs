// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The orders the panel knows: the right each needs, which part of the server takes it, and what
//! the log keeps of it.

use serde_json::Value;

use super::relay::Part;

/// Every right, as the owner gives them.
pub const RIGHTS: [&str; 9] = [
    "view",
    "players",
    "whitelist",
    "resources",
    "console",
    "settings",
    "power",
    "backups",
    "setup",
];

/// Orders that only read: they are not in the log.
const READS: [&str; 20] = [
    "players.list",
    "players.known",
    "players.one",
    "resources.list",
    "profiler.status",
    "console.lines",
    "console.search",
    "files.list",
    "files.read",
    "files.check",
    "files.history",
    "files.old",
    "secrets.list",
    "backups.list",
    "setup.look",
    "setup.file",
    // Every kind of `server.` reads.
    "server.state",
    "server.parts",
    "server.version",
    "server.rights",
];
/// The longest target kept, in characters.
const TARGET_MAX: usize = 120;
/// The longest kind of an order.
const KIND_MAX: usize = 40;

/// The right an order of `kind` needs; none for a kind that is no order. The server decides the
/// same way (`panel::order` in romevi-server).
pub fn needed(kind: &str) -> Option<&'static str> {
    if kind.len() > KIND_MAX {
        return None;
    }
    Some(match kind.split_once('.')?.0 {
        "server" => "view",
        "players" => "players",
        "whitelist" => "whitelist",
        // A recording's file has the scripts' names and paths in it.
        "profiler" if kind == "profiler.read" => "settings",
        "resources" | "profiler" => "resources",
        "console" => "console",
        "files" | "secrets" => "settings",
        "power" => "power",
        "backups" => "backups",
        "setup" => "setup",
        _ => return None,
    })
}

/// Whether an order needs the password again: it can change everything about the server, or carries
/// all of it away. Of those parts only what reads, makes a backup or calls a restore off does not;
/// a kind nobody described does.
pub fn dangerous(kind: &str) -> bool {
    let part = kind.split_once('.').map_or(kind, |(part, _)| part);
    ["files", "secrets", "setup", "console", "backups"].contains(&part)
        && !READS.contains(&kind)
        && !["backups.make", "backups.cancel"].contains(&kind)
}

/// The part of the server that takes an order of `kind`, first; when it is not there the other one
/// may, but for an order only the keeper can carry out.
pub fn taker(kind: &str) -> (Part, bool) {
    match kind {
        "power.start" | "power.kill" => (Part::Keeper, false),
        _ => (Part::Server, true),
    }
}

/// Whether an order is an action the log keeps. A download or an upload in pieces counts once:
/// `new_download` is whether the same person did not have a piece of the same file lately. Where a
/// download begins is not believed to be its first byte.
pub fn logged(kind: &str, args: &Value, new_download: impl FnOnce() -> bool) -> bool {
    match kind {
        "backups.read" | "profiler.read" => new_download() || args["at"].as_u64() == Some(0),
        "setup.upload" => args["last"].as_bool() == Some(true),
        _ => !READS.contains(&kind),
    }
}

/// What the log says an order was about. Never what it carried: of a console line only the
/// command's name, of a secret only its place.
pub fn target(kind: &str, args: &Value) -> String {
    let word = |name: &str| args[name].as_str().unwrap_or_default().to_owned();
    let text = match kind {
        "console.run" => word("line")
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_owned(),
        "resources.run" => format!("{} {}", word("action"), word("name")),
        "files.write" => word("path"),
        "secrets.set" => format!("{}.{}", word("table"), word("key")),
        "setup.apply" | "setup.upload" => word("template"),
        "profiler.start" => word("resource"),
        "profiler.read" => word("name"),
        _ if kind.starts_with("backups.") => word("name"),
        // The player's number on that server; never a name.
        _ if kind.starts_with("players.") => match args["player"].as_u64() {
            Some(player) => format!("player {player}"),
            None => word("profile"),
        },
        "power.restart" | "power.stop" => match args["seconds"].as_u64() {
            Some(seconds) if seconds > 0 => format!("in {seconds} s"),
            _ => String::new(),
        },
        _ => String::new(),
    };
    text.chars()
        .filter(|character| !character.is_control())
        .take(TARGET_MAX)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_order_needs_a_right_of_the_list() {
        for kind in READS
            .iter()
            .chain(&["power.kill", "profiler.start", "setup.apply"])
        {
            assert!(RIGHTS.contains(&needed(kind).unwrap()), "{kind}");
        }
        assert_eq!(needed("profiler.read"), Some("settings"));
        for wrong in ["", "players", "world.end", &"players.x".repeat(10)] {
            assert!(needed(wrong).is_none(), "{wrong}");
        }
    }

    #[test]
    fn what_changes_or_takes_everything_needs_the_password() {
        for kind in [
            "files.write",
            "secrets.set",
            "setup.upload",
            "setup.apply",
            "console.run",
            "backups.read",
            "backups.restore",
            "backups.remove",
            "files.new",
        ] {
            assert!(dangerous(kind), "{kind}");
        }
        for kind in READS.iter().chain(&[
            "power.start",
            "power.stop",
            "power.restart",
            "players.kick",
            "players.ban",
            "resources.run",
            "backups.make",
            "backups.cancel",
        ]) {
            assert!(!dangerous(kind), "{kind}");
        }
    }

    #[test]
    fn the_log_never_keeps_what_an_order_carried() {
        let line = json!({ "line": "set db_password hunter2" });
        assert_eq!(target("console.run", &line), "set");
        let secret = json!({ "table": "variables", "key": "db_password", "value": "hunter2" });
        assert_eq!(target("secrets.set", &secret), "variables.db_password");
        let file = json!({ "path": "server.toml", "text": "hunter2" });
        assert_eq!(target("files.write", &file), "server.toml");
        // A kind nobody described says nothing.
        assert_eq!(target("server.new", &secret), "");
    }

    #[test]
    fn a_download_in_pieces_is_one_line() {
        let (new, known) = (|| true, || false);
        for kind in ["backups.read", "profiler.read"] {
            assert!(logged(kind, &json!({ "at": 0 }), known));
            assert!(!logged(kind, &json!({ "at": 524288 }), known));
            // Begun anywhere else than at its first byte, it is one all the same.
            for args in [json!({ "at": 1 }), json!({ "at": "0" }), json!({})] {
                assert!(logged(kind, &args, new), "{args}");
            }
        }
        assert!(!logged("console.lines", &json!({}), new));
        assert!(logged("players.kick", &json!({}), known));
        assert!(logged("anything.new", &json!({}), known));
    }
}
