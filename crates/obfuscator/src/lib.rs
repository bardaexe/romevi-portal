//! Lua 5.4 obfuscation for LeonidaMP assets.
//!
//! Three transforms, each one semantics-preserving:
//!
//! - **Locals renamed.** Every local variable, parameter and loop variable gets a meaningless
//!   name. Resolution follows Lua's scoping exactly (a `local x = x` reads the outer `x`, a
//!   `repeat` block's locals are visible in its `until`, a method's implicit `self`). Globals,
//!   fields, method names, labels and `_ENV` keep their names, because code elsewhere can see them.
//! - **Strings hidden.** String literals move into one table, XOR-encoded with a per-file key
//!   stream, and are decoded on first use (`D[3]` instead of `"secret"`).
//! - **Layout removed.** Comments and formatting are dropped.
//!
//! The result is parsed again before it is returned, so a transform that ever produced invalid Lua
//! fails loudly here instead of on a server. Anything the resolver does not understand is an error,
//! never a silent skip: a half-renamed file would break at runtime.
//!
//! This raises the cost of reading and reusing a script; it cannot make code that runs on a
//! player's PC secret. Server-side scripts are protected by encryption on top of this (the portal
//! only hands their keys to the licensed server).

#![cfg_attr(test, allow(clippy::unwrap_used))]

use std::collections::{HashMap, HashSet};

use full_moon::ast::{
    Block, Call, Expression, Field, FunctionArgs, FunctionBody, Index, LastStmt, Parameter,
    Prefix, Stmt, Suffix, Var,
};
use full_moon::tokenizer::{Lexer, LexerResult, Token, TokenReference, TokenType};
use full_moon::LuaVersion;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the script is not valid Lua 5.4: {0}")]
    Parse(String),
    #[error("the script uses a construct the obfuscator does not support: {0}")]
    Unsupported(&'static str),
    #[error("a string literal could not be read: {0}")]
    BadString(String),
    #[error("internal obfuscator error: {0}")]
    Internal(String),
}

/// What to apply. The default applies everything.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub rename_locals: bool,
    pub encode_strings: bool,
    /// Varies the names and the string key stream between files and versions.
    pub seed: u64,
}

impl Default for Options {
    fn default() -> Self {
        Self { rename_locals: true, encode_strings: true, seed: 0x5eed_1e0d_a000_0001 }
    }
}

/// Obfuscates one Lua 5.4 source file.
pub fn obfuscate(source: &str, options: &Options) -> Result<String, Error> {
    let source = source.strip_prefix('\u{feff}').unwrap_or(source);
    let parsed = full_moon::parse_fallible(source, LuaVersion::lua54());
    if let Some(error) = parsed.errors().first() {
        return Err(Error::Parse(error.error_message().into_owned()));
    }
    let ast = parsed.into_ast();
    let tokens = match Lexer::new(source, LuaVersion::lua54()).collect() {
        LexerResult::Ok(tokens) => tokens,
        LexerResult::Recovered(_, errors) | LexerResult::Fatal(errors) => {
            return Err(Error::Parse(
                errors.first().map(|e| e.to_string()).unwrap_or_default(),
            ));
        }
    };

    let taken: HashSet<String> = tokens
        .iter()
        .filter_map(|t| match t.token_type() {
            TokenType::Identifier { identifier } => Some(identifier.to_string()),
            _ => None,
        })
        .collect();
    let mut names = Names::new(options.seed, taken);

    let mut resolver = Resolver {
        scopes: vec![Vec::new()],
        renames: HashMap::new(),
        call_strings: HashSet::new(),
        names: &mut names,
        rename: options.rename_locals,
    };
    resolver.block(ast.nodes())?;
    let Resolver { renames, call_strings, .. } = resolver;

    let mut strings = Strings::default();
    let decoder = options.encode_strings.then(|| names.fresh());
    let mut out = Output::default();
    for token in &tokens {
        let at = token.start_position().bytes();
        match token.token_type() {
            TokenType::Whitespace { .. }
            | TokenType::SingleLineComment { .. }
            | TokenType::MultiLineComment { .. }
            | TokenType::Shebang { .. }
            | TokenType::Eof => {}
            TokenType::Identifier { identifier } => match renames.get(&at) {
                Some(new) => out.push(new),
                None => out.push(identifier.as_str()),
            },
            TokenType::StringLiteral { literal, multi_line_depth, quote_type } => {
                let Some(decoder) = &decoder else {
                    out.push(&token.to_string());
                    continue;
                };
                let bytes = string_value(literal.as_str(), *multi_line_depth, *quote_type)?;
                let index = strings.intern(bytes);
                if call_strings.contains(&at) {
                    out.push(&format!("({decoder}[{index}])"));
                } else {
                    out.push(&format!("{decoder}[{index}]"));
                }
            }
            _ => out.push(&token.to_string()),
        }
    }

    let mut result = String::new();
    if let Some(decoder) = &decoder
        && !strings.list.is_empty() {
            result.push_str(&strings.prelude(decoder, &mut names, options.seed));
            result.push('\n');
        }
    result.push_str(&out.text);
    result.push('\n');

    let check = full_moon::parse_fallible(&result, LuaVersion::lua54());
    if let Some(error) = check.errors().first() {
        return Err(Error::Internal(format!(
            "the output does not parse: {}",
            error.error_message()
        )));
    }
    Ok(result)
}

