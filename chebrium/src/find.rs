//! Searching that understands more than the letters typed: `kadanov` finds "Каданов", `zhadan sobaky` finds
//! "Жадан і Собаки", `rflfyjd` (typed with the wrong keyboard layout) finds "каданов" too.
//!
//! Every program that filters a list by what is typed should do it through [`Finder`], so they all agree. It is plain
//! Rust with no dependencies, so it also runs inside the phone app (over JNI).
//!
//! How a word is compared: first as written (lower case, so `Ж` and `ж` are the same), and failing that by sound. The
//! *sound* ([`skeleton`]) writes Cyrillic and Latin the same way: `х`, `kh`, `h` and `g` become one letter, `ш`, `sh`
//! and `щ` another, the glides `й и і ї y j` are left out (so `Марія`, `Maria` and `Mariia` agree), and soft signs and
//! apostrophes vanish. It loses detail on purpose: a search should find too much rather than too little, and a match
//! as written is ranked above a match by sound.

/// How well a text answers a search: 0 is no match, higher is better.
pub type Score = u32;

const AS_WRITTEN_START: Score = 4;
const AS_WRITTEN: Score = 3;
const BY_SOUND_START: Score = 2;
const BY_SOUND: Score = 1;

/// A search, prepared once and then asked of many texts.
#[derive(Clone, Debug, Default)]
pub struct Finder {
    /// A word shorter than this is matched as written only (0: always by sound too): short words sound like too much.
    sound_from: usize,
    /// What was typed read as it is, and read as if the other keyboard layout had been on: each is a list of words.
    variants: Vec<Vec<Word>>,
}

#[derive(Clone, Debug)]
struct Word {
    lower: String,
    sound: String,
}

impl Finder {
    pub fn new(typed: &str) -> Finder {
        let mut variants = vec![words(typed)];
        for other in [swap_layout(typed, Layout::Ukrainian), swap_layout(typed, Layout::Russian), unswap_layout(typed, Layout::Ukrainian), unswap_layout(typed, Layout::Russian)] {
            if other != typed {
                variants.push(words(&other));
            }
        }
        variants.retain(|v| !v.is_empty());
        variants.dedup_by(|a, b| a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| x.lower == y.lower));
        Finder { sound_from: 0, variants }
    }

    /// Match by sound only the words typed with at least `letters` letters; shorter ones must be there as written.
    pub fn sound_from(mut self, letters: usize) -> Finder {
        self.sound_from = letters;
        self
    }

    /// Nothing was typed: everything matches.
    pub fn is_empty(&self) -> bool {
        self.variants.is_empty()
    }

    /// How well `text` answers: every word typed has to be in it. 0 for no.
    pub fn score(&self, text: &str) -> Score {
        if self.is_empty() {
            return 1;
        }
        let lower = text.to_lowercase();
        let sound = skeleton(&lower);
        let mut best = 0;
        for variant in &self.variants {
            let mut worst = Score::MAX;
            for w in variant {
                let s = word_score(w, &lower, &sound, w.lower.chars().count() >= self.sound_from);
                if s == 0 {
                    worst = 0;
                    break;
                }
                worst = worst.min(s);
            }
            best = best.max(if worst == Score::MAX { 0 } else { worst });
        }
        best
    }

    pub fn matches(&self, text: &str) -> bool {
        self.score(text) > 0
    }

    /// The indices of `texts` that match, best first (equal scores keep their order).
    pub fn rank<S: AsRef<str>>(&self, texts: &[S]) -> Vec<usize> {
        let mut hits: Vec<(Score, usize)> = texts.iter().enumerate().map(|(i, t)| (self.score(t.as_ref()), i)).filter(|h| h.0 > 0).collect();
        hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        hits.into_iter().map(|h| h.1).collect()
    }
}

