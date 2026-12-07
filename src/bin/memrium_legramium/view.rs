//! The messenger screen: the floating glass sidebar (search, chat list) and the conversation sheet.

use super::{Legramium, RAIL_W, SIDE_W, TOP_H};
use crate::layout::{self, Row, Thread, BUBBLE_FONT, LINE_H, MP, NAME_H, PAD_X, QUOTE_H, TICK_W};
use crate::model::{avatar_color, clock, row_time, Kind, MediaKind};
use crate::net::Cmd;
use crate::widgets::{badge, fit, mix};
use chebrium::app::Host;
use chebrium::chrome;
use chebrium::draw::Align;
use chebrium::ui::{inside, Ui};
use chebrium::widgets;

const ROW_H: f32 = 64.0;
const ROW_STEP: f32 = 66.0;
const LIST_TOP: f32 = 100.0;
const RAIL_STEP: f32 = 68.0;
const FOOT_H: f32 = 30.0;
const COMP_H: f32 = 62.0;
const TIME_FONT: f32 = 10.5;
const THREAD_SCROLL: u64 = 91_001;
const ROW_BASE: u64 = 0x5eed_0000_0000;
const WHITE: [f32; 3] = [1.0; 3];

/// A laid-out conversation, kept until the messages, the width or the chat change.
pub struct ThreadCache {
    chat: i64,
    rev: u64,
    width: u32,
    thread: Thread,
}

impl Legramium {
    pub(super) fn draw_main(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let [w, h] = size;
        let ink = ui.ink;
        let dark = ink[0] > 0.5;
        let paper = if dark { [0.0; 3] } else { [1.0; 3] };
        // the conversation is one sheet of paper next to the sidebar's floating glass
        // the backdrop runs under the whole window: the glass of the sidebar bends and frosts it too
        ui.fill([0.0, 0.0, w, h], 0.0, paper, if dark { 0.32 } else { 0.78 });
        wallpaper(ui, [0.0, 0.0, w, h], dark);
        self.draw_thread(ui, [SIDE_W, 0.0, w - SIDE_W, h], host);
        self.draw_sidebar(ui, size, host);
        // a failure from the network, as a pill under the title row
        if !self.error.is_empty() {
            let fade = (1.0 - ((self.error_age - 6.0) / 2.0).clamp(0.0, 1.0)) * (self.error_age * 6.0).min(1.0);
            let msg = fit(ui, &self.error, 12.5, false, w - SIDE_W - 80.0);
            let tw = ui.measure_raw(&msg, 12.5, false) + 28.0;
            let x = SIDE_W + (w - SIDE_W - tw) / 2.0;
            ui.fill([x, TOP_H + 6.0, tw, 28.0], 14.0, [0.92, 0.3, 0.27], 0.9 * fade);
            ui.text_raw(x + tw / 2.0, TOP_H + 24.5, &msg, 12.5, true, WHITE, fade, Align::Center);
        }
        chrome::integrated(ui, host, size, TOP_H, false);
    }

    // ---------------------------------------------------------------------------------------- sidebar

