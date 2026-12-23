//! The document at hand: opened, placed, saved, exported, and the theme built of all of them.

use super::*;
use chebrium::widgets::Round;

/// The links of the source theme for the folder the icon `name` is drawn in (programs when it is in none).
pub(super) fn links_of(name: &str) -> (IconContext, Arc<memrium_core::apps::PackLinks>) {
    for &c in IconContext::THEMED.iter() {
        let links = iconrender::pack_links(SOURCE_THEME, c);
        if links.canonical(name) != name || !links.links_to(name).is_empty() {
            return (c, links);
        }
    }
    (IconContext::App, iconrender::pack_links(SOURCE_THEME, IconContext::App))
}

/// What to open when the icon `name` is asked for: its own document if it has one, else the drawing the source theme
/// links it to, so that one icon is made for all those names.
pub(super) fn open_target(name: &str) -> String {
    if icondoc::doc_path(name).exists() {
        return name.to_string();
    }
    links_of(name).1.canonical(name).to_string()
}

impl Composer {
    /// Make a document of an Apple `.icon` folder and open it (what was open stays in Undo).
    pub(super) fn import_apple(&mut self, dir: &std::path::Path) {
        match memrium_core::appleicon::import(dir, &memrium_core::iconrender::palette()) {
            Ok(mut doc) => {
                self.flush();
                doc.name = files::free_name(&doc.name);
                self.homes.insert(doc.name.clone(), Home::Draft);
                if let Some(old) = self.doc.take() {
                    self.undo.push(old);
                    self.redo.clear();
                }
                self.note = format!("Imported {} from Apple's Icon Composer.", doc.name);
                self.doc = Some(doc);
                self.sel = None;
                self.also.clear();
                self.look = Appearance::Default;
                self.touch();
            }
            Err(e) => self.note = format!("Cannot import {}: {e}", dir.display()),
        }
    }

    /// Where the open document is saved.
    pub(super) fn home(&self) -> Home {
        self.doc.as_ref().and_then(|d| self.homes.get(&d.name)).cloned().unwrap_or(Home::Library)
    }

    /// Open a file as a document of its own: one of ours stays that file, a picture is a draft until it is saved somewhere.
    /// A document of the icon library is opened as what it is.
    pub(super) fn open_file(&mut self, path: &std::path::Path) {
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let read = files::read(&path);
        let doc = match read {
            Ok(d) => d,
            Err(e) => {
                self.note = format!("Cannot open {}: {e}", path.display());
                return;
            }
        };
        self.flush();
        let folder = path.parent();
        let (mut doc, home) = (doc, if !files::is_document(&path) || folder == Some(&*files::drafts_dir()) { Home::Draft } else if path == icondoc::doc_path(&files::stem(&path)) { Home::Library } else { Home::File(path.clone()) });
        if home == Home::Draft && folder != Some(&*files::drafts_dir()) {
            doc.name = files::free_name(&doc.name);
        }
        match &home {
            Home::Library => self.homes.remove(&doc.name),
            _ => self.homes.insert(doc.name.clone(), home),
        };
        self.doc = Some(doc);
        self.fresh();
        self.stencil = None;
        self.vec_layer = None;
        self.vec.set_tool(vector::Tool::Layer);
        self.left_tab = 0;
        self.look = Appearance::Default;
        self.note.clear();
    }

    /// Put a picture on top of the document: an SVG as its shapes, any other as one layer.
    pub(super) fn place_file(&mut self, path: &std::path::Path) {
        let Some(mut d) = self.doc.clone() else { return self.open_file(path) };
        match files::picture_nodes(path) {
            Ok(nodes) => {
                let ids = files::place(&mut d, nodes);
                if let Some(before) = self.doc.replace(d) {
                    self.undo.push(before);
                }
                self.redo.clear();
                self.pending = None;
                self.sel = ids.last().map(|id| Sel::Node(*id));
                self.also = ids.iter().rev().skip(1).copied().collect();
                self.vec.set_tool(vector::Tool::Layer);
                self.left_tab = 0;
                self.touch();
                self.note.clear();
            }
            Err(e) => self.note = format!("Cannot place {}: {e}", path.display()),
        }
    }

