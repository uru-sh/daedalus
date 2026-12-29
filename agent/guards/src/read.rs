//! The repository's files, each split into its code and its comments. Both
//! keep every line where it was: what is not theirs is blank.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::exceptions::git;

pub struct Repo {
    pub root: PathBuf,
    /// Every file git has, and those it does not know yet. What it ignores is made by a build.
    pub files: BTreeSet<String>,
}

impl Repo {
    pub fn open() -> Self {
        Self::at(&root())
    }

    /// Without git beside it a folder is what a build was given: all of it.
    pub fn at(root: &Path) -> Self {
        let mut files = BTreeSet::new();
        if root.join(".git").exists() {
            let all = [
                "ls-files",
                "-z",
                "--cached",
                "--others",
                "--exclude-standard",
            ];
            let list = git(root, &all).expect("git lists the files");
            let there = |f: &&str| root.join(f).is_file();
            files.extend(list.split_terminator('\0').filter(there).map(Into::into));
        } else {
            walk(root, "", &mut files);
        }
        assert!(!files.is_empty(), "no file in {}", root.display());
        let root = root.to_path_buf();
        Self { root, files }
    }

    pub fn text(&self, file: &str) -> String {
        let bytes = std::fs::read(self.root.join(file)).unwrap_or_default();
        String::from_utf8_lossy(&bytes).into_owned()
    }

    /// The Rust that is ours, tests included.
    pub fn rust(&self) -> impl Iterator<Item = &String> {
        self.files.iter().filter(|f| f.ends_with(".rs"))
    }
}

/// The root of this repository.
pub(crate) fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn walk(root: &Path, folder: &str, files: &mut BTreeSet<String>) {
    for entry in std::fs::read_dir(root.join(folder)).expect("a folder") {
        let entry = entry.expect("an entry");
        let path = format!("{folder}{}", entry.file_name().to_string_lossy());
        // A link to a folder is that folder a second time.
        if entry.file_type().expect("a type").is_dir() {
            walk(root, &format!("{path}/"), files);
        } else if entry.path().is_file() {
            files.insert(path);
        }
    }
}

pub struct Split {
    pub code: String,
    pub comments: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Rust,
    /// `//` and `/* */`, with `'`, `"` and `` ` `` strings.
    Slashes,
    /// `#`, and Nix's `/* */`.
    Hash,
    /// `<!-- -->`
    Markup,
    /// `--`
    Sql,
}

fn kind(file: &str) -> Option<Kind> {
    let name = file.rsplit('/').next().unwrap_or(file);
    Some(match name.rsplit_once('.').map(|(_, ext)| ext)? {
        "rs" => Kind::Rust,
        "ts" | "tsx" | "js" | "mjs" | "cjs" | "swift" | "go" | "css" => Kind::Slashes,
        "nix" | "sh" | "py" | "yml" | "yaml" | "toml" | "ps1" => Kind::Hash,
        "html" | "xml" | "svg" => Kind::Markup,
        "sql" => Kind::Sql,
        _ => return None,
    })
}

/// None for a file that has no comments we can read.
pub fn split(file: &str, text: &str) -> Option<Split> {
    let kind = kind(file)?;
    let mut s = Splitter {
        code: String::with_capacity(text.len()),
        comments: String::with_capacity(text.len()),
    };
    match kind {
        Kind::Rust => s.slashes(text, true),
        Kind::Slashes => s.slashes(text, false),
        Kind::Hash => s.hash(text),
        Kind::Markup => s.between(text, "<!--", "-->"),
        Kind::Sql => s.lines(text, "--"),
    }
    Some(Split {
        code: s.code,
        comments: s.comments,
    })
}

struct Splitter {
    code: String,
    comments: String,
}

#[derive(Clone, Copy)]
enum To {
    Code,
    Comment,
    /// What a string says: neither.
    Neither,
}

impl Splitter {
    fn put(&mut self, text: &str, to: To) {
        for c in text.chars() {
            let blank = if c == '\n' { '\n' } else { ' ' };
            self.code
                .push(if matches!(to, To::Code) { c } else { blank });
            self.comments
                .push(if matches!(to, To::Comment) { c } else { blank });
        }
    }

    fn slashes(&mut self, text: &str, rust: bool) {
        let mut rest = text;
        // What came just before, to tell `r"` from a name that ends in r.
        let mut before = ' ';
        while let Some(c) = rest.chars().next() {
            let word = before.is_alphanumeric() || before == '_';
            let (len, to) = if rest.starts_with("//") && before != ':' {
                (rest.find('\n').unwrap_or(rest.len()), To::Comment)
            } else if rest.starts_with("/*") {
                (block(rest, rust), To::Comment)
            } else if let Some(len) = (rust && !word).then(|| raw(rest)).flatten() {
                (len, To::Neither)
            } else if c == '"' {
                (quoted(rest, '"', rust), To::Neither)
            } else if c == '`' && !rust {
                (quoted(rest, '`', true), To::Neither)
            } else if c == '\'' {
                let len = if rust {
                    letter(rest)
                } else {
                    quoted(rest, '\'', false)
                };
                (len, if len > 1 { To::Neither } else { To::Code })
            } else {
                (c.len_utf8(), To::Code)
            };
            let (now, then) = rest.split_at(len);
            self.put(now, to);
            before = now.chars().last().unwrap_or(' ');
            rest = then;
        }
    }