/// Tokens joined by single spaces (always safe in Lua: `- -x` stays two minus signs, `1 ..`
/// stays a number and a concatenation), with a line break now and then.
#[derive(Default)]
struct Output {
    text: String,
    line: usize,
}

impl Output {
    fn push(&mut self, token: &str) {
        if !self.text.is_empty() {
            if self.line >= 160 {
                self.text.push('\n');
                self.line = 0;
            } else {
                self.text.push(' ');
                self.line += 1;
            }
        }
        self.text.push_str(token);
        self.line += token.len();
    }
}

/// Fresh, meaningless names (`IlIllIlIIl`) that collide with nothing in the file. They use only
/// `I` and `l`, so they can never be a Lua keyword.
struct Names {
    state: u64,
    used: HashSet<String>,
}

impl Names {
    fn new(seed: u64, taken: HashSet<String>) -> Self {
        Self { state: seed | 1, used: taken }
    }

    fn next(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }

    fn fresh(&mut self) -> String {
        loop {
            let r = self.next();
            let len = 10 + (r % 6) as usize;
            let mut name = String::with_capacity(len);
            name.push('I');
            for bit in 1..len {
                name.push(if (r >> bit) & 1 == 1 { 'I' } else { 'l' });
            }
            if self.used.insert(name.clone()) {
                return name;
            }
        }
    }
}

/// One local binding: its name in the source, and its new name (None: kept, for `self` and `_ENV`).
type Binding = (String, Option<String>);

struct Resolver<'n> {
    scopes: Vec<Vec<Binding>>,
    /// Identifier token (by its byte offset) to its new name.
    renames: HashMap<usize, String>,
    /// String tokens that are a call's only argument (`f "x"`): they need parentheses once replaced.
    call_strings: HashSet<usize>,
    names: &'n mut Names,
    rename: bool,
}

fn ident(token: &TokenReference) -> Result<(usize, String), Error> {
    let t: &Token = token.token();
    match t.token_type() {
        TokenType::Identifier { identifier } => {
            Ok((t.start_position().bytes(), identifier.to_string()))
        }
        _ => Err(Error::Internal("expected an identifier".into())),
    }
}

