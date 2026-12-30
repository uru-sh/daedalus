//! Every sentence about a folder, in one list: what the home's page shows and
//! `daedalus check` prints. The contract's table (section 8) has the ones a
//! person meets most, and a test holds the two together.

/// One sentence, with its gaps in `{}`.
pub struct Sentence {
    pub what: &'static str,
    pub text: &'static str,
}

macro_rules! sentences {
    ($($name:ident: $what:literal, $text:literal;)*) => {
        $(pub const $name: &Sentence = &Sentence { what: $what, text: $text };)*
        pub const ALL: &[&Sentence] = &[$($name),*];
    };
}

sentences! {
    // The table of the contract, in its order.
    NEWER: "A newer contract",
        "{folder}: made for a newer Daedalus (it uses version {version}, this one reads up to {newest}). Update Daedalus, then look again";
    UNKNOWN_WORD: "Unknown word",
        "{at}: \"{word}\" is not a word here.{hint}";
    UNKNOWN_FILE: "Unknown file",
        "{folder}: \"{file}\" is not a file Daedalus reads. A folder cannot bring a program: put it in the container";
    OTHER_ID: "Folder and id differ",
        "{folder}: the folder is called {folder} and {file} says {id}. Give both the same name";
    NO_PICTURE: "No picture",
        "{folder}: add icon.svg or icon.png";
    TAKEN: "Name taken",
        "There is already an app called {id}. Give this folder and its id another name, for example {id}-2";
    WAITS: "Ours has the name of yours",
        "Daedalus has an app called {id} too, and in this home the name {name} was yours first. Yours stays as it is, and ours waits";
    MEETS: "Two names that meet",
        "{folder}: the name {name} is already taken by {what}. Give one of the two another name";
    CORE: "A name of Daedalus",
        "{folder}: Daedalus itself uses the name {id}. Give this folder and its id another name, for example {id}-2";
    UNMET: "A need nobody meets",
        "{name} needs {need}, and no app here offers one. Add {who} that offers \"{offer}\"";
    NO_VERSION: "No version",
        "{folder}: nobody said which version works. Add versions.json, or choose one on its page";
    NOT_HERE: "Not for this computer",
        "{name} has no build for this computer ({platform})";
    NOT_HELD: "Says it needs no internet",
        "{name} says it needs no internet. This home does not hold it back yet";
    NOT_DRAWN: "A page nobody draws yet",
        "{name} brings a page.json. This home does not draw it yet, and shows the page every app has";
    NOT_GIVEN: "A need nobody can meet yet",
        "{name} asks for {need}. This home cannot give it yet. {lost}";
    NOTHING: "A name that is nothing",
        "{at}: @{name}@ is used, but {place} has no \"{id}\"";
    SAMPLE: "Sample does not match",
        "{at}: the sample gives {got}, expect.json says {wanted}";
    CODE: "Program code",
        "{folder}: \"code/\" is only for folders that come with Daedalus";
    GONE: "The folder is gone",
        "The folder of {name} is gone, so it was stopped. Its data is still here. Put the folder back, or delete the data";

    // The folder.
    NO_APP: "Nothing says what it is",
        "{folder}: add app.json, which says what this app is";
    LINK: "A link",
        "{folder}: \"{file}\" is a link to somewhere else. Put the file itself in the folder";
    TOO_BIG: "Too big",
        "{folder}: the folder is larger than 2 MB. Large files belong in the container";
    TOO_MANY: "Too many files",
        "{folder}: the folder has more than 500 files, or folders more than 8 deep. They belong in the container";
    FILE_NAME: "Not a name for a file",
        "{folder}: \"{file}\" cannot be the name of a file. Use letters, digits, \".\", \"_\" and \"-\"";
    UNREADABLE: "Not readable",
        "{folder}: \"{file}\" cannot be read ({why})";
    NOT_TEXT: "Not text",
        "{at}: this file is not UTF-8 text";
    UNSEEN: "A character nobody sees",
        "{at}: there is a line break in it, or a character nobody can see. Take it out";
    NOT_JSON: "Not JSON",
        "{at}: this is not JSON ({why})";
    NOT_A_PICTURE: "Not a picture",
        "{at}: this is not the picture its name says";
    GROUP_IN_GROUP: "A group in a group",
        "{folder}: a group cannot hold another group. Put this folder beside it";

    // Any word.
    TWICE: "Said twice",
        "{at}: \"{word}\" is said twice";
    MISSING: "Missing",
        "{at}: \"{word}\" is missing";
    NOT_A: "Not that kind of value",
        "{at}: this must be {kind}";
    NOT_ONE_OF: "Not one of the choices",
        "{at}: \"{word}\" is not one of {choices}.{hint}";
    BAD_ID: "Not a name for an id",
        "{at}: \"{id}\" cannot be an id. Use small letters, digits and \"-\", a letter first, no \"-\" last, 40 at most";
    TWO_OF_ONE_ID: "A need and a setting with one id",
        "{at}: \"{id}\" is both a need and a setting. Give one of the two another id";
    NO_SUCH: "Points at nothing",
        "{at}: {place} has no \"{id}\"";
    UNUSED: "Used by nothing",
        "{at}: nothing uses it. Take it away, or say which run does";
    TOGETHER: "Words that do not go together",
        "{at}: \"{one}\" and \"{other}\" do not go together";
    BEFORE_ITSELF: "Waits for itself",
        "{at}: it waits for itself";

    MORE: "Many mistakes",
        "{folder}: and more. Put these right first";

    // Names in a value.
    NO_SUCH_NAME: "Not a name",
        "{at}: @{name}@ is not a name here.{hint}";
    CAN_BE_OFF: "A file with a value that can be missing",
        "{at}: @{name}@ can be missing, and a file is whole or it is wrong. Use it in a variable";
    NO_NAMES: "A name where none can be",
        "{at}: @{name}@ is a name, and only a variable or a file can hold one";
}