fn word_score(w: &Word, lower: &str, sound: &str, by_sound: bool) -> Score {
    if let Some(at) = lower.find(&w.lower) {
        return if at == 0 || !lower[..at].chars().next_back().is_some_and(char::is_alphanumeric) { AS_WRITTEN_START } else { AS_WRITTEN };
    }
    if !by_sound {
        return 0;
    }
    if w.sound.is_empty() {
        // a word of nothing but glides ("і", "y"): it can only be matched as written, and never rules a text out
        return if w.lower.chars().all(|c| "йиіїыyji'’ьъ".contains(c)) { BY_SOUND } else { 0 };
    }
    if let Some(at) = sound.find(&w.sound) {
        return if at == 0 || sound[..at].ends_with(' ') { BY_SOUND_START } else { BY_SOUND };
    }
    0
}

fn words(typed: &str) -> Vec<Word> {
    typed.to_lowercase().split_whitespace().map(|w| Word { lower: w.to_string(), sound: skeleton(w) }).collect()
}

/// Text as it sounds, the same for Cyrillic and Latin spellings (see the module doc). Words stay apart by a space.
pub fn skeleton(text: &str) -> String {
    let chars: Vec<char> = text.to_lowercase().chars().collect();
    let mut out = String::with_capacity(chars.len());
    let mut i = 0;
    let push = |out: &mut String, c: char| {
        if out.chars().next_back() != Some(c) {
            out.push(c);
        }
    };
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied().unwrap_or(' ');
        let after = chars.get(i + 2).copied().unwrap_or(' ');
        if c == 's' && next == 'h' && after == 'c' && chars.get(i + 3) == Some(&'h') {
            push(&mut out, 'W');
            i += 4;
            continue;
        }
        if c == 's' && next == 'c' && after == 'h' {
            push(&mut out, 'W');
            i += 3;
            continue;
        }
        let pair = match (c, next) {
            ('s', 'h') => Some('W'),
            ('c', 'h') => Some('Q'),
            ('z', 'h') => Some('J'),
            ('t', 's') => Some('C'),
            ('k', 'h') => Some('h'),
            ('p', 'h') => Some('f'),
            ('c', 'k') => Some('k'),
            _ => None,
        };
        if let Some(p) = pair {
            push(&mut out, p);
            i += 2;
            continue;
        }
        match c {
            'а' | 'я' | 'a' => push(&mut out, 'a'),
            'б' | 'b' => push(&mut out, 'b'),
            'в' | 'v' | 'w' => push(&mut out, 'v'),
            'г' | 'ґ' | 'х' | 'h' | 'g' => push(&mut out, 'h'),
            'д' | 'd' => push(&mut out, 'd'),
            'е' | 'є' | 'э' | 'e' => push(&mut out, 'e'),
            'ё' | 'о' | 'o' => push(&mut out, 'o'),
            'ж' => push(&mut out, 'J'),
            'з' | 'z' => push(&mut out, 'z'),
            'к' | 'k' | 'c' | 'q' => push(&mut out, 'k'),
            'л' | 'l' => push(&mut out, 'l'),
            'м' | 'm' => push(&mut out, 'm'),
            'н' | 'n' => push(&mut out, 'n'),
            'п' | 'p' => push(&mut out, 'p'),
            'р' | 'r' => push(&mut out, 'r'),
            'с' | 's' => push(&mut out, 's'),
            'т' | 't' => push(&mut out, 't'),
            'у' | 'ю' | 'u' => push(&mut out, 'u'),
            'ф' | 'f' => push(&mut out, 'f'),
            'ц' => push(&mut out, 'C'),
            'ч' => push(&mut out, 'Q'),
            'ш' | 'щ' => push(&mut out, 'W'),
            'x' => {
                push(&mut out, 'k');
                push(&mut out, 's');
            }
            // the glides, soft and hard signs, apostrophes: left out
            'й' | 'и' | 'і' | 'ї' | 'ы' | 'y' | 'j' | 'i' | 'ь' | 'ъ' | '\'' | '’' | 'ʼ' | '`' => {}
            c if c.is_alphanumeric() => push(&mut out, c),
            _ => {
                if !out.ends_with(' ') && !out.is_empty() {
                    out.push(' ');
                }
            }
        }
        i += 1;
    }
    out.trim_end().to_string()
}

#[derive(Clone, Copy)]
enum Layout {
    Ukrainian,
    Russian,
}