    /// Give the document a file of its own; from then on it is saved there.
    pub(super) fn save_as(&mut self, path: &std::path::Path) {
        let path = if files::is_document(path) { path.to_path_buf() } else { std::path::PathBuf::from(format!("{}.sommerso", path.display())) };
        self.flush();
        let Some(d) = &self.doc else { return };
        if let Err(e) = icondoc::save(&path, d) {
            self.note = format!("Could not save {}: {e}", path.display());
            return;
        }
        if self.home() == Home::Draft {
            let _ = std::fs::remove_file(files::draft_path(&d.name));
        }
        self.homes.insert(d.name.clone(), Home::File(path));
        self.note.clear();
    }

    pub(super) fn ask(&mut self, what: Ask, dialog: FileDialog) {
        if self.asked.is_some() {
            return;
        }
        let waker = self.waker.clone();
        let open = dialog.ask(move || {
            if let Some(w) = waker {
                w.wake();
            }
        });
        self.asked = Some((open, what));
    }

    pub(super) fn ask_open(&mut self, what: Ask) {
        let all: Vec<&str> = DOCS.iter().chain(files::PICTURES).copied().collect();
        self.ask(what, match what {
            Ask::Open => FileDialog::open("Open").filter("Documents and pictures", &all).filter("Documents", DOCS).filter("Pictures", files::PICTURES),
            _ => FileDialog::open("Place Pictures").multiple().filter("Pictures", files::PICTURES),
        });
    }

    pub(super) fn ask_save(&mut self) {
        let Some(d) = &self.doc else { return };
        let home = self.home();
        let (name, folder) = match &home {
            Home::File(p) => (p.file_name().unwrap_or_default().to_string_lossy().into_owned(), p.parent()),
            _ => (format!("{}.sommerso", d.name), None),
        };
        let dialog = FileDialog::save("Save As", &name).at(folder).filter("Documents", DOCS);
        self.ask(Ask::SaveAs, dialog);
    }

    /// The Export window, with the picture's own size chosen.
    pub(super) fn start_export(&mut self) {
        let Some(d) = &self.doc else { return };
        if d.context == IconContext::Picture {
            self.export.size = files::own_size(d);
        }
        self.exporting = true;
    }

    /// The Export window was answered: ask where to.
    pub(super) fn ask_export(&mut self) {
        let Some(d) = &self.doc else { return };
        let e = self.export;
        let dialog = if e.all_looks { FileDialog::folder("Export Every Look To") } else { FileDialog::save("Export", &format!("{}.{}", d.name, e.format.extension())).filter(e.format.label(), &[&format!("*.{}", e.format.extension())]) };
        self.exporting = false;
        self.ask(Ask::Export, dialog);
    }

    /// Draw and write the picture, or one for each look into the folder `to`, on a thread.
    pub(super) fn export_to(&mut self, to: std::path::PathBuf) {
        let Some(doc) = self.doc.clone() else { return };
        let (tune, flat, e) = (self.tune, self.flat, self.export);
        let looks: Vec<(GridLook, std::path::PathBuf)> = if e.all_looks {
            GRID_ORDER.iter().map(|l| (*l, to.join(format!("{}-{}.{}", icondoc::doc_path(&doc.name).file_stem().unwrap_or_default().to_string_lossy(), grid_label(*l).to_lowercase().replace(' ', "-"), e.format.extension())))).collect()
        } else {
            vec![((self.look, self.by_icon && self.look == Appearance::TintedLight), files::with_extension(&to, e.format))]
        };
        // (a folder is chosen, not the files in it: none that is there is written over)
        if let Some((_, there)) = looks.iter().find(|(_, p)| e.all_looks && p.exists()) {
            self.note = format!("{} is already there: choose another folder.", there.display());
            return;
        }
        let (tx, rx) = channel();
        self.exported = Some(rx);
        self.note = "Exporting…".into();
        let waker = self.waker.clone();
        std::thread::spawn(move || {
            let mut r = Renderer::new();
            r.tune = tune;
            r.flat = flat;
            let done = looks.iter().try_for_each(|(look, path)| {
                r.tint_by_icon = look.1;
                files::write(path, &files::encode(&mut r, &doc, look.0, &e)?)
            });
            let _ = tx.send(match done {
                Ok(()) if e.all_looks => format!("Exported {} pictures to {}", looks.len(), to.display()),
                Ok(()) => format!("Exported {}", looks[0].1.display()),
                Err(e) => e,
            });
            if let Some(w) = waker {
                w.wake();
            }
        });
    }

