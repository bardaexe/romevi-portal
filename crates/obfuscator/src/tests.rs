//! Each program runs twice under real Lua 5.4: as written and obfuscated. Both must print the
//! same lines; the obfuscated text must not contain the original local names or strings.

use super::*;
use mlua::{Lua, Value, Variadic};
use std::sync::{Arc, Mutex};

fn run(source: &str) -> Result<Vec<String>, String> {
    let lua = Lua::new();
    let lines = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&lines);
    let print = lua
        .create_function(move |_, args: Variadic<Value>| {
            let text: Vec<String> = args
                .iter()
                .map(|v| match v {
                    Value::String(s) => s.to_string_lossy().to_string(),
                    other => format!("{other:?}"),
                })
                .collect();
            sink.lock().unwrap().push(text.join("\t"));
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    lua.globals().set("print", print).map_err(|e| e.to_string())?;
    lua.load(source).exec().map_err(|e| e.to_string())?;
    let out = lines.lock().unwrap().clone();
    Ok(out)
}

fn same(source: &str) -> String {
    let before = run(source).expect("the original runs");
    let out = obfuscate(source, &Options::default()).expect("obfuscates");
    let after = run(&out).unwrap_or_else(|e| panic!("the obfuscated code fails: {e}\n{out}"));
    assert_eq!(before, after, "different output\n{out}");
    out
}

#[test]
fn scoping_rules_survive() {
    let out = same(
        r#"
local counter = 10
local function bump(step, ...)
  local counter = counter + step   -- reads the outer counter
  local extra = select('#', ...)
  return counter + extra
end
print(bump(5, 1, 2))
do local counter = 'inner' print(counter) end
print(counter)
for index = 1, 3 do local squared = index * index print(squared) end
for key, value in pairs({ alpha = 1 }) do print(key, value) end
local n = 0
repeat local stop = n >= 2 n = n + 1 until stop   -- `until` sees the block's local
print(n)
local fact
fact = function(x) if x <= 1 then return 1 end return x * fact(x - 1) end
print(fact(5))
local function rec(depth) if depth == 0 then return 'done' end return rec(depth - 1) end
print(rec(3))
"#,
    );
    let words: std::collections::HashSet<&str> =
        out.split(|c: char| !(c.is_alphanumeric() || c == '_')).collect();
    for name in ["counter", "bump", "step", "extra", "index", "squared", "stop", "fact", "depth"] {
        assert!(!words.contains(name), "{name} is still in the output");
    }
}

#[test]
fn globals_fields_and_methods_keep_their_names() {
    let out = same(
        r#"
Account = { balance = 0 }
function Account:deposit(amount) self.balance = self.balance + amount return self end
function Account.describe(account) return 'balance ' .. account.balance end
local acct = setmetatable({ balance = 5 }, { __index = Account })
acct:deposit(10)
print(Account.describe(acct), acct.balance)
local t = { ['key with spaces'] = 1, plain = 2 }
print(t['key with spaces'], t.plain)
GlobalCounter = 3
local function readGlobal() return GlobalCounter end
print(readGlobal())
"#,
    );
    assert!(out.contains("Account"));
    assert!(out.contains("deposit"));
    assert!(out.contains("GlobalCounter"));
}

#[test]
fn strings_are_hidden_and_decode_exactly() {
    let source = r#"
local secret = "s3cr3t-api-key"
print(secret)
print("tab\tnew\nline", 'single \'quoted\'', "\x41\66\u{48}\u{20AC}", "a\z
      b")
print([[long
string]], [==[with ]] inside]==])
print(string.format("%d items", 3))
print(("x"):rep(3))
local function f(s) return s .. "!" end
print(f"call without parens", #"")
"#;
    let out = same(source);
    assert!(!out.contains("s3cr3t"));
    assert!(!out.contains("items"));
}

#[test]
fn varargs_goto_and_env_work() {
    same(
        r#"
local function pack(...) local t = table.pack(...) return t.n end
print(pack(1, nil, 3))
local i = 1
::top::
if i < 3 then i = i + 1 goto top end
print(i)
do
  local _ENV = { print = print, x = 'from env' }
  print(x)
end
local a <const> = 7
print(a)
"#,
    );
}

#[test]
fn closures_and_upvalues_work() {
    same(
        r#"
local function makeCounter()
  local count = 0
  return function() count = count + 1 return count end
end
local c1, c2 = makeCounter(), makeCounter()
c1() c1()
print(c1(), c2())
local list = {}
for idx = 1, 3 do list[idx] = function() return idx end end
print(list[1](), list[3]())
"#,
    );
}

#[test]
fn errors_are_reported_not_hidden() {
    assert!(matches!(obfuscate("local = 1", &Options::default()), Err(Error::Parse(_))));
}

#[test]
fn different_seeds_give_different_output() {
    let src = "local value = 'x' print(value)";
    let a = obfuscate(src, &Options { seed: 1, ..Options::default() }).unwrap();
    let b = obfuscate(src, &Options { seed: 2, ..Options::default() }).unwrap();
    assert_ne!(a, b);
}

#[test]
fn utf8_escape_matches_lua() {
    for code in [0x41u32, 0x7ff, 0x800, 0xffff, 0x10000, 0x10ffff, 0x7fff_ffff] {
        let src = format!("print(#\"\\u{{{code:X}}}\", \"\\u{{{code:X}}}\" == \"\\u{{{code:X}}}\")");
        same(&src);
        let mut mine = Vec::new();
        utf8_extended(code, &mut mine);
        let lua = Lua::new();
        let theirs: mlua::LuaString = lua.load(format!("return \"\\u{{{code:X}}}\"")).eval().unwrap();
        assert_eq!(mine, theirs.as_bytes().to_vec(), "U+{code:X}");
    }
}

/// `ROMEVI_LUA_CORPUS=<folder> cargo test -- --ignored corpus`: every `.lua` file under the folder
/// (for example a server's resources) must obfuscate and still parse, and must still load under
/// Lua 5.4 (compiled, not run: real resources call game APIs).
#[test]
#[ignore]
fn corpus() {
    let root = std::env::var("ROMEVI_LUA_CORPUS").expect("ROMEVI_LUA_CORPUS");
    let mut stack = vec![std::path::PathBuf::from(root)];
    let mut files = 0;
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "lua") {
                let source = std::fs::read_to_string(&path).unwrap();
                let out = obfuscate(&source, &Options::default())
                    .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                Lua::new()
                    .load(&out)
                    .into_function()
                    .unwrap_or_else(|e| panic!("{} does not compile: {e}", path.display()));
                files += 1;
            }
        }
    }
    assert!(files > 0);
    println!("{files} files");
}
