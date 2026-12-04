//! Generic code-pane text tokenization. Token contents are untrusted source
//! text, not HTML. A UI should render them using a plain text API.

use regex::{Captures, Regex};
use std::collections::HashSet;
use std::sync::LazyLock;

const MAX_HIGHLIGHT: usize = 200_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Plain,
    Comment,
    String,
    Number,
    Keyword,
    Tag,
    Attr,
}

impl TokenKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Comment => "comment",
            Self::String => "string",
            Self::Number => "number",
            Self::Keyword => "keyword",
            Self::Tag => "tag",
            Self::Attr => "attr",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token<'a> {
    pub kind: TokenKind,
    pub text: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    C,
    Python,
    Shell,
    Sql,
    Markup,
    Css,
    Data,
    Text,
}

impl Family {
    fn of(language: &str) -> Self {
        match language {
            "javascript" | "typescript" | "java" | "kotlin" | "swift" | "c" | "cpp" | "csharp"
            | "go" | "rust" | "php" => Self::C,
            "python" | "ruby" => Self::Python,
            "shell" | "yaml" | "toml" => Self::Shell,
            "sql" => Self::Sql,
            "html" | "svg" | "xml" => Self::Markup,
            "css" => Self::Css,
            "json" => Self::Data,
            _ => Self::Text,
        }
    }

    fn regex(self) -> Option<&'static Regex> {
        Some(match self {
            Self::C => &C_PATTERN,
            Self::Python => &PYTHON_PATTERN,
            Self::Shell => &SHELL_PATTERN,
            Self::Sql => &SQL_PATTERN,
            Self::Markup => &MARKUP_PATTERN,
            Self::Css => &CSS_PATTERN,
            Self::Data => &DATA_PATTERN,
            Self::Text => return None,
        })
    }

    fn token_kind(self, captures: &Captures<'_>) -> (TokenKind, usize) {
        use TokenKind::{Attr, Comment, Keyword, Number, Plain, String, Tag};
        let (group, kind) = match self {
            Self::Markup => first_kind(captures, [Comment, Tag, String, Attr]),
            Self::Css => first_kind(captures, [Comment, String, Number, Attr]),
            Self::Data => first_kind(captures, [Attr, String, Number, Keyword]),
            _ => {
                if let Some(word) = captures.get(4) {
                    let word = word.as_str();
                    let keyword = match self {
                        Self::C => C_WORDS.contains(word),
                        Self::Python => PYTHON_WORDS.contains(word),
                        Self::Shell => SHELL_WORDS.contains(word),
                        Self::Sql => SQL_WORDS.contains(word.to_ascii_lowercase().as_str()),
                        _ => false,
                    };
                    (4, if keyword { Keyword } else { Plain })
                } else {
                    first_kind(captures, [Comment, String, Number, Plain])
                }
            }
        };
        // For original lookaheads the regex also consumes the delimiter.
        // End the token at its capture, leaving the delimiter to the next
        // search (notably the colon after a JSON key).
        let end = captures.get(group).expect("selected capture").end();
        (kind, end)
    }
}

fn first_kind(captures: &Captures<'_>, kinds: [TokenKind; 4]) -> (usize, TokenKind) {
    kinds
        .into_iter()
        .enumerate()
        .find_map(|(index, kind)| captures.get(index + 1).map(|_| (index + 1, kind)))
        .expect("each match belongs to one token kind")
}

static C_WORDS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    "break case catch class const continue default delete do else enum export extends false finally for function if import in instanceof interface let new null return static super switch this throw true try type typeof undefined var void while yield async await of from as public private protected readonly implements package struct fn impl mut pub use mod match loop where self Self trait func go defer chan select map range nil int float string bool char long double short byte unsigned signed sizeof template typename namespace using include define"
        .split_ascii_whitespace().collect()
});
static PYTHON_WORDS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    "and as assert async await break class continue def del elif else except False finally for from global if import in is lambda None nonlocal not or pass raise return True try while with yield print self"
        .split_ascii_whitespace().collect()
});
static SHELL_WORDS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    "if then else elif fi for while do done case esac in function return export local echo exit set unset source sudo cd"
        .split_ascii_whitespace().collect()
});
static SQL_WORDS: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    "select from where insert into values update set delete create table drop alter join left right inner outer on group by order having limit as and or not null primary key foreign references index distinct union all"
        .split_ascii_whitespace().collect()
});

// ECMAScript's non-Unicode regexes use ASCII word boundaries (the explicit
// (?-u:\b) below), and JS \s also includes the BOM but not U+0085.
const JS_SPACE: &str =
    r"[\x09-\x0d \x{a0}\x{1680}\x{2000}-\x{200a}\x{2028}\x{2029}\x{202f}\x{205f}\x{3000}\x{feff}]";
