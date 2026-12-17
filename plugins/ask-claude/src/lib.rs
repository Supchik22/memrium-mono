// SPDX-License-Identifier: MPL-2.0
//! Ask Claude: Ctrl+Shift+A, drag over an area of the page, type a question, and Claude Code answers it looking at
//! the picture of that area. Ctrl+Shift+Enter asks the same question about the same area again, afresh. Asked to mark
//! things, it paints them on the page.
//!
//! Everything it knows is here: the program only takes the picture, runs the assistant and draws the card.

use serde::{Deserialize, Serialize};

pub const RULE: &str = "You answer a question about an area the user selected on a web page. Answer briefly and plainly, \
in the language of the question, in plain text without Markdown.\n\
You may also be given the text of the whole page in a file. Only when the user asks you to mark, highlight, underline or colour things on the page (\"mark\", \"highlight\", \"виділи\", \"підсвіти\", \"познач\"), \
say briefly what each colour means and end the answer with a block of exactly this shape:\n\
```marks\n[{\"colour\": \"yellow\", \"text\": \"words copied exactly from the page text\"}]\n```\n\
The colours are yellow, green, blue, pink, orange and purple. Each text is short (under 200 characters) and inside one paragraph; the same \
colour means the same kind of thing. Without such a request, write no block.";

const COLOURS: [&str; 6] = ["yellow", "green", "blue", "pink", "orange", "purple"];

/// The ids of the card's nodes that can be used.
pub const QUESTION: u32 = 1;
pub const COPY: u32 = 10;
pub const AGAIN: u32 = 11;
pub const CLEAR: u32 = 12;

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct Mark {
    pub colour: String,
    pub text: String,
}

#[derive(Serialize, Deserialize, Default, Debug, PartialEq, Clone)]
pub enum Said {
    #[default]
    Nothing,
    Thinking,
    Answer(String),
    Failed(String),
}

/// What is kept between calls.
#[derive(Serialize, Deserialize, Default, Debug, Clone)]
pub struct State {
    /// there is a card (an area was taken)
    pub open: bool,
    pub title: String,
    pub url: String,
    pub question: String,
    pub said: Said,
    pub tries: u32,
    pub marked: u32,
    /// the area is being taken again, for the question the card already has
    pub retaking: bool,
}

#[derive(Debug, PartialEq)]
pub enum Input {
    Command(String),
    Area { title: String, url: String },
    AreaFailed(String),
    Answer(Result<String, String>),
    Marked(u32),
    Typed(u32, String),
    Pressed(u32),
    Closed,
}

#[derive(Debug, PartialEq)]
pub enum Effect {
    TakeArea,
    RetakeArea,
    Ask { message: String },
    Mark(Vec<Mark>),
    ClearMarks,
    Copy(String),
    Close,
}

/// The answer without its block of marks, and the marks that are fit to be painted (a known colour, a text, not too many).
pub fn split_marks(answer: &str) -> (String, Vec<Mark>) {
    let Some(start) = answer.find("```marks") else { return (answer.to_string(), Vec::new()) };
    let body = &answer[start + "```marks".len()..];
    let (json, after) = match body.find("```") {
        Some(end) => (&body[..end], &body[end + 3..]),
        None => (body, ""),
    };
    let marks: Vec<Mark> = serde_json::from_str::<Vec<Mark>>(json.trim()).unwrap_or_default().into_iter().filter(|m| COLOURS.contains(&m.colour.as_str()) && !m.text.trim().is_empty() && m.text.chars().count() <= 300).take(60).collect();
    (format!("{}{}", &answer[..start], after).trim().to_string(), marks)
}

fn ask(s: &mut State) -> Vec<Effect> {
    s.tries += 1;
    s.said = Said::Thinking;
    s.marked = 0;
    let mut message = format!("Page: {} ({})\nQuestion: {}\n", s.title, s.url, s.question.trim());
    if s.tries > 1 {
        message.push_str("\nThis is another try at the same question: look at the picture again and answer afresh.\n");
    }
    vec![Effect::ClearMarks, Effect::Ask { message }]
}