    fn draw_sidebar(&mut self, ui: &mut Ui<'_>, size: [f32; 2], host: &mut Host) {
        let h = size[1];
        let (ink, accent) = (ui.ink, ui.accent);
        let dark = ink[0] > 0.5;
        let paper = if dark { [0.0; 3] } else { [1.0; 3] };
        // two glass plates: the folder rail and the chat list
        let rail = [8.0, 8.0, RAIL_W - 10.0, h - 16.0];
        let panel = [RAIL_W, 8.0, SIDE_W - RAIL_W - 8.0, h - 16.0];
        ui.glass(rail, 24.0, 2.6);
        ui.glass(panel, 24.0, 2.6);
        self.draw_rail(ui, rail, host);

        // search: a glass squircle
        let sr = [panel[0] + 12.0, 54.0, panel[2] - 24.0, 34.0];
        ui.glass(sr, 17.0, 2.0);
        let mut q = self.search.clone();
        if ui.text_field_bare([sr[0] + 6.0, sr[1], sr[2] - 40.0, sr[3]], "search", &mut q) {
            self.search = q;
            self.list_scroll = 0.0;
        }
        if self.search.is_empty() {
            ui.text_raw(sr[0] + 16.0, sr[1] + 21.5, "Search", 12.5, false, ink, 0.4, Align::Left);
        }
        ui.glyph(sr[0] + sr[2] - 20.0, sr[1] + 17.0, 15.0, if self.search.is_empty() { "search" } else { "x" }, ink, 0.5);
        if !self.search.is_empty() && ui.click && ui.hit([sr[0] + sr[2] - 34.0, sr[1], 34.0, 34.0]) {
            self.search.clear();
        }

        // the chats that match
        let needle = self.search.to_lowercase();
        let folder = self.folder.checked_sub(1).and_then(|i| self.folders.get(i)).cloned();
        let shown: Vec<usize> = (0..self.chats.list.len())
            .filter(|&i| {
                let c = &self.chats.list[i];
                folder.as_ref().map_or(true, |f| f.matches(c)) && (needle.is_empty() || c.title.to_lowercase().contains(&needle))
            })
            .collect();
        let list = [panel[0], LIST_TOP, panel[2], (h - 8.0 - FOOT_H - LIST_TOP).max(ROW_H)];

        // one highlight glides to the open chat (content coordinates, so scrolling does not make it lag)
        let sel_pos = self.selected.and_then(|id| shown.iter().position(|&i| self.chats.list[i].id == id));
        match sel_pos {
            Some(p) => {
                let target = [list[0] + 8.0, p as f32 * ROW_STEP + 2.0, list[2] - 16.0, ROW_H];
                for (s, v) in self.sel_hl.iter_mut().zip(target) {
                    s.target = v;
                }
                self.sel_hl[4].target = 1.0;
                if !self.sel_init {
                    self.sel_init = true;
                    for s in self.sel_hl.iter_mut() {
                        s.snap();
                    }
                    self.sel_hl[4].x = 0.0;
                }
            }
            None => self.sel_hl[4].target = 0.0,
        }
        let dt = ui.dt();
        for s in self.sel_hl.iter_mut() {
            s.update(dt);
        }
        host.redraw |= self.sel_hl.iter().any(|s| !s.at_rest());

        let area = widgets::scroll_area(ui, list, shown.len() as f32 * ROW_STEP + 4.0, &mut self.list_scroll);
        host.redraw |= (area.offset - self.list_scroll).abs() > 0.3;
        let a = self.sel_hl[4].x.clamp(0.0, 1.0);
        let hl = [self.sel_hl[0].x, area.y(self.sel_hl[1].x), self.sel_hl[2].x.max(0.0), self.sel_hl[3].x.max(0.0)];
        ui.fill(hl, 18.0, accent, a);

        let mut open = None;
        let now = self.now;
        for (p, &i) in shown.iter().enumerate() {
            let y = area.y(p as f32 * ROW_STEP + 2.0);
            if y + ROW_H < list[1] || y > list[1] + list[3] {
                continue;
            }
            let r = [list[0] + 8.0, y, list[2] - 16.0, ROW_H];
            let c = self.chats.list[i].clone();
            let id = c.id;
            let sel = self.selected == Some(id);
            let hov = area.hit(ui, r);
            let k = ROW_BASE ^ (id as u64).wrapping_mul(0x9E37_79B9);
            let wash = ui.ease(k, if hov && !sel { 1.0 } else { 0.0 }, 22.0);
            let on = ui.ease(k ^ 1, if sel { 1.0 } else { 0.0 }, 18.0);
            ui.fill(r, 18.0, ink, 0.07 * wash);
            let text = mix(ink, WHITE, on);
            let dim = 0.6 + 0.15 * on;
            self.avatar(ui, r[0] + 12.0 + 23.0, r[1] + ROW_H / 2.0, 46.0, id, &c.title, 1.0);
            let tx = r[0] + 70.0;
            let right = r[0] + r[2] - 12.0;
            // time, with the read ticks in front of it when the last message is ours
            let time = row_time(c.date, now);
            let tw = ui.measure_raw(&time, 11.0, false);
            ui.text_raw(right, r[1] + 25.0, &time, 11.0, false, text, dim * 0.85, Align::Right);
            let mut head_r = right - tw - 6.0;
            if c.last_out {
                ui.glyph(head_r - 7.0, r[1] + 21.0, 14.0, if c.last_read { "check-check" } else { "check" }, if sel { WHITE } else { accent }, 0.95);
                head_r -= 18.0;
            }
            // a type glyph before the name: people, megaphone, bot
            let mut name_x = tx;
            let tg = match c.kind {
                Kind::Group => Some("users"),
                Kind::Channel => Some("megaphone"),
                Kind::Bot => Some("bot"),
                Kind::User => None,
            };
            if let Some(g) = tg {
                ui.glyph(tx + 7.0, r[1] + 20.0, 14.0, g, text, 0.75);
                name_x += 19.0;
            }
            let title = fit(ui, &c.title, 13.5, true, (head_r - name_x - 4.0).max(40.0));
            ui.text_raw(name_x, r[1] + 25.0, &title, 13.5, true, text, 0.95, Align::Left);
            let mut pw = right - tx;
            if c.unread > 0 {
                let (bg, bga, fg) = if c.muted { (text, 0.35, text) } else { (mix(accent, WHITE, on), 1.0, mix(WHITE, accent, on)) };
                let bw = (ui.measure_raw(&c.unread.min(999).to_string(), 11.0, true) + 12.0).max(20.0);
                badge(ui, right, r[1] + 44.0, c.unread, bg, bga, fg);
                pw -= bw + 8.0;
            } else if c.pinned {
                ui.glyph(right - 7.0, r[1] + 44.0, 14.0, "pin", text, 0.5);
                pw -= 22.0;
            }
            let preview = fit(ui, &c.last, 12.5, false, pw.max(40.0));
            ui.text_raw(tx, r[1] + 48.0, &preview, 12.5, false, text, dim, Align::Left);
            if ui.click && hov {
                open = Some(id);
            }
        }
        area.end(ui);
        if shown.is_empty() {
            let msg = if self.chats.list.is_empty() { "No chats yet" } else { "Nothing found" };
            ui.text(list[0] + list[2] / 2.0, list[1] + 60.0, msg, 13.0, false, ink, 0.45, Align::Center);
        }
        if let Some(id) = open {
            self.select(id);
            host.redraw = true;
        }

        // the footer: who is signed in, or that the link is down
        let (foot, alpha) = if self.offline { ("Reconnecting…".to_string(), 0.75) } else { (self.me.clone(), 0.45) };
        let foot = fit(ui, &foot, 11.5, false, panel[2] - 56.0);
        ui.text_raw(panel[0] + panel[2] / 2.0, h - 20.0, &foot, 11.5, false, ink, alpha, Align::Center);
    }

