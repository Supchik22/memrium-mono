//! Emoji: type `emoji` and a word in the launcher; picking a result copies the picture.

/// (picture, names in English and Ukrainian)
pub const ALL: &[(&str, &str)] = &[
    ("😀", "grin smile усмішка"), ("😂", "joy laugh сміх"), ("😍", "love heart eyes закоханий"), ("😎", "cool sunglasses окуляри"),
    ("😢", "cry sad плач сум"), ("😡", "angry злий"), ("😴", "sleep сон"), ("🤔", "think thinking думати"),
    ("👍", "thumbs up like добре"), ("👎", "thumbs down dislike погано"), ("👏", "clap оплески"), ("🙏", "pray please молитва"),
    ("❤️", "heart love серце"), ("🔥", "fire вогонь"), ("⭐", "star зірка"), ("✨", "sparkles іскри"),
    ("🎉", "party tada свято"), ("🎂", "cake birthday торт"), ("🍕", "pizza піца"), ("☕", "coffee кава"),
    ("🍎", "apple яблуко"), ("🍌", "banana банан"), ("🐱", "cat кіт кішка"), ("🐶", "dog собака пес"),
    ("🐻", "bear ведмідь"), ("🦊", "fox лисиця"), ("🌳", "tree дерево"), ("🌻", "sunflower соняшник"),
    ("☀️", "sun сонце"), ("🌧️", "rain дощ"), ("❄️", "snow сніг"), ("🌈", "rainbow веселка"),
    ("🚗", "car авто машина"), ("✈️", "plane літак"), ("🏠", "house home дім"), ("💻", "laptop computer ноутбук комп'ютер"),
    ("📱", "phone телефон"), ("📷", "camera камера фото"), ("🎵", "music note музика"), ("📚", "books книги"),
    ("✅", "check done готово"), ("❌", "cross no ні"), ("⚠️", "warning увага"), ("💡", "idea bulb ідея"),
    ("🇺🇦", "ukraine flag україна прапор"), ("🌍", "earth world земля світ"), ("⏰", "alarm clock годинник"), ("🔒", "lock замок"),
];

/// The pictures whose names hold every word of `query`, best first (names that start with the word).
pub fn find(query: &str) -> Vec<(&'static str, &'static str)> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    let mut hits: Vec<(usize, (&str, &str))> = ALL
        .iter()
        .filter_map(|&(e, names)| {
            let lower = names.to_lowercase();
            let parts: Vec<&str> = lower.split_whitespace().collect();
            if !words.iter().all(|w| parts.iter().any(|p| p.contains(w.as_str()))) {
                return None;
            }
            let starts = words.iter().filter(|w| parts.iter().any(|p| p.starts_with(w.as_str()))).count();
            Some((words.len() - starts, (e, names)))
        })
        .collect();
    hits.sort_by_key(|h| h.0);
    hits.into_iter().map(|h| h.1).collect()
}

#[cfg(target_arch = "wasm32")]
mod guest {
    wit_bindgen::generate!({ path: "../wit", world: "launcher-extension" });

    use exports::memrium::plugin::launcher::{Guest, Hit, Outcome};

    struct Emoji;

    impl Guest for Emoji {
        fn search(query: String) -> Vec<Hit> {
            crate::find(&query)
                .into_iter()
                .take(8)
                .map(|(e, names)| Hit { id: e.to_string(), title: e.to_string(), subtitle: names.split_whitespace().next().map(str::to_string), icon: None })
                .collect()
        }

        fn activate(id: String) -> Outcome {
            if crate::ALL.iter().any(|a| a.0 == id) { Outcome::Copy(id) } else { Outcome::Nothing }
        }
    }

    export!(Emoji);
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_in_both_languages_find_the_picture() {
        assert_eq!(super::find("cat")[0].0, "🐱");
        assert_eq!(super::find("кіт")[0].0, "🐱");
        assert!(super::find("zzz").is_empty());
    }
}
