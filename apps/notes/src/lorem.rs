//! Placeholder text. In a note, `lorem` and Tab writes a paragraph of it; `lorem 3` writes three, `lorem 10w` ten words.

const WORDS: &str = "lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor incididunt ut labore et dolore magna aliqua enim ad minim veniam quis nostrud exercitation ullamco laboris nisi aliquip ex ea commodo consequat duis aute irure in reprehenderit voluptate velit esse cillum eu fugiat nulla pariatur excepteur sint occaecat cupidatat non proident sunt culpa qui officia deserunt mollit anim id est laborum";

const OPENING: [&str; 8] = ["lorem", "ipsum", "dolor", "sit", "amet", "consectetur", "adipiscing", "elit"];

struct Dice(u64);

impl Dice {
    /// A number below `n`.
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// `count` words as sentences; `opening` starts them with the words everyone knows.
fn sentences(count: usize, opening: bool, dice: &mut Dice) -> String {
    let all: Vec<&str> = WORDS.split(' ').collect();
    let mut out = String::new();
    let (mut left, mut in_sentence, mut last) = (0, 0, "");
    for i in 0..count {
        let word = match OPENING.get(i).filter(|_| opening) {
            Some(w) => *w,
            None => loop {
                let w = all[dice.roll(all.len())];
                if w != last {
                    break w;
                }
            },
        };
        last = word;
        if left == 0 {
            left = if i == 0 && opening { OPENING.len() } else { 6 + dice.roll(9) };
            in_sentence = 0;
        }
        if i > 0 {
            out.push(' ');
        }
        out.push_str(&if in_sentence == 0 { capital(word) } else { word.to_string() });
        left -= 1;
        in_sentence += 1;
        if i + 1 == count || left == 0 {
            out.push('.');
        } else if opening && i < OPENING.len() {
            // the known opening has its one comma
            if in_sentence == 5 {
                out.push(',');
            }
        } else if left > 2 && in_sentence > 3 && dice.roll(8) == 0 {
            out.push(',');
        }
    }
    out
}

pub fn paragraphs(n: usize) -> String {
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    let mut dice = Dice(seed | 1);
    (0..n.clamp(1, 20)).map(|i| sentences(40 + dice.roll(30), i == 0, &mut dice)).collect::<Vec<_>>().join("\n\n")
}

/// What was asked for at the end of `before` (the line up to the caret): how many characters of it the request takes,
/// and the text to put in their place.
pub fn asked(before: &str) -> Option<(usize, String)> {
    let at = before.to_ascii_lowercase().rfind("lorem")?;
    if before[..at].chars().next_back().is_some_and(char::is_alphanumeric) {
        return None;
    }
    let rest = before[at + 5..].trim();
    let text = if rest.is_empty() {
        paragraphs(1)
    } else if let Some(words) = rest.strip_suffix('w') {
        sentences(words.parse::<usize>().ok()?.clamp(1, 1000), true, &mut Dice(7))
    } else {
        paragraphs(rest.parse().ok()?)
    };
    Some((before[at..].chars().count(), text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked_for_is_written() {
        assert_eq!(asked("lorem 8w").unwrap(), (8, "Lorem ipsum dolor sit amet, consectetur adipiscing elit.".into()));
        assert_eq!(asked("see lorem 3w").unwrap(), (8, "Lorem ipsum dolor.".into()));
        assert_eq!(asked("Lorem").unwrap().0, 5);
        assert_eq!(asked("lorem 3").unwrap().1.split("\n\n").count(), 3);
        assert_eq!(paragraphs(1).split_whitespace().take(3).collect::<Vec<_>>(), ["Lorem", "ipsum", "dolor"]);
        assert!(asked("dolorem").is_none() && asked("lorem ipsum").is_none() && asked("text").is_none());
    }
}