    // ------------------------------------------------------------------------------------------ folder rail

    /// The folders down the left: all chats, then the user's folders, each with its unread count.
    fn draw_rail(&mut self, ui: &mut Ui<'_>, rail: [f32; 4], host: &mut Host) {
        let (ink, accent) = (ui.ink, ui.accent);
        let top = 56.0;
        let view = [rail[0], top, rail[2], rail[3] - (top - rail[1]) - 4.0];
        let n = self.folders.len() + 1;
        let content = n as f32 * RAIL_STEP;
        let max = (content - view[3]).max(0.0);
        if ui.scroll != 0.0 && inside(ui.mouse, view) {
            self.rail_scroll = (self.rail_scroll - ui.scroll).clamp(0.0, max);
            host.redraw = true;
        }
        self.rail_scroll = self.rail_scroll.clamp(0.0, max);
        ui.push_clip(view);
        let mut pick = None;
        for i in 0..n {
            let y = top + i as f32 * RAIL_STEP - self.rail_scroll;
            if y + RAIL_STEP < top || y > view[1] + view[3] {
                continue;
            }
            let (name, glyph) = if i == 0 { ("All chats".to_string(), "message-square") } else { let f = &self.folders[i - 1]; (f.name.clone(), folder_glyph(&f.name)) };
            let unread = self.chats.list.iter().filter(|c| c.unread > 0 && (i == 0 || self.folders[i - 1].matches(c))).count();
            let r = [rail[0] + 5.0, y, rail[2] - 10.0, RAIL_STEP - 4.0];
            let hov = ui.hit(r) && inside(ui.mouse, view);
            let sel = self.folder == i;
            let k = ROW_BASE ^ 0xF01D ^ (i as u64) << 8;
            let on = ui.ease(k, if sel { 1.0 } else { 0.0 }, 20.0);
            let wash = ui.ease(k ^ 1, if hov && !sel { 1.0 } else { 0.0 }, 22.0);
            ui.fill(r, 17.0, ink, 0.07 * wash);
            ui.fill(r, 17.0, accent, 0.20 * on);
            ui.fill([r[0] + 9.0, r[1] + 0.5, r[2] - 18.0, 1.0], 0.5, WHITE, 0.35 * on);
            let cx = r[0] + r[2] / 2.0;
            let col = mix(ink, accent, on);
            ui.glyph(cx, r[1] + 22.0, 22.0, glyph, col, 0.55 + 0.4 * on);
            let label = fit(ui, &name, 10.5, sel, r[2] - 4.0);
            ui.text_raw(cx, r[1] + 48.0, &label, 10.5, sel, col, 0.6 + 0.35 * on, Align::Center);
            if unread > 0 {
                let w = (ui.measure_raw(&unread.min(999).to_string(), 10.0, true) + 10.0).max(18.0);
                ui.fill([cx + 6.0, r[1] + 1.0, w, 17.0], 8.5, accent, 1.0);
                ui.text_raw(cx + 6.0 + w / 2.0, r[1] + 13.0, &unread.min(999).to_string(), 10.0, true, WHITE, 1.0, Align::Center);
            }
            if ui.click && hov {
                pick = Some(i);
            }
        }
        ui.pop_clip();
        if let Some(i) = pick {
            self.folder = i;
            self.list_scroll = 0.0;
            self.sel_init = false;
            host.redraw = true;
        }
    }