impl Sentence {
    /// With its gaps filled. One nobody fills is a mistake of ours, and stays
    /// to be seen.
    pub fn with(&self, gaps: &[(&str, &dyn std::fmt::Display)]) -> String {
        // From left to right, so that a value with a brace in it stays as it is.
        let (mut said, mut rest) = (String::new(), self.text);
        while let Some((before, after)) = rest.split_once('{') {
            said.push_str(before);
            let Some((gap, after)) = after.split_once('}') else {
                break;
            };
            match gaps.iter().find(|(name, _)| *name == gap) {
                Some((_, value)) => said.push_str(&plain(&value.to_string())),
                None => said.push_str(&format!("{{{gap}}}")),
            }
            rest = after;
        }
        said + rest
    }
}

const LONGEST: usize = 200;

/// What a folder says, as a page and a terminal may show it.
fn plain(value: &str) -> String {
    let shown = |c: char| if c.is_control() { ' ' } else { c };
    match value.char_indices().nth(LONGEST) {
        None => value.chars().map(shown).collect(),
        Some((end, _)) => value[..end].chars().map(shown).chain(['…']).collect(),
    }
}

/// The word somebody meant, if one is close enough.
pub fn closest<'a>(word: &str, words: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    if word.len() > LONGEST {
        return None;
    }
    let near = |w: &str| distance(&word.to_lowercase(), &w.to_lowercase());
    let allowed = (word.len() / 3).max(1);
    let all = words.into_iter().map(|w| (near(w), w));
    all.filter(|(d, _)| *d <= allowed).min().map(|(_, w)| w)
}

/// ` Did you mean "…"?`, or nothing.
pub fn hint<'a>(word: &str, words: impl IntoIterator<Item = &'a str>) -> String {
    closest(word, words).map_or(String::new(), |w| format!(" Did you mean \"{w}\"?"))
}

/// Letters to add, drop, change or swap with the next.
fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<_>, Vec<_>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0; b.len() + 1]; a.len() + 1];
    for (i, row) in d.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in d[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let other = usize::from(a[i - 1] != b[j - 1]);
            let mut least = (d[i - 1][j] + 1)
                .min(d[i][j - 1] + 1)
                .min(d[i - 1][j - 1] + other);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                least = least.min(d[i - 2][j - 2] + 1);
            }
            d[i][j] = least;
        }
    }
    d[a.len()][b.len()]
}