// JS . does not match LF, CR, or either Unicode line separator.
const JS_DOT: &str = r"[^\n\r\x{2028}\x{2029}]";

fn pattern(raw: &str) -> Regex {
    Regex::new(&raw.replace("{space}", JS_SPACE).replace("{dot}", JS_DOT))
        .expect("static code highlighting pattern")
}

static C_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"((?://[^\n]*|/\*(?s:.*?)(?:\*/|\z)))|("(?:\\{dot}|[^"\\\n])*"?|'(?:\\{dot}|[^'\\\n])*'?|`(?:\\{dot}|[^`\\])*`?)|((?-u:\b)[0-9][0-9_]*(?:\.[0-9]+)?(?:[eE][+-]?[0-9]+)?(?-u:\b)|(?-u:\b)0[xX][0-9a-fA-F]+(?-u:\b))|([A-Za-z_$][A-Za-z0-9_$]*)"#,
    )
});

static PYTHON_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(#[^\n]*)|("""(?s:.*?)(?:"""|\z)|'''(?s:.*?)(?:'''|\z)|"(?:\\{dot}|[^"\\\n])*"?|'(?:\\{dot}|[^'\\\n])*'?)|((?-u:\b)[0-9][0-9_]*(?:\.[0-9]+)?(?-u:\b))|([A-Za-z_][A-Za-z0-9_]*)"#,
    )
});

static SHELL_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(#[^\n]*)|("(?:\\{dot}|[^"\\])*"?|'[^']*'?)|((?-u:\b)[0-9]+(?:\.[0-9]+)?(?-u:\b))|([A-Za-z_][A-Za-z0-9_-]*)"#,
    )
});

static SQL_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(--[^\n]*|/\*(?s:.*?)(?:\*/|\z))|('(?:''|[^'])*'?|"[^"]*"?)|((?-u:\b)[0-9]+(?:\.[0-9]+)?(?-u:\b))|([A-Za-z_][A-Za-z0-9_]*)"#,
    )
});

static MARKUP_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(<!--(?s:.*?)(?:-->|\z))|(<[/]?[A-Za-z][A-Za-z0-9_:-]*|[/]?>)|("[^"]*"?|'[^']*'?)|({space}[A-Za-z_:][A-Za-z0-9_:.-]*)="#,
    )
});

static CSS_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"(/\*(?s:.*?)(?:\*/|\z))|("[^"]*"?|'[^']*'?)|(#[0-9a-fA-F]{3,8}(?-u:\b)|-?(?-u:\b)[0-9]+(?:\.[0-9]+)?(?i-u:px|em|rem|%|vh|vw|s|ms|deg|fr)?(?-u:\b))|([A-Za-z-]+){space}*:"#,
    )
});

static DATA_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    pattern(
        r#"("(?:\\{dot}|[^"\\])*"){space}*:|("(?:\\{dot}|[^"\\])*"?)|(-?(?-u:\b)[0-9]+(?:\.[0-9]+)?(?:e[+-]?[0-9]+)?(?-u:\b))|((?-u:\b)(?:true|false|null)(?-u:\b))"#,
    )
});

fn push<'a>(code: &'a str, tokens: &mut Vec<Token<'a>>, kind: TokenKind, start: usize, end: usize) {
    if end == start {
        return;
    }
    if let Some(previous) = tokens.last_mut().filter(|previous| previous.kind == kind) {
        previous.text = &code[start - previous.text.len()..end];
    } else {
        tokens.push(Token {
            kind,
            text: &code[start..end],
        });
    }
}

/// Splits input into tokens without dropping text or interpreting it as markup.
pub fn highlight<'a>(code: &'a str, language: &str) -> Vec<Token<'a>> {
    let family = Family::of(language);
    if family == Family::Text || code.encode_utf16().take(MAX_HIGHLIGHT + 1).count() > MAX_HIGHLIGHT
    {
        return vec![Token {
            kind: TokenKind::Plain,
            text: code,
        }];
    }
    let regex = family.regex().expect("non-plain-text family");
    let mut tokens = Vec::new();
    let mut end = 0;
    while let Some(captures) = regex.captures_at(code, end) {
        let whole = captures.get(0).expect("complete match");
        let (kind, next) = family.token_kind(&captures);
        push(code, &mut tokens, TokenKind::Plain, end, whole.start());
        push(code, &mut tokens, kind, whole.start(), next);
        end = next;
    }
    push(code, &mut tokens, TokenKind::Plain, end, code.len());
    tokens
}