    // ------------------------------------------------------------------------------------------ thread

    fn draw_thread(&mut self, ui: &mut Ui<'_>, area: [f32; 4], host: &mut Host) {
        let [ax, _, aw, ah] = area;
        let ink = ui.ink;
        let dark = ink[0] > 0.5;
        let Some(chat_id) = self.selected else {
            ui.glyph(ax + aw / 2.0, ah / 2.0 - 24.0, 40.0, "users", ink, 0.18);
            ui.text(ax + aw / 2.0, ah / 2.0 + 24.0, "Select a chat to start messaging", 14.0, false, ink, 0.45, Align::Center);
            return;
        };
        let Some(chat) = self.chats.get(chat_id).cloned() else { return };
        let pop = self.pop.x.clamp(0.0, 1.06);
        let fade = pop.min(1.0);
        let lift = (1.0 - pop) * 14.0;
        let accent = ui.accent;

        // ---- the messages (drawn first: the header and the composer float over them as glass)
        let vp = [ax, 0.0, aw, ah - COMP_H];
        let msgs = self.history.get(chat_id);
        let rev = self.history.rev(chat_id);
        let width = aw as u32;
        let stale = self.cache.as_ref().map_or(true, |c| c.chat != chat_id || c.rev != rev || c.width != width);
        if stale {
            let time_w = ui.measure_raw("00:00", TIME_FONT, false) + 2.0;
            let thread = layout::layout(msgs, aw, chat.group, self.now, time_w, &mut |s| ui.measure_raw(s, BUBBLE_FONT, false));
            self.cache = Some(ThreadCache { chat: chat_id, rev, width, thread });
        }
        let cache = self.cache.as_ref().unwrap();
        let total = cache.thread.total + 16.0 + TOP_H;
        let max_scroll = (total - vp[3]).max(0.0);
        if ui.scroll != 0.0 && inside(ui.mouse, vp) {
            self.thread_scroll -= ui.scroll;
            host.redraw = true;
        }
        self.thread_scroll = self.thread_scroll.clamp(0.0, max_scroll);
        // the bar counts from the top, the thread from the bottom (the newest message is at offset 0)
        let mut from_top = max_scroll - self.thread_scroll;
        if widgets::scrollbar(ui, widgets::bar_track([vp[0], TOP_H, vp[2], vp[3] - TOP_H]), total, vp[3], &mut from_top) {
            self.thread_scroll = (max_scroll - from_top).clamp(0.0, max_scroll);
            ui.snap(THREAD_SCROLL, self.thread_scroll);
        }
        let target = self.thread_scroll;
        let scroll = ui.ease(THREAD_SCROLL, target, 18.0);
        host.redraw |= (scroll - target).abs() > 0.3;
        // near the top: ask for the page above (once per oldest message)
        if max_scroll > 0.0 && self.thread_scroll > max_scroll - 240.0 {
            if let Some(oldest) = self.history.oldest_id(chat_id) {
                if self.older_asked.insert((chat_id, oldest)) {
                    self.send_cmd(Cmd::Older(chat_id, oldest));
                }
            }
        } else if max_scroll == 0.0 && msgs.len() >= 50 {
            if let Some(oldest) = self.history.oldest_id(chat_id) {
                if self.older_asked.insert((chat_id, oldest)) {
                    self.send_cmd(Cmd::Older(chat_id, oldest));
                }
            }
        }

        let cache = self.cache.as_ref().unwrap();
        let msgs = self.history.get(chat_id);
        let bottom = vp[1] + vp[3] - 8.0 + scroll + lift;
        let top_y = bottom - cache.thread.total;
        ui.push_clip(vp);
        let mut sender_avatars: Vec<(f32, f32, i64, String)> = Vec::new();
        let mut want: Vec<i32> = Vec::new();
        let side_pad = if chat.group { 16.0 + 34.0 } else { 16.0 };
        for (y, row) in &cache.thread.rows {
            let ry = top_y + y;
            match row {
                Row::Day(label) => {
                    if ry + layout::SEP_H < vp[1] || ry > vp[1] + vp[3] {
                        continue;
                    }
                    let tw = ui.measure_raw(label, 11.0, true) + 22.0;
                    let r = [ax + (aw - tw) / 2.0, ry + 4.0, tw, 22.0];
                    ui.glass(r, 11.0, 0.8 * fade);
                    ui.text_raw(r[0] + tw / 2.0, r[1] + 15.0, label, 11.0, true, ink, 0.7 * fade, Align::Center);
                }
                Row::Bubble(b) => {
                    if ry + b.h + NAME_H < vp[1] || ry - NAME_H > vp[1] + vp[3] {
                        continue;
                    }
                    let m = &msgs[b.msg];
                    let bx = if m.out { ax + aw - 16.0 - b.w } else { ax + side_pad };
                    let r = [bx, ry, b.w, b.h];
                    let radius = 19.0f32.min(b.h / 2.0);
                    let pic = if b.media.is_some() { self.thumbs.get(&(chat_id, m.id)).and_then(|p| p.clone()) } else { None };
                    if b.media.is_some() && !self.thumbs.contains_key(&(chat_id, m.id)) {
                        want.push(m.id);
                    }
                    if !b.bare {
                        let a = if m.pending { 0.65 } else { 1.0 } * fade;
                        if m.out {
                            let lo = [accent[0] * 0.8, accent[1] * 0.8, accent[2] * 0.8];
                            ui.grad(r, radius, mix(accent, WHITE, 0.10), lo, a);
                            // the lit rim: a crisp line along the top
                            ui.fill([r[0] + radius * 0.6, r[1] + 0.5, (r[2] - radius * 1.2).max(0.0), 1.0], 0.5, WHITE, 0.45 * a);
                        } else {
                            ui.fill(r, radius, ink, (if dark { 0.15 } else { 0.08 }) * fade);
                            ui.fill([r[0] + radius * 0.6, r[1] + 0.5, (r[2] - radius * 1.2).max(0.0), 1.0], 0.5, WHITE, (if dark { 0.16 } else { 0.8 }) * fade);
                        }
                    }
                    let fg = if m.out { WHITE } else { ink };
                    // the quote of a reply
                    if b.quote {
                        let qr = [bx + 8.0, ry + 6.0, b.w - 16.0, QUOTE_H - 8.0];
                        let bar = if m.out { WHITE } else { accent };
                        ui.fill(qr, 8.0, bar, 0.14 * fade);
                        ui.fill([qr[0] + 1.0, qr[1] + 4.0, 3.0, qr[3] - 8.0], 1.5, bar, 0.9 * fade);
                        let replied = m.reply.and_then(|id| msgs.iter().find(|x| x.id == id));
                        let (who, what) = match replied {
                            Some(x) => (if x.out { "You".to_string() } else if x.sender.is_empty() { chat.title.clone() } else { x.sender.clone() }, one_line_of(x)),
                            None => ("Reply".to_string(), "Message".to_string()),
                        };
                        let who = fit(ui, &who, 11.5, true, qr[2] - 20.0);
                        let what = fit(ui, &what, 12.0, false, qr[2] - 20.0);
                        ui.text_raw(qr[0] + 11.0, qr[1] + 13.5, &who, 11.5, true, bar, 0.95 * fade, Align::Left);
                        ui.text_raw(qr[0] + 11.0, qr[1] + 27.5, &what, 12.0, false, fg, 0.8 * fade, Align::Left);
                    }
                    // the picture
                    if let (Some(mr), Some(info)) = (b.media, m.media.as_ref()) {
                        let rr = [bx + mr[0], ry + mr[1], mr[2], mr[3]];
                        match &pic {
                            Some(p) => ui.picture(rr, p, [0.0, 0.0, p.w as f32, p.h as f32], fade),
                            None => {
                                ui.fill(rr, 16.0, ink, 0.10 * fade);
                                let g = if info.kind == MediaKind::Video { "video" } else { "image" };
                                ui.glyph(rr[0] + rr[2] / 2.0, rr[1] + rr[3] / 2.0, 28.0, g, ink, 0.3 * fade);
                            }
                        }
                        if info.kind == MediaKind::Video {
                            let c = [rr[0] + rr[2] / 2.0, rr[1] + rr[3] / 2.0];
                            ui.fill([c[0] - 22.0, c[1] - 22.0, 44.0, 44.0], 22.0, [0.0; 3], 0.45 * fade);
                            ui.fill([c[0] - 21.0, c[1] - 21.5, 42.0, 1.0], 0.5, WHITE, 0.25 * fade);
                            ui.glyph(c[0] + 1.0, c[1], 20.0, "play", WHITE, 0.95 * fade);
                            if !info.label.is_empty() {
                                let tw = ui.measure_raw(&info.label, 10.5, false) + 14.0;
                                ui.fill([rr[0] + 8.0, rr[1] + 8.0, tw, 20.0], 10.0, [0.0; 3], 0.45 * fade);
                                ui.text_raw(rr[0] + 8.0 + tw / 2.0, rr[1] + 22.0, &info.label, 10.5, false, WHITE, 0.95 * fade, Align::Center);
                            }
                        }
                    }
                    for (i, line) in b.lines.iter().enumerate() {
                        ui.text_raw(bx + PAD_X, ry + b.top + i as f32 * LINE_H + 14.0, line, BUBBLE_FONT, false, fg, 0.97 * fade, Align::Left);
                    }
                    // time stamp at the bottom right: on the picture when there is no caption; ticks for ours
                    let over_pic = b.lines.is_empty() && b.media.is_some();
                    let ts = clock(m.date);
                    let tw = ui.measure_raw(&ts, TIME_FONT, false);
                    let (tr, ty) = if over_pic { (bx + b.w - 10.0 - if b.bare { 4.0 } else { MP }, ry + b.h - 12.0 - if b.bare { 0.0 } else { MP }) } else { (bx + b.w - PAD_X, ry + b.h - 10.0) };
                    let tick_w = if m.out { TICK_W } else { 0.0 };
                    if over_pic {
                        let pw = tw + tick_w + 14.0;
                        ui.fill([tr - pw + 4.0, ty - 14.0, pw, 20.0], 10.0, [0.0; 3], 0.42 * fade);
                    }
                    let (fgt, ta) = if over_pic { (WHITE, 0.95) } else if m.out { (WHITE, 0.78) } else { (ink, 0.5) };
                    let ta = ta * fade;
                    ui.text_raw(tr, ty, &ts, TIME_FONT, false, fgt, ta, Align::Right);
                    if m.out {
                        let (g, a) = if m.pending {
                            ("clock", ta)
                        } else if m.id <= chat.read_out {
                            ("check-check", ta + 0.2)
                        } else {
                            ("check", ta)
                        };
                        ui.glyph(tr - tw - 9.0, ty - 4.0, 13.0, g, fgt, a.min(1.0));
                    }
                    if b.name {
                        let who = fit(ui, &m.sender, 10.5, true, aw * 0.6);
                        ui.text_raw(bx + 8.0, ry - 4.0, &who, 10.5, true, avatar_color(m.sender_id), 0.95 * fade, Align::Left);
                    }
                    if chat.group && !m.out && b.last {
                        sender_avatars.push((ax + 16.0 + 14.0, ry + b.h - 14.0, m.sender_id, m.sender.clone()));
                    }
                }
            }
        }
        for (x, y, id, name) in sender_avatars {
            self.avatar(ui, x, y, 28.0, id, &name, fade);
        }
        ui.pop_clip();
        for id in want {
            self.thumb(chat_id, id);
        }
        let msgs = self.history.get(chat_id);
        if msgs.is_empty() {
            let text = if self.opened.contains(&chat_id) { "No messages here yet" } else { "" };
            ui.text(ax + aw / 2.0, vp[1] + vp[3] / 2.0, text, 13.0, false, ink, 0.4, Align::Center);
        }

        // ---- header: a glass bar with the avatar, the name, how the person is, and the tools
        let bar = [ax + 10.0, 6.0, aw - 20.0, TOP_H - 6.0];
        ui.glass(bar, 22.0, 2.4 * fade.max(0.01));
        let cy = bar[1] + bar[3] / 2.0;
        self.avatar(ui, ax + 36.0, cy + lift * 0.3, 34.0, chat.id, &chat.title, fade);
        let tools = 4.0 * 34.0 + 12.0;
        let name = fit(ui, &chat.title, 15.0, true, aw - 90.0 - tools);
        ui.text_raw(ax + 60.0, cy - 2.0, &name, 15.0, true, ink, 0.95 * fade, Align::Left);
        let online = chat.status == "online";
        let sub = if chat.status.is_empty() { if chat.group { "group chat".to_string() } else { "personal chat".to_string() } } else { chat.status.clone() };
        ui.text_raw(ax + 60.0, cy + 13.0, &sub, 11.0, false, if online { accent } else { ink }, (if online { 0.95 } else { 0.5 }) * fade, Align::Left);
        for (i, g) in ["search", "phone", "panel-right", "ellipsis-vertical"].iter().enumerate() {
            let cx = bar[0] + bar[2] - 28.0 - (3 - i) as f32 * 34.0;
            let hit = [cx - 16.0, cy - 16.0, 32.0, 32.0];
            let hov = ui.hit(hit);
            let k = ui.ease(ROW_BASE ^ 0xAA ^ i as u64, if hov { 1.0 } else { 0.0 }, 22.0);
            ui.fill(hit, 14.0, ink, 0.09 * k * fade);
            ui.glyph(cx, cy, 17.0, g, ink, (0.5 + 0.3 * k) * fade);
        }

        // ---- composer: a glass field with a plus on the left, and a round send / mic button
        let btn_d = 40.0;
        let field = [ax + 16.0, ah - 8.0 - 42.0, aw - 32.0 - btn_d - 10.0, 42.0];
        ui.glass(field, 21.0, 2.4);
        ui.glyph(field[0] + 24.0, field[1] + 21.0, 19.0, "plus", ink, 0.5);
        let inner = [field[0] + 46.0, field[1], field[2] - 56.0, field[3]];
        if self.focus_composer {
            self.focus_composer = false;
            ui.begin_edit("composer", &self.draft);
        }
        let mut buf = self.draft.clone();
        let changed = ui.text_field_bare(inner, "composer", &mut buf);
        if changed {
            self.draft = buf;
        }
        if self.draft.is_empty() {
            ui.text_raw(inner[0] + 4.0, inner[1] + 26.0, "Write a message…", 12.5, false, ink, 0.4, Align::Left);
        }
        let b = [field[0] + field[2] + 10.0, field[1] + 1.0, btn_d, btn_d];
        let hov = ui.hit(b);
        let k = ui.ease(ROW_BASE ^ 77, if hov { 1.0 } else { 0.0 }, 22.0);
        let grow = 1.0 + 0.06 * k;
        let bb = [b[0] - b[2] * (grow - 1.0) / 2.0, b[1] - b[3] * (grow - 1.0) / 2.0, b[2] * grow, b[3] * grow];
        let has = !self.draft.trim().is_empty();
        ui.grad(bb, bb[2] * 0.36, mix(accent, WHITE, 0.12), [accent[0] * 0.78, accent[1] * 0.78, accent[2] * 0.78], 1.0);
        ui.fill([bb[0] + 8.0, bb[1] + 0.5, bb[2] - 16.0, 1.0], 0.5, WHITE, 0.5);
        ui.glyph(b[0] + btn_d / 2.0, b[1] + btn_d / 2.0, 19.0, if has { "arrow-up" } else { "mic" }, WHITE, 1.0);
        if has && ((changed && self.enter) || (ui.click && hov)) {
            self.send_draft();
            self.focus_composer = true;
            host.redraw = true;
        }
    }
}