pub fn step(s: &mut State, input: Input) -> Vec<Effect> {
    match input {
        Input::Command(c) if c == "ask" => vec![Effect::TakeArea],
        Input::Command(c) if c == "again" && s.open && !s.question.trim().is_empty() => {
            s.said = Said::Thinking;
            s.retaking = true;
            vec![Effect::RetakeArea]
        }
        Input::Area { title, url } => {
            if std::mem::take(&mut s.retaking) {
                return ask(s);
            }
            *s = State { open: true, title, url, ..State::default() };
            Vec::new()
        }
        Input::AreaFailed(why) => {
            if std::mem::take(&mut s.retaking) {
                s.said = Said::Failed(why);
            }
            Vec::new()
        }
        Input::Typed(QUESTION, q) => {
            s.question = q;
            if s.question.trim().is_empty() {
                return Vec::new();
            }
            ask(s)
        }
        Input::Answer(found) if s.said == Said::Thinking => match found {
            Ok(text) => {
                let (shown, marks) = split_marks(&text);
                // (the card draws plain text: a model's stars for bold are taken out)
                s.said = Said::Answer(shown.replace("**", ""));
                if marks.is_empty() { Vec::new() } else { vec![Effect::Mark(marks)] }
            }
            Err(e) => {
                s.said = Said::Failed(e);
                Vec::new()
            }
        },
        Input::Marked(n) => {
            s.marked = n;
            if let (0, Said::Answer(t)) = (n, &mut s.said) {
                t.push_str("\n\n(None of it was found on the page to mark, it may be in a frame of another site)");
            }
            Vec::new()
        }
        Input::Pressed(COPY) => match &s.said {
            Said::Answer(t) => vec![Effect::Copy(t.clone())],
            _ => Vec::new(),
        },
        Input::Pressed(AGAIN) => step(s, Input::Command("again".into())),
        Input::Pressed(CLEAR) => {
            s.marked = 0;
            vec![Effect::ClearMarks]
        }
        Input::Closed => {
            *s = State::default();
            vec![Effect::Close]
        }
        _ => Vec::new(),
    }
}

/// What the card says under the question.
pub fn status(s: &State) -> (String, bool) {
    match &s.said {
        Said::Nothing => ("Ask about the area you chose, then press Enter".into(), true),
        Said::Thinking => ("Claude is looking…".into(), true),
        Said::Answer(t) => (t.clone(), false),
        Said::Failed(t) => (t.clone(), false),
    }
}

#[cfg(target_arch = "wasm32")]
mod guest {
    wit_bindgen::generate!({ path: "../wit", world: "browser-extension" });

    use super::{Effect, Input, Said, State, AGAIN, CLEAR, COPY, QUESTION, RULE};
    use exports::memrium::plugin::browser as b;
    use memrium::plugin::types as w;

    struct AskClaude;

    fn card(s: &State) -> Option<w::View> {
        if !s.open {
            return None;
        }
        let mut nodes = vec![w::Node { id: 0, content: w::Content::Column, children: Vec::new() }];
        let put = |nodes: &mut Vec<w::Node>, parent: usize, id: u32, content: w::Content| {
            let at = nodes.len() as u32;
            nodes.push(w::Node { id, content, children: Vec::new() });
            nodes[parent].children.push(at);
            at as usize
        };
        put(&mut nodes, 0, QUESTION, w::Content::Field(w::Field { label: "Your question about the area".into(), value: s.question.clone() }));
        let (text, muted) = super::status(s);
        let content = if muted {
            w::Content::Annotated(vec![w::Piece { id: 0, text, line: w::LineStyle::Plain, above: None, tint: w::Tint::Muted, joined: false, clickable: false }])
        } else {
            w::Content::Text(text)
        };
        put(&mut nodes, 0, 2, content);
        if matches!(s.said, Said::Answer(_)) {
            let row = put(&mut nodes, 0, 3, w::Content::Row);
            let mut buttons = vec![(COPY, "Copy"), (AGAIN, "Ask again")];
            if s.marked > 0 {
                buttons.push((CLEAR, "Clear marks"));
            }
            for (id, label) in buttons {
                put(&mut nodes, row, id, w::Content::Button(w::Button { label: label.into(), enabled: true, chosen: false }));
            }
        }
        Some(w::View { nodes })
    }