    /// What dialogs and the export have answered.
    pub(super) fn poll_files(&mut self) {
        if let Some(note) = self.exported.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.exported = None;
            self.note = note;
        }
        let Some(answer) = self.asked.as_ref().and_then(|(a, _)| a.poll()) else { return };
        let Some((_, what)) = self.asked.take() else { return };
        let paths = match answer {
            Ok(p) => p,
            Err(e) => {
                self.note = e;
                return;
            }
        };
        let Some(first) = paths.first() else { return };
        match what {
            Ask::Open => self.open_file(first),
            Ask::Place => paths.iter().for_each(|p| self.place_file(p)),
            Ask::SaveAs => self.save_as(first),
            Ask::Export => self.export_to(first.clone()),
        }
    }

    /// Every icon of the pack (listed once, on first use).
    pub(super) fn ensure_all(&mut self) {
        if self.all.is_none() {
            let index = IconIndex::build_pack_all(SOURCE_THEME);
            let entries = index.names().iter().map(|n| Entry { name: n.clone(), icon: n.clone() }).collect();
            self.all = Some((entries, index));
        }
    }

    /// Start an icon of no pack: an empty document called `name`, with a drawing to begin on.
    pub(super) fn new_icon(&mut self, name: &str) {
        let name: String = name.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '-' }).collect();
        let name = name.trim_matches('-').to_string();
        if name.is_empty() {
            self.note = "Give the icon a name.".to_string();
            return;
        }
        if icondoc::doc_path(&name).exists() {
            self.note = format!("There already is an icon called {name}; it is opened.");
            self.open(&name);
            return;
        }
        self.flush();
        self.homes.remove(&name);
        self.doc = Some(IconDoc::new(&name));
        self.note = format!("New icon {name}. It is used by programs that ask for an icon of that name.");
        self.sel = None;
        self.also.clear();
        self.collapsed.clear();
        self.undo.clear();
        self.redo.clear();
        self.pending = None;
        self.shown = None;
        self.counted = None;
        self.grid = None;
        self.grid_sent = None;
        self.outline = None;
        self.thumbs.clear();
        self.picker = None;
        self.vec_layer = None;
        self.stencil = None;
        self.version += 1;
        self.sent = None;
        self.left_tab = 0;
        self.naming = false;
        self.new_name.clear();
        self.start_drawing(vector::Tool::Rect);
    }

    /// Open the document of icon `name`: the saved one, or a new one made from the icon's SVG.
    pub(super) fn open(&mut self, asked: &str) {
        let target = open_target(asked);
        let name = target.as_str();
        self.links_all = false;
        self.flush();
        let path = icondoc::doc_path(name);
        let mut stencil: Option<Arc<Pic>> = None;
        let doc = if path.exists() {
            icondoc::load(&path).map_err(|e| format!("Cannot open {name}: {e}"))
        } else {
            let found = self.index.find(name, 128).or_else(|| self.all.as_ref().and_then(|(_, i)| i.find(name, 128)));
            match found {
                Some(p) if p.extension().is_some_and(|e| e == "svg") => std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| Ok(import_svg(name, &t)?)),
                // a bitmap has no shapes to make layers of: begin an empty drawing and trace the bitmap
                Some(_) => {
                    Ok(IconDoc::new(name))
                }
                None => Err(format!("No icon called {name} was found.")),
            }
        };
        match doc {
            Ok(mut d) => {
                // a new document of a folder or a kind of file goes where those are
                if !path.exists() {
                    d.context = links_of(name).0;
                }
                self.homes.remove(&d.name);
                self.doc = Some(d);
                self.note.clear();
                if name != asked {
                    self.note = format!("{asked} is a link to {name} in {SOURCE_THEME}: one icon for all its names.");
                }
            }
            Err(e) => {
                self.note = e;
                return;
            }
        }
        // an icon that is only a bitmap: its picture is the stencil, saved drawing or not
        let bitmap = self.index.find(name, 128).or_else(|| self.all.as_ref().and_then(|(_, i)| i.find(name, 128))).is_some_and(|p| p.extension().is_some_and(|e| e != "svg"));
        if bitmap {
            stencil = self.index.load(name, 256).or_else(|| self.all.as_ref().and_then(|(_, i)| i.load(name, 256))).map(|img| Arc::new(Pic::from_rgba(256, 256, img.as_raw())));
        }
        let trace = stencil.is_some() && self.doc.as_ref().is_some_and(|d| d.nodes.is_empty());
        self.stencil = stencil;
        if trace {
            self.note = format!("{name} is only a bitmap: its picture lies under the drawing to trace it.");
        }
        self.fresh();
        if trace {
            self.vec_layer = None;
            self.start_drawing(vector::Tool::Pen);
        }
    }

    /// Another document is open: nothing of the last one stays.
    pub(super) fn fresh(&mut self) {
        self.crop = None;
        (self.zoom, self.at) = (1.0, Default::default());
        self.sel = None;
        self.also.clear();
        self.collapsed.clear();
        self.undo.clear();
        self.redo.clear();
        self.pending = None;
        self.shown = None;
        self.counted = None;
        self.grid = None;
        self.grid_sent = None;
        self.outline = None;
        self.thumbs.clear();
        self.picker = None;
        self.tree_scroll = 0.0;
        self.insp_scroll = 0.0;
        self.version += 1;
        self.sent = None;
    }

    pub(super) fn touch(&mut self) {
        self.version += 1;
        self.save_due = true;
        self.outline = None;
    }

    /// Write the document if it changed.
    pub(super) fn flush(&mut self) {
        if !self.save_due {
            return;
        }
        self.save_due = false;
        let home = self.home();
        if let Some(d) = &self.doc {
            let path = match &home {
                Home::Library => icondoc::doc_path(&d.name),
                Home::File(p) => p.clone(),
                Home::Draft => files::draft_path(&d.name),
            };
            if let Err(e) = icondoc::save(&path, d) {
                self.note = format!("Could not save: {e}");
            }
        }
        if home != Home::Library {
            return;
        }
        // (written into the theme a moment after the last change, not after every press: it is heavy for 3D objects)
        self.live_due = Some(std::time::Instant::now());
    }

    /// The icon as it was made: a new document from the SVG of the icon it replaces.
    pub(super) fn original_of(&self, name: &str) -> Result<IconDoc, String> {
        match self.index.find(name, 128) {
            Some(p) if p.extension().is_some_and(|e| e == "svg") => std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| Ok(import_svg(name, &t)?)),
            Some(_) => Err("This icon is a PNG, so there is nothing to go back to.".to_string()),
            None => Err(format!("No icon called {name} was found.")),
        }
    }

    /// Throw away every change of this icon: it goes back to the original drawing. Undo brings the changes back.
    pub(super) fn reset_current(&mut self) {
        let Some(name) = self.doc.as_ref().map(|d| d.name.clone()) else { return };
        match self.original_of(&name) {
            Ok(fresh) => {
                if let Some(old) = self.doc.take() {
                    self.undo.push(old);
                    self.redo.clear();
                }
                self.doc = Some(fresh);
                self.sel = None;
                self.also.clear();
                self.touch();
                self.note = format!("{name} is the original again.");
            }
            Err(e) => self.note = e,
        }
    }

    /// Remove every document and the theme made from them: all icons are the originals again.
    pub(super) fn reset_all(&mut self) {
        let dir = icondoc::docs_dir();
        let mut n = 0;
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                if icondoc::is_document(&e.path()) && std::fs::remove_file(e.path()).is_ok() {
                    n += 1;
                }
            }
        }
        for d in iconrender::theme_dirs() {
            let _ = std::fs::remove_dir_all(d);
        }
        iconrender::touch_marker();
        self.save_due = false;
        self.undo.clear();
        self.redo.clear();
        self.sel = None;
        self.also.clear();
        let current = self.doc.as_ref().map(|d| d.name.clone());
        self.doc = current.and_then(|name| self.original_of(&name).ok());
        self.touch();
        self.save_due = false;
        self.confirm_reset_all = false;
        self.note = format!("{n} icons are the originals again.");
    }

    /// Write the icon in all six looks as large PNGs, to `~/Pictures/Memrium-Icons/<name>`.
    /// Write this icon (or, after the glass was tuned, all of them) into the icon theme, so that the shell shows them now.
    pub(super) fn live_write(&mut self, all: bool) {
        if !self.live || self.live_busy.swap(true, Ordering::AcqRel) {
            self.live_pending |= self.live;
            return;
        }
        self.live_pending = false;
        if !all && self.home() != Home::Library {
            // (only the icons of the library are in the theme)
            self.live_busy.store(false, Ordering::Release);
            return;
        }
        let docs: Vec<IconDoc> = if all { icondoc::saved_docs() } else { self.doc.iter().cloned().collect() };
        let (tune, busy) = (self.tune, self.live_busy.clone());
        std::thread::spawn(move || {
            // (it draws every look and size of the icon, with all the cores: behind what is done in the editor)
            iconrender::lower_priority();
            let last = docs.len().saturating_sub(1);
            for (i, d) in docs.iter().enumerate() {
                let _ = iconrender::build_one(d, tune, SOURCE_THEME, i == last);
            }
            busy.store(false, Ordering::Release);
        });
    }

    pub(super) fn start_build(&mut self) {
        if self.build.is_some() {
            return;
        }
        self.flush();
        let docs = icondoc::saved_docs();
        if docs.is_empty() {
            self.note = "Nothing to build yet: change an icon first.".into();
            return;
        }
        let (tx, rx) = channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let waker = self.waker.clone();
        let total = docs.len();
        std::thread::spawn(move || {
            let wake = |msg: Msg| {
                let _ = tx.send(msg);
                if let Some(w) = &waker {
                    w.wake();
                }
            };
            let out = iconrender::theme_dir();
            let result = iconrender::build_theme(&docs, SOURCE_THEME, &out, false, &|| flag.load(Ordering::Relaxed), &|d, t| wake(Msg::Progress(d, t)));
            wake(Msg::Done(result));
        });
        self.build = Some(Build { rx, cancel, done: 0, total });
        self.note.clear();
    }

    /// The row along the top: the menus (when the shell does not show them), the document and how it is kept, its history,
    /// and the theme made of the library. True when a control lies under the pointer, so a press there does not carry the
    /// window about.
    pub(super) fn draw_header(&mut self, ui: &mut Ui<'_>, row: [f32; 4], host: &mut Host) -> bool {
        let ink = ui.ink;
        let cy = row[1] + row[3] / 2.0;
        let mut used = false;
        // ---- from the right end
        let mut end = row[0] + row[2] - chrome::button_room(host)[1].max(14.0);
        const BUILD_W: f32 = 168.0;
        let r = [end - BUILD_W, cy - 16.0, BUILD_W, 32.0];
        used |= ui.hit(r);
        if let Some(job) = &self.build {
            let frac = (job.done as f32 / job.total.max(1) as f32).clamp(0.0, 1.0);
            ui.text_raw(r[0], cy - 1.0, &format!("{} / {}", job.done.min(job.total), job.total), 12.0, false, ink, 0.7, Align::Left);
            let track = [r[0], cy + 7.0, BUILD_W - 40.0, 4.0];
            ui.fill(track, 2.0, ink, 0.10);
            ui.fill([track[0], track[1], (track[2] * frac).max(4.0), track[3]], 2.0, ui.accent, 1.0);
            if widgets::round_button(ui, end - 16.0, cy, "x", Round::ink(30.0).glyph(16.0)) {
                job.cancel.store(true, Ordering::Relaxed);
            }
        } else if ui.icon_button(r, "hammer", "Build icon theme", true) {
            self.start_build();
        }
        end -= BUILD_W + 12.0;
        let bed = [end - 68.0, cy - 16.0, 68.0, 32.0];
        used |= ui.hit(bed);
        ui.bed(bed, 16.0);
        if widgets::round_button(ui, bed[0] + 18.0, cy, "undo-2", Round::ink(30.0).glyph(16.0).enabled(!self.undo.is_empty())) {
            self.undo_step();
        }
        if widgets::round_button(ui, bed[0] + 50.0, cy, "redo-2", Round::ink(30.0).glyph(16.0).enabled(!self.redo.is_empty())) {
            self.redo_step();
        }
        end = bed[0] - 14.0;
        // ---- from the left end
        let mut x = row[0] + 6.0;
        let menus = self.bar_menus();
        let w = chrome::header_menus(ui, host, &menus, x, cy, (end - x - 170.0).max(40.0));
        used |= ui.hit([x, row[1], w, row[3]]);
        x += w + 10.0;
        let room = (end - x).max(0.0);
        let (name, kept) = match &self.doc {
            Some(d) => (
                d.name.clone(),
                match self.home() {
                    Home::Library => "Saved as you work, in the library".to_string(),
                    Home::File(p) => format!("Saved as you work, in {}", p.display()),
                    Home::Draft => "A draft: Save As gives it a file".to_string(),
                },
            ),
            None => ("Sommerso".to_string(), "Pick an icon in the Icons tab".to_string()),
        };
        let name = fit(ui, &name, 15.0, true, room);
        ui.text_raw(x, cy - 1.0, &name, 15.0, true, ink, 0.95, Align::Left);
        let kept = fit(ui, &kept, 11.0, false, room);
        ui.text_raw(x, cy + 14.0, &kept, 11.0, false, ink, 0.5, Align::Left);
        used
    }

    /// What the program has to say, over the stage for a few seconds.
    pub(super) fn draw_note(&mut self, ui: &mut Ui<'_>, host: &mut Host) {
        const SHOWN: f32 = 7.0;
        if self.noted.as_ref().map_or("", |n| &n.0) != self.note {
            self.noted = (!self.note.is_empty()).then(|| (self.note.clone(), std::time::Instant::now()));
        }
        let Some((text, at)) = &self.noted else { return };
        let left = SHOWN - at.elapsed().as_secs_f32();
        if left <= 0.0 {
            return;
        }
        let (stage, a) = (self.stage, left.min(1.0));
        let text = fit(ui, text, 12.5, false, stage[2] - 72.0);
        let tw = ui.measure_raw(&text, 12.5, false) + 32.0;
        let r = [stage[0] + (stage[2] - tw) / 2.0, stage[1] + stage[3] - 86.0, tw, 34.0];
        ui.fill(r, 17.0, card_color(ui), 0.96 * a);
        ui.text_raw(r[0] + tw / 2.0, r[1] + 21.5, &text, 12.5, false, ui.ink, a, Align::Center);
        host.redraw = true;
    }
}
