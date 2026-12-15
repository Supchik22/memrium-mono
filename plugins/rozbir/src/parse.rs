//! The block in the note, and nothing else: the sentence and what each word was marked as.
//!
//! ```text
//! v: 1
//! tool: members
//! text: Маленький хлопчик читав.
//! 1 Маленький: означення
//! 2 хлопчик: підмет
//! ```

use std::collections::BTreeMap;

pub const VERSION: u32 = 1;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Tool {
    #[default]
    Members,
    Parts,
}

/// The marks of a tool: the name kept in the note, and the short one shown.
pub fn marks(tool: Tool) -> &'static [(&'static str, &'static str)] {
    match tool {
        Tool::Members => &[("підмет", "підмет"), ("присудок", "присудок"), ("додаток", "додаток"), ("означення", "означення"), ("обставина", "обставина")],
        Tool::Parts => &[("іменник", "ім."), ("прикметник", "прикм."), ("числівник", "числ."), ("займенник", "займ."), ("дієслово", "дієсл."), ("прислівник", "присл."), ("прийменник", "прийм."), ("сполучник", "спол."), ("частка", "частка"), ("вигук", "вигук")],
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    pub version: u32,
    pub tool: Tool,
    pub text: String,
    /// by the word's number, from 1: the same word twice is two words
    pub marked: BTreeMap<u32, String>,
}

/// The sentence in pieces: words, and the punctuation between them.
pub fn pieces(text: &str) -> Vec<(bool, String)> {
    let mut out: Vec<(bool, String)> = Vec::new();
    let chars: Vec<char> = text.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        // (an apostrophe and a hyphen inside a word are its own)
        let inside = matches!(c, '\'' | '’' | 'ʼ' | '-') && i > 0 && chars[i - 1].is_alphanumeric() && chars.get(i + 1).is_some_and(|n| n.is_alphanumeric());
        let word = c.is_alphanumeric() || inside;
        if c.is_whitespace() {
            out.push((false, String::new()));
        } else if let Some(last) = out.last_mut().filter(|l| l.0 == word && !l.1.is_empty()) {
            last.1.push(c);
        } else {
            out.push((word, c.to_string()));
        }
    }
    out.retain(|p| !p.1.is_empty());
    out
}

pub fn words(text: &str) -> Vec<String> {
    pieces(text).into_iter().filter(|p| p.0).map(|p| p.1).collect()
}

pub fn read(block: &str) -> Result<Block, String> {
    let mut out = Block { version: VERSION, ..Default::default() };
    let mut marks = Vec::new();
    for line in block.lines().filter(|l| !l.trim().is_empty()) {
        let (key, value) = line.split_once(':').ok_or_else(|| format!("незрозумілий рядок: {line}"))?;
        let value = value.trim();
        match key.trim() {
            "v" => out.version = value.parse().map_err(|_| "незрозуміла версія".to_string())?,
            "tool" => out.tool = if value == "parts" { Tool::Parts } else { Tool::Members },
            "text" => out.text = value.to_string(),
            key => {
                if let Some((number, word)) = key.split_once(' ') {
                    if let Ok(n) = number.parse::<u32>() {
                        marks.push((n, word.to_string(), value.to_string()));
                    }
                }
            }
        }
    }
    if out.text.is_empty() {
        return Err("у блоці немає речення".into());
    }
    let words = words(&out.text);
    for (n, word, mark) in marks {
        // a mark stays with its word: by its number, or, the sentence having changed, with the same word elsewhere
        let at = if words.get(n.wrapping_sub(1) as usize) == Some(&word) { Some(n) } else { words.iter().position(|w| *w == word).map(|i| i as u32 + 1) };
        if let Some(at) = at {
            out.marked.entry(at).or_insert(mark);
        }
    }
    Ok(out)
}

pub fn write(b: &Block) -> String {
    let words = words(&b.text);
    let tool = if b.tool == Tool::Parts { "parts" } else { "members" };
    let mut out = format!("v: {}\ntool: {tool}\ntext: {}\n", b.version, b.text);
    for (n, mark) in &b.marked {
        if let Some(word) = words.get(n.wrapping_sub(1) as usize) {
            out.push_str(&format!("{n} {word}: {mark}\n"));
        }
    }
    out
}

/// A new block for what was selected: one line, of a sentence's length.
pub fn start(tool: Tool, selection: &str) -> Result<String, String> {
    let text = selection.split_whitespace().collect::<Vec<_>>().join(" ");
    match words(&text).len() {
        0 => Err("виділи речення".into()),
        n if n > 80 => Err("виділи одне речення, а не весь текст".into()),
        _ => Ok(write(&Block { version: VERSION, tool, text, marked: BTreeMap::new() })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_keep_apostrophes_and_hyphens() {
        assert_eq!(words("М'яч будь-що — летів, летів."), ["М'яч", "будь-що", "летів", "летів"]);
    }

    #[test]
    fn a_block_goes_there_and_back() {
        let mut b = read(&start(Tool::Members, "  Дощ  іде, іде. ").unwrap()).unwrap();
        assert_eq!(b.text, "Дощ іде, іде.");
        b.marked.insert(3, "присудок".into());
        let again = read(&write(&b)).unwrap();
        assert_eq!(again, b);
    }

    #[test]
    fn marks_follow_their_words_when_the_sentence_changes() {
        let b = read("v: 1\ntool: members\ntext: Вчора хлопчик читав.\n1 хлопчик: підмет\n2 читав: присудок\n3 кіт: підмет\n").unwrap();
        assert_eq!(b.marked, [(2, "підмет".to_string()), (3, "присудок".to_string())].into());
    }
}