    impl b::Guest for AskClaude {
        fn commands() -> Vec<b::Command> {
            vec![
                b::Command { id: "ask".into(), label: "Ask Claude About an Area…".into(), key: Some("Ctrl+Shift+A".into()), needs_card: false },
                b::Command { id: "again".into(), label: "Ask Claude Again".into(), key: Some("Ctrl+Shift+Enter".into()), needs_card: true },
            ]
        }

        fn handle(state: String, input: b::Input) -> b::Turn {
            let mut s: State = serde_json::from_str(&state).unwrap_or_default();
            let input = match input {
                b::Input::Command(c) => Input::Command(c),
                b::Input::Area(p) => Input::Area { title: p.title, url: p.url },
                b::Input::AreaFailed(e) => Input::AreaFailed(e),
                b::Input::Answer(a) => Input::Answer(a),
                b::Input::Marked(n) => Input::Marked(n),
                b::Input::Event(w::Event::Typed(t)) => Input::Typed(t.node, t.value),
                b::Input::Event(w::Event::Pressed(n)) => Input::Pressed(n),
                b::Input::Event(_) => Input::Marked(s.marked.max(1)),
                b::Input::Closed => Input::Closed,
            };
            let mut effects = Vec::new();
            for e in super::step(&mut s, input) {
                effects.push(match e {
                    Effect::TakeArea => b::Effect::TakeArea,
                    Effect::RetakeArea => b::Effect::RetakeArea,
                    Effect::Ask { message } => b::Effect::Ask(b::Question { instructions: RULE.into(), message, with_page: true }),
                    Effect::Mark(m) => b::Effect::Mark(m.into_iter().map(|m| b::Mark { colour: m.colour, text: m.text }).collect()),
                    Effect::ClearMarks => b::Effect::ClearMarks,
                    Effect::Copy(t) => {
                        let _ = memrium::plugin::host::copy(&t);
                        continue;
                    }
                    Effect::Close => b::Effect::Close,
                });
            }
            b::Turn { state: serde_json::to_string(&s).unwrap_or_default(), view: card(&s), effects }
        }
    }

    export!(AskClaude);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_are_taken_out_of_the_answer_and_only_good_ones_stay() {
        let answer = "Yellow is dates.\n```marks\n[{\"colour\":\"yellow\",\"text\":\"12 May\"},{\"colour\":\"red\",\"text\":\"no\"},{\"colour\":\"pink\",\"text\":\" \"}]\n```\nDone.";
        let (shown, marks) = split_marks(answer);
        assert_eq!(shown, "Yellow is dates.\n\nDone.");
        assert_eq!(marks, vec![Mark { colour: "yellow".into(), text: "12 May".into() }]);
        assert_eq!(split_marks("Words ```marks not json ``` end").1, vec![]);
    }

    #[test]
    fn an_area_a_question_an_answer_and_again() {
        let mut s = State::default();
        assert_eq!(step(&mut s, Input::Command("ask".into())), [Effect::TakeArea]);
        assert!(step(&mut s, Input::Area { title: "A".into(), url: "https://e.org/".into() }).is_empty());
        let asked = step(&mut s, Input::Typed(QUESTION, "Why?".into()));
        assert!(matches!(&asked[1], Effect::Ask { message } if message.contains("Question: Why?") && !message.contains("another try")));
        assert!(step(&mut s, Input::Answer(Ok("**Because.**".into()))).is_empty());
        assert_eq!(s.said, Said::Answer("Because.".into()));
        assert_eq!(step(&mut s, Input::Pressed(COPY)), [Effect::Copy("Because.".into())]);
        assert_eq!(step(&mut s, Input::Pressed(AGAIN)), [Effect::RetakeArea]);
        let again = step(&mut s, Input::Area { title: "A".into(), url: "https://e.org/".into() });
        assert!(matches!(&again[1], Effect::Ask { message } if message.contains("another try")));
        assert_eq!(step(&mut s, Input::Closed), [Effect::Close]);
        // an answer that comes after the card is gone changes nothing
        assert!(step(&mut s, Input::Answer(Ok("late".into()))).is_empty() && s.said == Said::Nothing);
    }
}
