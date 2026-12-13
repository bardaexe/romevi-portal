//! Embeds the documentation the MCP server answers from: `web/content` (copied from
//! romevi-server by `scripts/sync-docs.py`) and `web/docs-pages` (the portal's own pages).
//! Writes `$OUT_DIR/docs_content.rs` with an `include_str!` per file, so the binary carries the
//! data and a change to it rebuilds the crate.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

fn markdown(dir: &Path, base: &Path, out: &mut Vec<(String, PathBuf)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            markdown(&path, base, out);
        } else if path.extension().is_some_and(|e| e == "md") {
            let name = path
                .strip_prefix(base)
                .expect("under its base")
                .to_string_lossy()
                .replace('\\', "/");
            out.push((name, path));
        }
    }
}

fn include(path: &Path) -> String {
    format!("include_str!({:?})", path.to_string_lossy())
}

fn optional(path: &Path) -> String {
    if path.is_file() {
        format!("Some({})", include(path))
    } else {
        "None".to_owned()
    }
}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("set by cargo"));
    let web = manifest.join("../../web");
    let content = web.join("content");
    let pages = web.join("docs-pages");
    println!("cargo:rerun-if-changed={}", content.display());
    println!("cargo:rerun-if-changed={}", pages.display());

    let mut guides = Vec::new();
    markdown(&content.join("site"), &content.join("site"), &mut guides);
    let mut own = Vec::new();
    markdown(&pages, &pages, &mut own);

    let mut code = String::from("// Made by build.rs from web/content and web/docs-pages.\n");
    code.push_str("pub static GUIDES: &[(&str, &str)] = &[\n");
    for (name, path) in &guides {
        code.push_str(&format!("    ({name:?}, {}),\n", include(path)));
    }
    code.push_str("];\npub static OWN_PAGES: &[(&str, &str)] = &[\n");
    for (name, path) in &own {
        code.push_str(&format!("    ({name:?}, {}),\n", include(path)));
    }
    code.push_str("];\n");
    code.push_str(&format!(
        "pub static NAV: Option<&str> = {};\n",
        optional(&content.join("nav.json"))
    ));
    code.push_str(&format!(
        "pub static REFERENCE: Option<&str> = {};\n",
        optional(&content.join("romevi-api.json"))
    ));
    code.push_str(&format!(
        "pub static SOURCE: Option<&str> = {};\n",
        optional(&content.join("SOURCE.json"))
    ));
    code.push_str(&format!(
        "pub static CATALOG: Option<&str> = {};\n",
        optional(&content.join("catalog/catalog.json"))
    ));
    code.push_str(&format!(
        "pub static OBJECTS: Option<&str> = {};\n",
        optional(&content.join("catalog/objects.txt"))
    ));
    code.push_str(&format!(
        "pub static OBJECT_KEYS: Option<&str> = {};\n",
        optional(&content.join("catalog/objects-keys.json"))
    ));
    let out = PathBuf::from(env::var("OUT_DIR").expect("set by cargo")).join("docs_content.rs");
    fs::write(out, code).expect("OUT_DIR is writable");
}
