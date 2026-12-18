//! Colour for code: by the file's extension, one line at a time. Prose (`.txt`, `.md`, nothing) gets none and is set
//! in the proportional font. This is a light tokenizer, not a parser: it knows comments, strings, numbers, keywords and
//! type-like names, which is what makes a file readable.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    Plain,
    Markdown,
    Rust,
    Python,
    Script,
    C,
    Go,
    Java,
    Shell,
    Toml,
    Json,
    Css,
    Html,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tok {
    Plain,
    Comment,
    Str,
    Num,
    Keyword,
    Type,
}

impl Lang {
    pub fn of(name: &str) -> Lang {
        let ext = name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
        match ext.as_str() {
            "rs" => Lang::Rust,
            "py" | "pyw" => Lang::Python,
            "js" | "mjs" | "cjs" | "ts" | "jsx" | "tsx" => Lang::Script,
            "c" | "h" | "cc" | "cpp" | "cxx" | "hpp" | "hh" | "cs" => Lang::C,
            "go" => Lang::Go,
            "java" | "kt" | "kts" | "swift" => Lang::Java,
            "sh" | "bash" | "zsh" | "fish" | "nix" => Lang::Shell,
            "toml" | "ini" | "conf" | "cfg" | "desktop" | "yaml" | "yml" => Lang::Toml,
            "json" | "jsonc" => Lang::Json,
            "css" | "scss" => Lang::Css,
            "html" | "htm" | "xml" | "svg" => Lang::Html,
            "md" | "markdown" => Lang::Markdown,
            _ => Lang::Plain,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Lang::Plain => "Plain text",
            Lang::Markdown => "Markdown",
            Lang::Rust => "Rust",
            Lang::Python => "Python",
            Lang::Script => "JavaScript",
            Lang::C => "C / C++",
            Lang::Go => "Go",
            Lang::Java => "Java",
            Lang::Shell => "Shell",
            Lang::Toml => "Config",
            Lang::Json => "JSON",
            Lang::Css => "CSS",
            Lang::Html => "HTML / XML",
        }
    }

    /// Set in the monospace face by default.
    pub fn is_code(self) -> bool {
        !matches!(self, Lang::Plain | Lang::Markdown)
    }

    fn comment(self) -> &'static [&'static str] {
        match self {
            Lang::Rust | Lang::Script | Lang::C | Lang::Go | Lang::Java => &["//"],
            Lang::Python | Lang::Shell | Lang::Toml => &["#"],
            Lang::Css | Lang::Json | Lang::Html | Lang::Plain | Lang::Markdown => &[],
        }
    }

    fn keywords(self) -> &'static [&'static str] {
        match self {
            Lang::Rust => &["as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while"],
            Lang::Python => &["and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except", "False", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "None", "nonlocal", "not", "or", "pass", "raise", "return", "True", "try", "while", "with", "yield"],
            Lang::Script => &["async", "await", "break", "case", "catch", "class", "const", "continue", "default", "delete", "else", "export", "extends", "false", "finally", "for", "from", "function", "if", "import", "in", "instanceof", "interface", "let", "new", "null", "of", "return", "static", "super", "switch", "this", "throw", "true", "try", "type", "typeof", "undefined", "var", "void", "while", "yield"],
            Lang::C => &["auto", "bool", "break", "case", "catch", "char", "class", "const", "continue", "default", "delete", "do", "double", "else", "enum", "extern", "false", "float", "for", "if", "inline", "int", "long", "namespace", "new", "nullptr", "private", "public", "return", "short", "signed", "sizeof", "static", "struct", "switch", "template", "this", "true", "try", "typedef", "union", "unsigned", "using", "virtual", "void", "while"],
            Lang::Go => &["break", "case", "chan", "const", "continue", "default", "defer", "else", "fallthrough", "false", "for", "func", "go", "goto", "if", "import", "interface", "map", "nil", "package", "range", "return", "select", "struct", "switch", "true", "type", "var"],
            Lang::Java => &["abstract", "break", "case", "catch", "class", "const", "continue", "default", "do", "else", "enum", "extends", "false", "final", "finally", "for", "fun", "if", "implements", "import", "interface", "new", "null", "package", "private", "protected", "public", "return", "static", "super", "switch", "this", "throw", "true", "try", "val", "var", "void", "while"],
            Lang::Shell => &["case", "do", "done", "elif", "else", "esac", "export", "fi", "for", "function", "if", "in", "let", "local", "return", "select", "then", "until", "while"],
            Lang::Toml | Lang::Json => &["true", "false", "null"],
            Lang::Css | Lang::Html | Lang::Plain | Lang::Markdown => &[],
        }
    }

    /// `'` opens a string here (elsewhere it may be a lifetime or a character).
    fn single_quotes(self) -> bool {
        matches!(self, Lang::Python | Lang::Script | Lang::Shell | Lang::Toml | Lang::Css | Lang::Html)
    }
}

