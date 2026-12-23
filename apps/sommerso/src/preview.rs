//! The pictures shown: drawn by a thread of their own, a rough one at once and the careful one after it.

use super::*;

/// A drawn icon as the canvas takes it (made where the icon is drawn: it takes a millisecond or two).
pub(super) fn pic_of(img: &image::RgbaImage) -> Arc<Pic> {
    Arc::new(Pic::from_rgba(img.width(), img.height(), img.as_raw()))
}

/// How the next pictures of an object being turned are drawn on the card (rays a side of a pixel, part of the full size),
/// when the last ones took `ms` and are to take `aim`; `full`: the most rays, `grows`: how much longer a step more takes.
/// A ray a pixel first, and the size gives way: a picture a little smaller, stretched, is sharper than one whose rays stand
/// for blocks of pixels. The size stays while the time is near the aim (what lies under the object is kept from picture to
/// picture, but only at the same size).
pub(super) fn next_rough(ms: f32, aim: f32, samples: u32, scale: f32, full: u32, grows: f32) -> (u32, f32) {
    const LEAST: f32 = 0.6;
    // (the time goes with the pixels, the square of the side; in steps of a sixteenth)
    let fit = |to: f32| ((scale * (to / ms.max(1.0)).sqrt() * 16.0).floor() / 16.0).clamp(LEAST, 1.0);
    if ms > aim * 1.15 {
        if samples > 1 {
            (samples - 1, scale)
        } else if scale > LEAST {
            (samples, fit(aim).min(scale - 1.0 / 16.0).max(LEAST))
        } else {
            (0, scale)
        }
    } else if samples == 0 {
        (if ms * grows < aim { 1 } else { 0 }, scale)
    } else if scale < 1.0 {
        (samples, if ms < aim * 0.8 { fit(aim * 0.95).max(scale) } else { scale })
    } else if samples < full && ms * grows < aim * 0.95 {
        (samples + 1, scale)
    } else {
        (samples, scale)
    }
}

/// The small copies, each drawn at its own size on the screen's pixels (not shrunk from a bigger picture, which blurs them).
pub(super) fn small_copies(r: &mut Renderer, doc: &IconDoc, look: Appearance, px: f32) -> Vec<(u32, image::RgbaImage)> {
    SMALL.iter().map(|&n| (n, r.render(doc, look, ((n as f32 * px).round() as u32).max(8)))).collect()
}

/// The colours of the whole picture counted, of a copy small enough to be quick.
pub(super) fn counted(r: &mut Renderer, doc: &IconDoc, look: Appearance) -> Arc<Histogram> {
    let long = doc.canvas.size[0].max(doc.canvas.size[1]).min(1024);
    Arc::new(histogram(&r.render_canvas(doc, look, long)))
}

impl Composer {
    /// The document changed.
    /// The size in pixels of the icon drawn on the stage.
    pub(super) fn n(&self) -> u32 {
        // (of a picture with a frame it is the square the frame is cut of: that is what is drawn, and what the tools reach)
        let f = self.canvas().frame;
        if self.is_picture() {
            return self.square().round() as u32;
        }
        let shown = (BIG as f32 * self.zoom).clamp(160.0, 640.0);
        (shown / f[2].max(f[3])).min(1600.0).round() as u32
    }

    /// The pixels of the picture on the stage: the icon is drawn as big as the screen shows it, never stretched
    pub(super) fn n_px(&self) -> u32 {
        if self.is_picture() {
            return self.whole_px();
        }
        ((self.n() as f32 * self.px_scale).round() as u32).clamp(self.n(), 1600)
    }