impl Resolver<'_> {
    fn push(&mut self) {
        self.scopes.push(Vec::new());
    }

    fn pop(&mut self) {
        self.scopes.pop();
    }

    fn declare(&mut self, token: &TokenReference) -> Result<(), Error> {
        let (at, name) = ident(token)?;
        // `_ENV` as a local changes where globals resolve: its name has to stay.
        let new = (self.rename && name != "_ENV").then(|| self.names.fresh());
        if let Some(new) = &new {
            self.renames.insert(at, new.clone());
        }
        self.scopes
            .last_mut()
            .ok_or(Error::Internal("no scope".into()))?
            .push((name, new));
        Ok(())
    }

    /// A local that keeps its name (a method's implicit `self`).
    fn declare_fixed(&mut self, name: &str) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.push((name.to_owned(), None));
        }
    }

    fn reference(&mut self, token: &TokenReference) -> Result<(), Error> {
        let (at, name) = ident(token)?;
        let found = self
            .scopes
            .iter()
            .rev()
            .find_map(|scope| scope.iter().rev().find(|(n, _)| *n == name));
        if let Some((_, Some(new))) = found {
            self.renames.insert(at, new.clone());
        }
        Ok(())
    }

    fn block(&mut self, block: &Block) -> Result<(), Error> {
        for stmt in block.stmts() {
            self.stmt(stmt)?;
        }
        match block.last_stmt() {
            None | Some(LastStmt::Break(_)) => Ok(()),
            Some(LastStmt::Return(ret)) => self.expressions(ret.returns().iter()),
            Some(_) => Err(Error::Unsupported("last statement")),
        }
    }

    /// A block in its own scope.
    fn scoped(&mut self, block: &Block) -> Result<(), Error> {
        self.push();
        let result = self.block(block);
        self.pop();
        result
    }

    fn stmt(&mut self, stmt: &Stmt) -> Result<(), Error> {
        match stmt {
            Stmt::Assignment(a) => {
                for var in a.variables() {
                    self.var(var)?;
                }
                self.expressions(a.expressions().iter())
            }
            Stmt::Do(d) => self.scoped(d.block()),
            Stmt::FunctionCall(call) => {
                self.prefix(call.prefix())?;
                self.suffixes(call.suffixes())
            }
            Stmt::FunctionDeclaration(f) => {
                // `function a.b:c()`: `a` is a variable (maybe a local), `b` and `c` are fields.
                let first = f
                    .name()
                    .names()
                    .iter()
                    .next()
                    .ok_or(Error::Internal("function without a name".into()))?;
                self.reference(first)?;
                self.function_body(f.body(), f.name().method_name().is_some())
            }
            Stmt::GenericFor(f) => {
                self.expressions(f.expressions().iter())?;
                self.push();
                for name in f.names() {
                    self.declare(name)?;
                }
                let result = self.block(f.block());
                self.pop();
                result
            }
            Stmt::If(i) => {
                self.expression(i.condition())?;
                self.scoped(i.block())?;
                for branch in i.else_if().into_iter().flatten() {
                    self.expression(branch.condition())?;
                    self.scoped(branch.block())?;
                }
                match i.else_block() {
                    Some(block) => self.scoped(block),
                    None => Ok(()),
                }
            }
            Stmt::LocalAssignment(l) => {
                // The values are evaluated before the new names exist: `local x = x`.
                self.expressions(l.expressions().iter())?;
                for name in l.names() {
                    self.declare(name)?;
                }
                Ok(())
            }
            Stmt::LocalFunction(f) => {
                // Visible inside its own body, so it can call itself.
                self.declare(f.name())?;
                self.function_body(f.body(), false)
            }
            Stmt::NumericFor(f) => {
                self.expression(f.start())?;
                self.expression(f.end())?;
                if let Some(step) = f.step() {
                    self.expression(step)?;
                }
                self.push();
                self.declare(f.index_variable())?;
                let result = self.block(f.block());
                self.pop();
                result
            }
            Stmt::Repeat(r) => {
                // The block's locals are visible in `until`.
                self.push();
                let result = self.block(r.block()).and_then(|()| self.expression(r.until()));
                self.pop();
                result
            }
            Stmt::While(w) => {
                self.expression(w.condition())?;
                self.scoped(w.block())
            }
            // Labels and gotos have their own namespace: kept as they are.
            Stmt::Goto(_) | Stmt::Label(_) => Ok(()),
            _ => Err(Error::Unsupported("statement")),
        }
    }

    fn function_body(&mut self, body: &FunctionBody, method: bool) -> Result<(), Error> {
        self.push();
        if method {
            self.declare_fixed("self");
        }
        let mut result = Ok(());
        for parameter in body.parameters() {
            match parameter {
                Parameter::Name(name) => {
                    if let Err(e) = self.declare(name) {
                        result = Err(e);
                    }
                }
                Parameter::Ellipsis(_) => {}
                _ => result = Err(Error::Unsupported("parameter")),
            }
        }
        let result = result.and_then(|()| self.block(body.block()));
        self.pop();
        result
    }

    fn expressions<'a>(&mut self, list: impl Iterator<Item = &'a Expression>) -> Result<(), Error> {
        for e in list {
            self.expression(e)?;
        }
        Ok(())
    }

    fn expression(&mut self, e: &Expression) -> Result<(), Error> {
        match e {
            Expression::BinaryOperator { lhs, rhs, .. } => {
                self.expression(lhs)?;
                self.expression(rhs)
            }
            Expression::Parentheses { expression, .. }
            | Expression::UnaryOperator { expression, .. } => self.expression(expression),
            Expression::Function(f) => self.function_body(f.body(), false),
            Expression::FunctionCall(call) => {
                self.prefix(call.prefix())?;
                self.suffixes(call.suffixes())
            }
            Expression::TableConstructor(t) => self.fields(t.fields().iter()),
            Expression::Number(_) | Expression::String(_) | Expression::Symbol(_) => Ok(()),
            Expression::Var(v) => self.var(v),
            _ => Err(Error::Unsupported("expression")),
        }
    }

    fn var(&mut self, var: &Var) -> Result<(), Error> {
        match var {
            Var::Name(name) => self.reference(name),
            Var::Expression(v) => {
                self.prefix(v.prefix())?;
                self.suffixes(v.suffixes())
            }
            _ => Err(Error::Unsupported("variable")),
        }
    }

    fn prefix(&mut self, prefix: &Prefix) -> Result<(), Error> {
        match prefix {
            Prefix::Name(name) => self.reference(name),
            Prefix::Expression(e) => self.expression(e),
            _ => Err(Error::Unsupported("prefix")),
        }
    }

    fn suffixes<'a>(&mut self, suffixes: impl Iterator<Item = &'a Suffix>) -> Result<(), Error> {
        for suffix in suffixes {
            match suffix {
                Suffix::Index(Index::Brackets { expression, .. }) => self.expression(expression)?,
                Suffix::Index(Index::Dot { .. }) => {}
                Suffix::Call(Call::AnonymousCall(args)) => self.args(args)?,
                Suffix::Call(Call::MethodCall(m)) => self.args(m.args())?,
                _ => return Err(Error::Unsupported("suffix")),
            }
        }
        Ok(())
    }

    fn args(&mut self, args: &FunctionArgs) -> Result<(), Error> {
        match args {
            FunctionArgs::Parentheses { arguments, .. } => self.expressions(arguments.iter()),
            FunctionArgs::String(token) => {
                self.call_strings.insert(token.token().start_position().bytes());
                Ok(())
            }
            FunctionArgs::TableConstructor(t) => self.fields(t.fields().iter()),
            _ => Err(Error::Unsupported("call arguments")),
        }
    }

    fn fields<'a>(&mut self, fields: impl Iterator<Item = &'a Field>) -> Result<(), Error> {
        for field in fields {
            match field {
                Field::ExpressionKey { key, value, .. } => {
                    self.expression(key)?;
                    self.expression(value)?;
                }
                Field::NameKey { value, .. } => self.expression(value)?,
                Field::NoKey(value) => self.expression(value)?,
                _ => return Err(Error::Unsupported("table field")),
            }
        }
        Ok(())
    }
}

