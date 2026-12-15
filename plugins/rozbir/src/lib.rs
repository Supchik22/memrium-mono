//! Rozbir: sentence members and parts of speech, marked by hand. Pick a mark, then press the words.

pub mod parse;

#[cfg(target_arch = "wasm32")]
mod guest {
    use crate::parse::{self, marks, Block, Tool, VERSION};

    wit_bindgen::generate!({ path: "../wit", world: "notes-extension" });

    use exports::memrium::plugin::notes::{Action, Guest, Handled, Shown};
    use memrium::plugin::host;
    use memrium::plugin::types::{Button, Content, Event, LineStyle, Node, Piece, Tint, View};

    const ROOT: u32 = 0;
    const SENTENCE: u32 = 1;
    const BRUSHES: u32 = 2;
    /// the buttons of the marks: this and the mark's place; the one past the last erases
    const BRUSH: u32 = 100;

    struct Rozbir;

    fn brush(tool: Tool) -> u32 {
        let key = format!("brush.{}", tool == Tool::Parts);
        host::storage_get(&key).and_then(|v| v.first().copied()).map_or(0, u32::from).min(marks(tool).len() as u32)
    }

    fn style(mark: &str) -> LineStyle {
        match mark {
            "підмет" => LineStyle::Single,
            "присудок" => LineStyle::Double,
            "додаток" => LineStyle::Dashed,
            "означення" => LineStyle::Wavy,
            "обставина" => LineStyle::DashDot,
            _ => LineStyle::Plain,
        }
    }

    fn draw(b: &Block) -> View {
        let all = marks(b.tool);
        let mut pieces = Vec::new();
        let mut word = 0;
        let mut spaced = false;
        for (is_word, text) in parse::pieces(&b.text) {
            if is_word {
                word += 1;
            }
            let mark = b.marked.get(&word).filter(|_| is_word).map(String::as_str);
            pieces.push(Piece {
                id: if is_word { word } else { 0 },
                joined: !is_word && spaced,
                text,
                line: mark.filter(|_| b.tool == Tool::Members).map_or(LineStyle::Plain, style),
                above: mark.filter(|_| b.tool == Tool::Parts).map(|m| all.iter().find(|a| a.0 == m).map_or(m, |a| a.1).to_string()),
                tint: Tint::Ink,
                clickable: is_word,
            });
            spaced = true;
        }
        let chosen = brush(b.tool);
        let labels = all.iter().map(|a| a.0).chain(["стерти"]);
        let mut nodes = vec![
            Node { id: ROOT, content: Content::Card, children: vec![1, 2] },
            Node { id: SENTENCE, content: Content::Annotated(pieces), children: Vec::new() },
            Node { id: BRUSHES, content: Content::Row, children: Vec::new() },
        ];
        for (i, label) in labels.enumerate() {
            let i = i as u32;
            let at = nodes.len() as u32;
            nodes[BRUSHES as usize].children.push(at);
            nodes.push(Node { id: BRUSH + i, content: Content::Button(Button { label: label.to_string(), enabled: true, chosen: i == chosen }), children: Vec::new() });
        }
        View { nodes }
    }

    fn shown(b: &Block) -> Shown {
        Shown { view: draw(b), read_only: b.version > VERSION }
    }

    impl Guest for Rozbir {
        fn actions() -> Vec<Action> {
            vec![Action { id: "members".into(), label: "Розібрати: члени речення".into() }, Action { id: "parts".into(), label: "Розібрати: частини мови".into() }]
        }

        fn run(action: String, selection: String) -> Result<String, String> {
            parse::start(if action == "parts" { Tool::Parts } else { Tool::Members }, &selection)
        }

        fn show(block: String) -> Result<Shown, String> {
            Ok(shown(&parse::read(&block)?))
        }

        fn handle(block: String, event: Event) -> Result<Handled, String> {
            let mut b = parse::read(&block)?;
            let mut changed = false;
            match event {
                Event::Pressed(id) if id >= BRUSH => {
                    let key = format!("brush.{}", b.tool == Tool::Parts);
                    let _ = host::storage_set(&key, &[(id - BRUSH) as u8]);
                }
                Event::PiecePressed(p) if p.node == SENTENCE && p.piece > 0 && b.version <= VERSION => {
                    match marks(b.tool).get(brush(b.tool) as usize) {
                        Some(mark) => changed = b.marked.insert(p.piece, mark.0.to_string()).as_deref() != Some(mark.0),
                        None => changed = b.marked.remove(&p.piece).is_some(),
                    }
                }
                _ => {}
            }
            Ok(Handled { block: changed.then(|| parse::write(&b)), shown: shown(&b) })
        }
    }

    export!(Rozbir);
}