    /// Start drawing the icon again when the document or the look changed: on the worker thread if there is one.
    pub(super) fn request_render(&mut self) {
        let Some(doc) = self.doc.clone() else { return };
        let by_icon = self.by_icon && self.look == Appearance::TintedLight;
        let part = self.at.part.filter(|_| self.is_picture());
        if self.sent != Some((self.version, self.look, by_icon, part)) {
            self.sent = Some((self.version, self.look, by_icon, part));
            match &self.jobs {
                Some(tx) => {
                    // (an object taken again: the careful picture of how it was is given up, not waited for)
                    if self.drafting {
                        self.stop.now();
                    }
                    let _ = tx.send(Job { version: self.version, look: self.look, doc: doc.clone(), flat: self.flat, n: self.n_px(), px: self.px_scale, tune: self.tune, backdrop: self.behind.clone(), behind: Vec::new(), by_icon, grid: false, small: !self.drafting && !self.is_picture(), draft: self.drafting, part });
                }
                None => {
                    let mut r = Renderer::new();
                    r.flat = self.flat;
                    r.tune = self.tune;
                    r.backdrop = self.behind.clone();
                    r.tint_by_icon = by_icon;
                    r.draft = self.drafting;
                    let img = part.and_then(|p| r.render_part(&doc, self.look, p));
                    let part = part.filter(|_| img.is_some());
                    let img = img.unwrap_or_else(|| r.render(&doc, self.look, self.n_px()));
                    r.backdrop = None;
                    let small = if self.drafting || self.is_picture() { Vec::new() } else { small_copies(&mut r, &doc, self.look, self.px_scale) };
                    self.accept(Done::One { version: self.version, look: self.look, part, big: pic_of(&img), img, small });
                    if doc.context == IconContext::Picture {
                        let bins = counted(&mut r, &doc, self.look);
                        self.accept(Done::Counted { version: self.version, look: self.look, bins });
                    }
                }
            }
        }
        // the overview is only drawn while it is shown, and not while an object is being turned (each look of it is drawn
        // as well as it can be, slow for clear glass): once the pointer is up
        if self.grid_sent != Some(self.version) && !self.drafting {
            self.grid_sent = Some(self.version);
            match &self.jobs {
                Some(tx) => {
                    let _ = tx.send(Job { version: self.version, look: self.look, doc, flat: self.flat, n: GRID_N, px: 1.0, tune: self.tune, backdrop: None, behind: self.grid_behind.clone().unwrap_or_default(), by_icon: false, grid: true, small: false, draft: false, part: None });
                }
                None => {
                    let mut r = Renderer::new();
                    r.flat = self.flat;
                    r.tune = self.tune;
                    let behind = self.grid_behind.clone().unwrap_or_default();
                    let imgs = GRID_ORDER.iter().enumerate().map(|(k, l)| {
                        r.backdrop = behind.get(k).cloned();
                        r.tint_by_icon = l.1;
                        (*l, r.render(&doc, l.0, GRID_N))
                    }).collect();
                    self.accept(Done::Grid { version: self.version, imgs });
                }
            }
        }
    }

    pub(super) fn accept(&mut self, d: Done) {
        match d {
            Done::One { version, look, part, img, big, small } => {
                // a picture of an older document is shown until the newer one arrives, but not after a newer one has been shown
                if self.shown.as_ref().is_some_and(|s| s.version > version) {
                    return;
                }
                let covers = part.map_or([0.0, 0.0, 1.0, 1.0], |p| [p.at[0] as f32, p.at[1] as f32, p.size[0] as f32, p.size[1] as f32].map(|v| v / p.side as f32));
                // (a rough picture, drawn while an object turns, comes without the small copies: the last ones stay)
                let small = if small.is_empty() && self.shown.as_ref().is_some_and(|s| s.look == look) {
                    self.shown.take().map(|s| s.small).unwrap_or_default()
                } else {
                    small.iter().map(|(n, img)| (*n, pic_of(img))).collect()
                };
                self.shown = Some(Shown { version, look, big, img, small, part, covers });
            }
            Done::Counted { version, look, bins } => self.counted = Some((version, look, bins)),
            Done::Grid { version, imgs } => {
                if self.grid.as_ref().is_some_and(|g| g.0 > version) {
                    return;
                }
                self.grid = Some((version, imgs.iter().map(|(l, img)| (*l, pic_of(img))).collect()));
            }
        }
    }