/// The bytes a string literal stands for, decoding Lua 5.4's escapes.
fn string_value(
    literal: &str,
    long_depth: usize,
    quote: full_moon::tokenizer::StringLiteralQuoteType,
) -> Result<Vec<u8>, Error> {
    use full_moon::tokenizer::StringLiteralQuoteType as Q;
    let _ = long_depth;
    if matches!(quote, Q::Brackets) {
        // A long string: no escapes; a first newline is dropped and newlines are normalised.
        let raw = literal.as_bytes();
        let mut start = 0;
        if raw.starts_with(b"\r\n") || raw.starts_with(b"\n\r") {
            start = 2;
        } else if raw.starts_with(b"\n") || raw.starts_with(b"\r") {
            start = 1;
        }
        return Ok(normalise_newlines(&raw[start..]));
    }
    unescape(literal.as_bytes()).map_err(Error::BadString)
}

fn normalise_newlines(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        match raw[i] {
            b'\r' | b'\n' => {
                out.push(b'\n');
                let pair = raw.get(i + 1).is_some_and(|&n| (n == b'\r' || n == b'\n') && n != raw[i]);
                i += if pair { 2 } else { 1 };
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    out
}

fn unescape(s: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] != b'\\' {
            out.push(s[i]);
            i += 1;
            continue;
        }
        i += 1;
        let c = *s.get(i).ok_or("a lone backslash at the end")?;
        match c {
            b'a' => { out.push(7); i += 1; }
            b'b' => { out.push(8); i += 1; }
            b'f' => { out.push(12); i += 1; }
            b'n' => { out.push(b'\n'); i += 1; }
            b'r' => { out.push(b'\r'); i += 1; }
            b't' => { out.push(b'\t'); i += 1; }
            b'v' => { out.push(11); i += 1; }
            b'\\' | b'"' | b'\'' => { out.push(c); i += 1; }
            b'\n' | b'\r' => {
                // A backslash before a line break is a line break (`\r\n` and `\n\r` count once).
                out.push(b'\n');
                let pair = s.get(i + 1).is_some_and(|&n| (n == b'\r' || n == b'\n') && n != c);
                i += if pair { 2 } else { 1 };
            }
            b'z' => {
                i += 1;
                while s.get(i).is_some_and(|b| b.is_ascii_whitespace()) {
                    i += 1;
                }
            }
            b'x' => {
                let hex = s.get(i + 1..i + 3).ok_or("a short \\x escape")?;
                let text = std::str::from_utf8(hex).map_err(|_| "a bad \\x escape")?;
                out.push(u8::from_str_radix(text, 16).map_err(|_| "a bad \\x escape")?);
                i += 3;
            }
            b'u' => {
                if s.get(i + 1) != Some(&b'{') {
                    return Err("a \\u escape without braces".into());
                }
                let close = s[i + 2..].iter().position(|&b| b == b'}').ok_or("an unclosed \\u escape")?;
                let text = std::str::from_utf8(&s[i + 2..i + 2 + close]).map_err(|_| "a bad \\u escape")?;
                let code = u32::from_str_radix(text, 16).map_err(|_| "a bad \\u escape")?;
                if code >= 1 << 31 {
                    return Err("a \\u escape out of range".into());
                }
                utf8_extended(code, &mut out);
                i += 3 + close;
            }
            b'0'..=b'9' => {
                let mut value: u32 = 0;
                let mut n = 0;
                while n < 3 && s.get(i).is_some_and(u8::is_ascii_digit) {
                    value = value * 10 + u32::from(s[i] - b'0');
                    i += 1;
                    n += 1;
                }
                out.push(u8::try_from(value).map_err(|_| "a decimal escape over 255")?);
            }
            _ => return Err(format!("an unknown escape \\{}", c as char)),
        }
    }
    Ok(out)
}