/// The glyph of a folder from its name: channels, bots and chats get theirs, the rest a folder.
fn folder_glyph(name: &str) -> &'static str {
    let n = name.to_lowercase();
    if n.contains("канал") || n.contains("channel") {
        "megaphone"
    } else if n.contains("бот") || n.contains("bot") {
        "bot"
    } else if n.contains("чат") || n.contains("group") || n.contains("груп") {
        "users"
    } else if n.contains("personal") || n.contains("особист") || n.contains("люди") {
        "user"
    } else if n.contains("арх") || n.contains("archiv") {
        "archive"
    } else {
        "folder"
    }
}

/// One line of what a message says, for a quote.
fn one_line_of(m: &crate::model::Message) -> String {
    crate::model::one_line(&m.text)
}

/// The backdrop of a conversation: a soft two-colour gradient with a few big blurred-looking discs.
fn wallpaper(ui: &mut Ui<'_>, r: [f32; 4], dark: bool) {
    let (top, bot) = if dark { ([0.05, 0.08, 0.10], [0.11, 0.08, 0.17]) } else { ([0.80, 0.91, 0.88], [0.82, 0.82, 0.96]) };
    ui.grad(r, 0.0, top, bot, 0.96);
    let discs: [(f32, f32, f32, [f32; 3]); 5] = [
        (0.15, 0.20, 0.30, [0.20, 0.65, 0.55]),
        (0.80, 0.15, 0.26, [0.45, 0.35, 0.85]),
        (0.60, 0.55, 0.34, [0.25, 0.55, 0.85]),
        (0.10, 0.80, 0.28, [0.85, 0.45, 0.65]),
        (0.88, 0.85, 0.30, [0.30, 0.75, 0.45]),
    ];
    let s = r[2].min(r[3]);
    for (fx, fy, fr, c) in discs {
        let d = fr * s * 2.0;
        ui.fill([r[0] + fx * r[2] - d / 2.0, r[1] + fy * r[3] - d / 2.0, d, d], d / 2.0, c, if dark { 0.10 } else { 0.16 });
    }
}