    /// `MEMRIUM_ICONS_SPIN=<zoom of the stage, 0.5 to 2>`: the first 3D object turns by itself, as if dragged, and every second the frames of the window
    /// and the new pictures of the icon in them are told. Nothing is saved. For measuring the whole of it.
    pub(super) fn spin(&mut self, host: &mut Host) {
        if self.spinning.is_none() {
            return;
        }
        if let Some(z) = std::env::var("MEMRIUM_ICONS_SPIN").ok().and_then(|z| z.parse().ok()) {
            self.set_zoom(z);
        }
        let full = self.n_px();
        let Some((since, frames, pictures)) = &mut self.spinning else { return };
        *frames += 1;
        let version = self.shown.as_ref().map_or(0, |s| s.version);
        if version != self.spun {
            (*pictures, self.spun) = (*pictures + 1, version);
        }
        let took = since.elapsed().as_secs_f32();
        if took >= 1.0 {
            let side = self.shown.as_ref().map_or(0, |s| s.img.width());
            eprintln!("[icons] turning: {:.0} frames a second, {:.0} pictures of the icon, {side} px of {full}", *frames as f32 / took, *pictures as f32 / took);
            (*since, *frames, *pictures) = (std::time::Instant::now(), 0, 0);
        }
        let id = self.doc.as_ref().and_then(|d| d.layers().iter().find(|l| matches!(&l.kind, Kind::Layer(l) if Solid::is(&l.svg))).map(|l| l.id));
        if let Some((id, mut s)) = id.and_then(|id| Some((id, self.solid_of(id)?))) {
            s.turn += 1.0;
            self.set_solid(id, s);
            self.save_due = false;
        }
        host.redraw = true;
    }

    pub(super) fn poll(&mut self) {
        if let Some(got) = self.model_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.model_rx = None;
            match got {
                Ok((name, s)) => {
                    self.add_solid(&name, s);
                    self.note = format!("{name} was added as a 3D object. Drag it on the icon to turn it.");
                }
                Err(e) => self.note = e,
            }
        }
        let (mut one, mut grid, mut counted) = (None, None, None);
        if let Some(rx) = &self.results {
            while let Ok(d) = rx.try_recv() {
                match d {
                    Done::One { .. } => one = Some(d),
                    Done::Grid { .. } => grid = Some(d),
                    Done::Counted { .. } => counted = Some(d),
                }
            }
        }
        for d in [one, grid, counted].into_iter().flatten() {
            self.accept(d);
        }
        self.request_render();
    }

    /// The small picture of a layer for the list.
    pub(super) fn thumb(&mut self, id: u32) -> Option<Arc<Pic>> {
        let doc = self.doc.as_ref()?;
        let node = doc.find(id)?;
        let Kind::Layer(layer) = &node.kind else { return None };
        // (while an object is turned the list keeps the picture it had: it is drawn again once let go)
        if self.drafting {
            if let Some((_, pic)) = self.thumbs.get(&id) {
                return Some(pic.clone());
            }
        }
        let p = iconrender::effective_props(node, self.look);
        let look = self.look;
        let key = hash_of(&[&|h| layer.svg.hash(h), &|h| p.fill.map(|c| c.map(|v| v.to_bits())).hash(h), &|h| look.slot().hash(h)]);
        if let Some((k, pic)) = self.thumbs.get(&id) {
            if *k == key {
                return Some(pic.clone());
            }
        }
        let img = self.drawer.raster(layer, &p, self.look, 48);
        let pic = Arc::new(Pic::from_rgba(48, 48, img.as_raw()));
        self.thumbs.insert(id, (key, pic.clone()));
        Some(pic)
    }

    pub(super) fn source_pic(&mut self, icon: &str) -> Option<Arc<Pic>> {
        if let Some(p) = self.sources.get(icon) {
            return p.clone();
        }
        let pic = self.index.load(icon, 64).or_else(|| self.all.as_ref().and_then(|(_, i)| i.load(icon, 64))).map(|img| Arc::new(Pic::from_rgba(64, 64, img.as_raw())));
        self.sources.insert(icon.to_string(), pic.clone());
        pic
    }
}