/// The keys of the Latin layout, and what the same keys type on each Cyrillic one.
const KEYS: &str = "qwertyuiop[]asdfghjkl;'zxcvbnm,.`";
const UA: &str = "йцукенгшщзхїфівапролджєячсмитьбю'";
const RU: &str = "йцукенгшщзхъфывапролджэячсмитьбю`ё";

fn table(layout: Layout) -> &'static str {
    match layout {
        Layout::Ukrainian => UA,
        Layout::Russian => RU,
    }
}

/// What was typed on a Latin layout, read as if a Cyrillic one had been on (`rflfyjd` → `каданов`).
fn swap_layout(typed: &str, layout: Layout) -> String {
    let from: Vec<char> = KEYS.chars().collect();
    let to: Vec<char> = table(layout).chars().collect();
    typed.to_lowercase().chars().map(|c| from.iter().position(|&k| k == c).map_or(c, |i| to[i])).collect()
}

/// The other way: Cyrillic letters typed with a Latin layout on (`каданов` → `rflfyjd`).
fn unswap_layout(typed: &str, layout: Layout) -> String {
    let from: Vec<char> = table(layout).chars().collect();
    let to: Vec<char> = KEYS.chars().collect();
    typed.to_lowercase().chars().map(|c| from.iter().position(|&k| k == c).map_or(c, |i| to[i])).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finds(q: &str, text: &str) -> bool {
        Finder::new(q).matches(text)
    }

    #[test]
    fn latin_finds_cyrillic() {
        assert!(finds("kadanov", "Каданов"));
        assert!(finds("zhadan sobaky", "Жадан і Собаки"));
        assert!(finds("Zhadan i sobaky", "Жадан і Собаки"));
        assert!(finds("pyriatyn", "Пирятин"));
        assert!(finds("maria", "Марія"));
        assert!(finds("mariia", "Марія"));
        assert!(finds("khloptsi", "Хлопці"));
        assert!(finds("tnmk", "ТНМК"));
        assert!(finds("shchedryk", "Щедрик"));
        assert!(finds("hamerman", "Хамерман Знищує Віруси"));
    }

    #[test]
    fn cyrillic_finds_latin() {
        assert!(finds("жадан", "Zhadan"));
        assert!(finds("океан", "Okean Elzy"));
    }

    #[test]
    fn the_wrong_layout_is_forgiven() {
        assert!(finds("rflfyjd", "Каданов"));
        assert!(finds("ghbdtn", "привет"));
        assert!(finds("руддщ", "hello"));
    }

    #[test]
    fn all_words_have_to_be_there() {
        assert!(!finds("kadanov sobaky", "Каданов"));
        assert!(finds("sobaky zhadan", "Жадан і Собаки"));
    }

    #[test]
    fn what_is_written_ranks_above_what_sounds_alike() {
        let f = Finder::new("kadanov");
        assert!(f.score("Kadanov live") > f.score("Каданов"));
        let hits = Finder::new("ж").rank(&["Бабка", "Жадан", "Мажор"]);
        assert_eq!(hits, vec![1, 2]);
    }

    #[test]
    fn every_apostrophe_is_the_same() {
        for typed in ["п'ята", "п’ята", "пʼята", "п`ята", "пята", "pyata", "p'yata"] {
            assert!(finds(typed, "П'ята авеню"), "{typed}");
            assert!(finds(typed, "П’ята авеню"), "{typed}");
            assert!(finds(typed, "П`ята авеню"), "{typed}");
        }
        assert!(finds("pyata avenyu", "П’ята авеню"));
    }

    #[test]
    fn short_words_can_be_kept_to_what_is_written() {
        let f = Finder::new("ж").sound_from(3);
        assert!(!f.matches("Zhadan"));
        assert!(f.matches("Жадан"));
        assert!(Finder::new("zha").sound_from(3).matches("Жадан"));
    }

    #[test]
    fn an_empty_search_finds_everything() {
        assert!(finds("", "anything"));
        assert!(finds("   ", "anything"));
    }

    #[test]
    fn nothing_is_found_where_nothing_sounds_alike() {
        assert!(!finds("kadanov", "Океан Ельзи"));
    }
}