/// The coloured pieces of a line as character ranges; what is not listed is plain.
pub fn spans(lang: Lang, line: &str) -> Vec<(usize, usize, Tok)> {
    let mut out = Vec::new();
    if !lang.is_code() {
        return out;
    }
    let cs: Vec<char> = line.chars().collect();
    let n = cs.len();
    let starts = |i: usize, p: &str| p.chars().enumerate().all(|(k, c)| cs.get(i + k) == Some(&c));
    let mut i = 0;
    while i < n {
        let c = cs[i];
        if lang.comment().iter().any(|p| starts(i, p)) {
            out.push((i, n, Tok::Comment));
            break;
        }
        if lang == Lang::Html && starts(i, "<!--") {
            out.push((i, n, Tok::Comment));
            break;
        }
        if starts(i, "/*") {
            let mut j = i + 2;
            while j < n && !starts(j, "*/") {
                j += 1;
            }
            let end = (j + 2).min(n);
            out.push((i, end, Tok::Comment));
            i = end;
            continue;
        }
        let quote = c == '"' || c == '`' || (c == '\'' && lang.single_quotes());
        // a character literal in Rust, C and friends: 'a' or '\n'
        let chr = c == '\'' && !lang.single_quotes() && ((cs.get(i + 2) == Some(&'\'')) || (cs.get(i + 1) == Some(&'\\') && cs.get(i + 3) == Some(&'\'')));
        if quote || chr {
            let mut j = i + 1;
            while j < n && cs[j] != c {
                if cs[j] == '\\' {
                    j += 1;
                }
                j += 1;
            }
            let end = (j + 1).min(n);
            out.push((i, end, Tok::Str));
            i = end;
            continue;
        }
        if c.is_ascii_digit() {
            let mut j = i + 1;
            while j < n && (cs[j].is_ascii_alphanumeric() || cs[j] == '.' || cs[j] == '_') {
                j += 1;
            }
            out.push((i, j, Tok::Num));
            i = j;
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let mut j = i + 1;
            while j < n && (cs[j].is_alphanumeric() || cs[j] == '_') {
                j += 1;
            }
            let word: String = cs[i..j].iter().collect();
            if lang.keywords().contains(&word.as_str()) {
                out.push((i, j, Tok::Keyword));
            } else if c.is_uppercase() && word.chars().any(|c| c.is_lowercase()) {
                out.push((i, j, Tok::Type));
            }
            i = j;
            continue;
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_extension_picks_the_language() {
        assert_eq!(Lang::of("main.rs"), Lang::Rust);
        assert_eq!(Lang::of("notes.txt"), Lang::Plain);
        assert_eq!(Lang::of("README.MD"), Lang::Markdown);
        assert_eq!(Lang::of("Makefile"), Lang::Plain);
        assert!(!Lang::Markdown.is_code() && Lang::Rust.is_code());
    }

    #[test]
    fn a_rust_line_is_cut_into_comment_string_number_keyword_and_type() {
        let s = spans(Lang::Rust, "let x: Vec<u8> = \"hi\"; // 5");
        assert!(s.contains(&(0, 3, Tok::Keyword)));
        assert!(s.iter().any(|t| t.2 == Tok::Type));
        assert!(s.iter().any(|t| t.2 == Tok::Str));
        assert!(s.iter().any(|t| t.2 == Tok::Comment));
        // a lifetime is not a string
        assert!(!spans(Lang::Rust, "fn f<'a>(x: &'a str) {}").iter().any(|t| t.2 == Tok::Str));
        assert!(spans(Lang::Rust, "let c = 'x';").iter().any(|t| t.2 == Tok::Str));
    }

    #[test]
    fn prose_has_no_colour() {
        assert!(spans(Lang::Plain, "let x = 5 // hi").is_empty());
    }
}