    fn hash(&mut self, text: &str) {
        let mut inside = false;
        for line in text.split_inclusive('\n') {
            let open = line.trim_start().starts_with("/*");
            if inside || open {
                inside = !line.contains("*/");
                self.put(line, To::Comment);
                continue;
            }
            let at = line.char_indices().find(|&(i, c)| {
                let before = &line[..i];
                c == '#'
                    && (before.is_empty() || before.ends_with(char::is_whitespace))
                    && before.matches('"').count() % 2 == 0
            });
            let (code, comment) = line.split_at(at.map_or(line.len(), |(i, _)| i));
            self.put(code, To::Code);
            self.put(comment, To::Comment);
        }
    }

    fn lines(&mut self, text: &str, mark: &str) {
        for line in text.split_inclusive('\n') {
            let (code, comment) = line.split_at(line.find(mark).unwrap_or(line.len()));
            self.put(code, To::Code);
            self.put(comment, To::Comment);
        }
    }

    fn between(&mut self, text: &str, open: &str, close: &str) {
        let mut rest = text;
        while let Some(at) = rest.find(open) {
            let end = rest[at..]
                .find(close)
                .map_or(rest.len(), |e| at + e + close.len());
            self.put(&rest[..at], To::Code);
            self.put(&rest[at..end], To::Comment);
            rest = &rest[end..];
        }
        self.put(rest, To::Code);
    }
}

/// A `/* */`, and in Rust those inside it.
fn block(text: &str, nested: bool) -> usize {
    let (mut at, mut depth) = (2, 1);
    while depth > 0 {
        let Some(close) = text[at..].find("*/") else {
            return text.len();
        };
        match text[at..at + close].find("/*").filter(|_| nested) {
            Some(open) => (at, depth) = (at + open + 2, depth + 1),
            None => (at, depth) = (at + close + 2, depth - 1),
        }
    }
    at
}

/// `r"…"`, `r#"…"#`, `br"…"`: how long it is.
fn raw(text: &str) -> Option<usize> {
    let after = text.strip_prefix('b').unwrap_or(text).strip_prefix('r')?;
    let marks = after.len() - after.trim_start_matches('#').len();
    let body = after[marks..].strip_prefix('"')?;
    let end = format!("\"{}", "#".repeat(marks));
    let start = text.len() - body.len();
    Some(
        body.find(&end)
            .map_or(text.len(), |e| start + e + end.len()),
    )
}

/// A quoted string; one that may not go over a line ends with its line, so
/// that an apostrophe in a page's words costs one line and no more.
fn quoted(text: &str, quote: char, lines: bool) -> usize {
    let mut escaped = false;
    for (i, c) in text.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '\n' if !lines => return i,
            c if c == quote => return i + c.len_utf8(),
            _ => {}
        }
    }
    text.len()
}

/// `'x'` or `'\n'` whole; the mark alone when it begins a lifetime.
fn letter(text: &str) -> usize {
    let mut all = text.char_indices().skip(1);
    match (all.next(), all.next()) {
        (Some((_, '\\')), Some(_)) => text[3..].find('\'').map_or(1, |e| e + 4),
        (Some(_), Some((i, '\''))) => i + 1,
        _ => 1,
    }
}

/// The code of a Rust file without what only its tests have.
pub fn shipped(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let mut rest = code;
    while let Some(at) = rest.find("#[cfg(") {
        let end = rest[at..].find(")]").map_or(rest.len(), |e| at + e + 2);
        let test = rest[at..end]
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| w == "test")
            && !rest[at..end].contains("not(test");
        let end = if test { end + item(&rest[end..]) } else { end };
        out.push_str(&rest[..at]);
        if test {
            out.extend(rest[at..end].chars().filter(|c| *c == '\n'));
        } else {
            out.push_str(&rest[at..end]);
        }
        rest = &rest[end..];
    }
    out + rest
}

/// How long the item is that follows an attribute: to its `;`, or to the end
/// of its block.
fn item(code: &str) -> usize {
    let mut depth = 0_i32;
    for (i, c) in code.char_indices() {
        match c {
            '{' | '(' | '[' => depth += 1,
            '}' | ')' | ']' => {
                depth -= 1;
                if c == '}' && depth == 0 {
                    return i + 1;
                }
                if depth < 0 {
                    return i;
                }
            }
            ';' | ',' if depth == 0 => return i + 1,
            _ => {}
        }
    }
    code.len()
}