/// UTF-8 as Lua 5.4 writes it, up to 2^31 (sequences up to six bytes).
fn utf8_extended(code: u32, out: &mut Vec<u8>) {
    if code < 0x80 {
        out.push(code as u8);
        return;
    }
    let mut buf = [0u8; 8];
    let mut n = 0;
    let mut x = code;
    let mut limit = 0x3f; // the most bits that still fit in the first byte
    loop {
        buf[7 - n] = 0x80 | (x & 0x3f) as u8;
        n += 1;
        x >>= 6;
        limit >>= 1;
        if x <= limit {
            break;
        }
    }
    let lead = ((!limit << 1) | x) as u8;
    buf[7 - n] = lead;
    n += 1;
    out.extend_from_slice(&buf[8 - n..]);
}

/// The string table, and the Lua that decodes it.
#[derive(Default)]
struct Strings {
    list: Vec<Vec<u8>>,
    index: HashMap<Vec<u8>, usize>,
}

/// The key stream both sides use: per string, a start from the seed and the index, then an LCG.
fn key_start(seed: u64, index: usize) -> u32 {
    ((seed % 251 + index as u64 * 7919) % 256) as u32
}

impl Strings {
    /// The 1-based index of `bytes` in the table.
    fn intern(&mut self, bytes: Vec<u8>) -> usize {
        if let Some(&i) = self.index.get(&bytes) {
            return i;
        }
        self.list.push(bytes.clone());
        let i = self.list.len();
        self.index.insert(bytes, i);
        i
    }

    fn prelude(&self, decoder: &str, names: &mut Names, seed: u64) -> String {
        let [ch, by, cat, raw, t, i, s, o, x, j, v] = std::array::from_fn(|_| names.fresh());
        let mut table = String::new();
        for (n, bytes) in self.list.iter().enumerate() {
            let mut k = key_start(seed, n + 1);
            table.push('"');
            for &b in bytes {
                k = (k * 73 + 41) % 256;
                table.push_str(&format!("\\{}", b ^ k as u8));
            }
            table.push_str("\",");
        }
        let start = seed % 251;
        format!(
            "local {decoder} do local {ch},{by},{cat}=string.char,string.byte,table.concat \
             local {raw}={{{table}}} \
             {decoder}=setmetatable({{}},{{__index=function({t},{i}) \
             local {s}={raw}[{i}] if {s}==nil then return nil end \
             local {o}={{}} local {x}=({start}+{i}*7919)%256 \
             for {j}=1,#{s} do {x}=({x}*73+41)%256 {o}[{j}]={ch}({by}({s},{j})~{x}) end \
             local {v}={cat}({o}) {t}[{i}]={v} return {v} end}}) end"
        )
    }
}

#[cfg(test)]
mod tests;
