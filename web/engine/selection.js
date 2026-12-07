/* The selection of a page as Memrium draws it: rounded, in the desktop's accent. CSS cannot round `::selection`, so the
   marks are drawn in a layer of their own over the text and the page's own are hidden meanwhile. Text fields keep
   theirs (their letters cannot be measured from outside); the colours are set in the engine's style sheet. */
(() => {
    /* AROUND: how much of a window above and below is marked too, so that a scroll finds its marks there */
    const MOST = 3000, FARTHEST = 60000, AROUND = 0.5, ON = "data-memrium-selection";
    const ROUND = 6, SHARP = 3, SVG = "http://www.w3.org/2000/svg";
    /* one layer for dark letters, one for light ones */
    let layers = [null, null], waiting = false;
    /* what is drawn now: a change to the page can itself be told as a change of the selection, so that drawing the same
       again would never end (the marks flickered) */
    let drawn = "";
    /* the shape on screen of each layer, and where it is going: it flows there rather than jumps */
    let shapes = [[], []], going = [null, null], flowing = false, before = 0, jump = false;
    const SOON = 18, FIRST = 0.6, EDGES = ["left", "top", "right", "bottom"];

    function clear() {
        if (!drawn) return;
        drawn = "";
        shapes = [[], []];
        going = [null, null];
        layers.forEach((l) => l && l.remove());
        layers = [null, null];
        document.documentElement && document.documentElement.removeAttribute(ON);
    }

    /* what of the window the text under `element` can be seen through */
    function seen(element, cache) {
        if (!element) return { left: 0, top: -AROUND * innerHeight, right: innerWidth, bottom: (1 + AROUND) * innerHeight };
        let box = cache.get(element);
        if (box) return box;
        box = seen(element.parentElement, cache);
        const style = getComputedStyle(element);
        if (element !== document.body && element !== document.documentElement && (style.overflowX !== "visible" || style.overflowY !== "visible")) {
            const r = element.getBoundingClientRect();
            box = { left: Math.max(box.left, r.left), top: Math.max(box.top, r.top), right: Math.min(box.right, r.right), bottom: Math.min(box.bottom, r.bottom) };
        }
        cache.set(element, box);
        return box;
    }

    /* the lines of the selected text that can be seen; null when there is too much to measure */
    function lines(range) {
        const root = range.commonAncestorContainer;
        const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
        const found = [], cache = new Map(), near = new Map(), part = document.createRange();
        let node = root.nodeType === Node.TEXT_NODE ? root : walker.nextNode(), count = 0, walked = 0;
        for (; node; node = walker.nextNode()) {
            if (++walked > FARTHEST) return null;
            if (!range.intersectsNode(node) || !node.parentElement) continue;
            /* what is far from the window needs no marks, however long the selection */
            let close = near.get(node.parentElement);
            if (close === undefined) {
                const r = node.parentElement.getBoundingClientRect();
                close = (r.bottom > -AROUND * innerHeight && r.top < (1 + AROUND) * innerHeight) || (r.width === 0 && r.height === 0);
                near.set(node.parentElement, close);
            }
            if (!close) continue;
            if (++count > MOST) return null;
            part.selectNodeContents(node);
            if (node === range.startContainer) part.setStart(node, range.startOffset);
            if (node === range.endContainer) part.setEnd(node, range.endOffset);
            if (part.collapsed || !node.data.trim()) continue;
            const style = getComputedStyle(node.parentElement);
            if (style.visibility === "hidden" || style.userSelect === "none" || style.webkitUserSelect === "none") continue;
            const box = seen(node.parentElement, cache);
            const pieces = part.getClientRects();
            for (let i = 0; i < pieces.length; i++) {
                const r = pieces[i];
                /* where the selection itself begins and ends, the mark ends with the letter, with no room around it:
                   it must be plain which letters are taken */
                const first = i === 0 && node === range.startContainer, final = i === pieces.length - 1 && node === range.endContainer;
                const left = Math.max(r.left - (first ? 0 : 3), box.left), right = Math.min(r.right + (final ? 0 : 3), box.right);
                const top = Math.max(r.top - 2, box.top), bottom = Math.min(r.bottom + 2, box.bottom);
                if (r.width < 1 || right <= left || bottom <= top) continue;
                const c = (style.color.match(/[\d.]+/g) || [0, 0, 0]).map(Number);
                const light = 0.3 * c[0] + 0.6 * c[1] + 0.1 * c[2] > 140;
                const last = found[found.length - 1];
                const same = last && last.light === light && Math.min(bottom, last.bottom) - Math.max(top, last.top) > 0.5 * Math.min(bottom - top, last.bottom - last.top);
                if (same && left <= last.right + 6 && right >= last.left - 6) {
                    if (left < last.left) [last.left, last.first] = [left, first];
                    if (right > last.right) [last.right, last.final] = [right, final];
                    last.top = Math.min(last.top, top);
                    last.bottom = Math.max(last.bottom, bottom);
                } else {
                    found.push({ left, top, right, bottom, light, first, final });
                }
            }
        }
        return found;
    }

    function draw() {
        waiting = false;
        const selection = getSelection();
        if (!selection || selection.isCollapsed || !selection.rangeCount || !document.documentElement || mode() === "off") return clear();
        const found = lines(selection.getRangeAt(0));
        if (!found || !found.length) return clear();
        /* the layer lies in the page, so that it scrolls with the text without waiting for us: its marks are placed from
           where the page begins */
        const root = document.documentElement;
        const origin = getComputedStyle(root).position === "static" ? { left: -scrollX, top: -scrollY } : root.getBoundingClientRect();
        for (const r of found) {
            r.left -= origin.left;
            r.right -= origin.left;
            r.top -= origin.top;
            r.bottom -= origin.top;
        }
        const now = found.map((r) => [r.left, r.top, r.right, r.bottom].map(Math.round).join() + (r.light ? "l" : "")).join(";");
        const whole = layers.every((l) => !l || l.isConnected);
        if (now === drawn && whole) {
            jump = false;
            return;
        }
        drawn = now;
        /* dark letters are darkened under, light ones lightened under: they stay readable either way */
        [false, true].forEach((light, at) => {
            const marks = found.filter((r) => r.light === light);
            let layer = layers[at];
            if (!marks.length) {
                if (layer) layer.remove();
                layers[at] = null;
                shapes[at] = [];
                going[at] = null;
                return;
            }
            if (!layer || !layer.isConnected) {
                layer = layers[at] = document.createElement("memrium-selection");
                layer.toggleAttribute("data-light", light);
                /* before the body: as the last thing of the document it caught a pointer between paragraphs, and the
                   selection leapt to the end of the page */
                document.documentElement.insertBefore(layer, document.body);
            }
            /* one shape: what blocks lie over one another do not darken each other */
            let svg = layer.firstElementChild;
            if (!svg) {
                svg = layer.appendChild(document.createElementNS(SVG, "svg"));
                svg.appendChild(document.createElementNS(SVG, "path"));
            }
            turn(at, blocks(marks));
        });
        jump = false;
        if (!document.documentElement.hasAttribute(ON)) document.documentElement.setAttribute(ON, "");
    }

    function paint(at) {
        const path = layers[at] && layers[at].querySelector("path");
        if (path) path.setAttribute("d", shapes[at].map(outline).join(""));
    }

    /* what the browser's settings say, through the style sheet: "off", "still" or nothing */
    function mode() {
        return getComputedStyle(document.documentElement).getPropertyValue("--memrium-selection").trim();
    }

    /* the shape of one layer is now to be `next` */
    function turn(at, next) {
        if (jump || mode() === "still" || matchMedia("(prefers-reduced-motion: reduce)").matches) {
            shapes[at] = next;
            going[at] = null;
            return paint(at);
        }
        const old = shapes[at].map((b) => b.filter((r) => r.bottom - r.top > 0.5)).filter((b) => b.length);
        const taken = new Set(), from = [], to = [];
        for (const block of next) {
            let pair = null;
            for (let i = 0; i < old.length && !pair; i++) {
                if (taken.has(i)) continue;
                pair = rowsOf(old[i], block);
                if (pair) taken.add(i);
            }
            /* a block that was not there appears at once */
            from.push(pair ? pair[0] : block.map((r) => ({ ...r })));
            to.push(pair ? pair[1] : block);
        }
        shapes[at] = from;
        going[at] = { to, next };
        /* the first step is part of this very frame: shown as it was, the shape would be a frame late */
        const more = step(at, FIRST);
        paint(at);
        if (more && !flowing) {
            flowing = true;
            before = 0;
            requestAnimationFrame(flow);
        }
    }

    /* The rows of a block before and after, made as many on both sides: a row that comes grows out of the line between
       its neighbours, one that goes shrinks into it. Null when the two have no row in common. */
    function rowsOf(old, next) {
        const same = (a, b) => Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top) > 0.5 * Math.min(a.bottom - a.top, b.bottom - b.top) && Math.min(a.right, b.right) > Math.max(a.left, b.left) - 24;
        const match = [];
        for (let j = 0, i = 0; j < next.length; j++) {
            for (let k = i; k < old.length; k++) {
                if (same(old[k], next[j])) {
                    match[j] = k;
                    i = k + 1;
                    break;
                }
            }
        }
        if (!match.some((m) => m !== undefined)) return null;
        const from = [], to = [], flat = (r, y) => ({ ...r, top: y, bottom: y });
        for (let i = 0, j = 0; i < old.length || j < next.length; ) {
            if (j < next.length && match[j] === i) {
                /* (the flags of the new row: they say how round its corners are) */
                from.push({ ...next[j], left: old[i].left, top: old[i].top, right: old[i].right, bottom: old[i].bottom });
                to.push(next[j]);
                i++;
                j++;
            } else if (i < old.length && (j >= next.length || match[j] !== undefined || old[i].top <= next[j].top)) {
                from.push({ ...old[i] });
                const into = flat(old[i], j < next.length ? next[j].top : next[next.length - 1].bottom);
                /* the edge it shrinks into takes it along sideways too, so that no notch opens between them */
                if (j >= next.length) into.right = next[next.length - 1].right;
                else if (j === 0) into.left = next[0].left;
                to.push(into);
                i++;
            } else {
                const out = flat(next[j], i < old.length ? old[i].top : old[old.length - 1].bottom);
                if (i >= old.length) out.right = old[old.length - 1].right;
                else if (i === 0) out.left = old[0].left;
                from.push(out);
                to.push(next[j]);
                j++;
            }
        }
        return [from, to];
    }

    /* a layer's shape goes `part` of the way left; false once it is there */
    function step(at, part) {
        const goal = going[at];
        let far = 0;
        shapes[at].forEach((block, b) => block.forEach((row, i) => {
            for (const e of EDGES) {
                const left = goal.to[b][i][e] - row[e];
                row[e] += left * part;
                far = Math.max(far, Math.abs(left * (1 - part)));
            }
        }));
        if (far >= 0.5) return true;
        shapes[at] = goal.next;
        going[at] = null;
        return false;
    }

    function flow(time) {
        /* the same speed whatever the screen's */
        const part = 1 - Math.exp(-(before ? Math.min(time - before, 50) : 16) / SOON);
        before = time;
        flowing = false;
        [0, 1].forEach((at) => {
            if (!going[at]) return;
            flowing = step(at, part) || flowing;
            paint(at);
        });
        if (flowing) requestAnimationFrame(flow);
    }

    /* The marks of the text as blocks of rows that touch: rows of one column, one under another (an empty line or the gap
       of two paragraphs between them included). */
    function blocks(marks) {
        const rows = [];
        for (const m of marks.slice().sort((a, b) => a.top - b.top || a.left - b.left)) {
            const row = rows.find((r) => Math.min(m.bottom, r.bottom) - Math.max(m.top, r.top) > 0.5 * Math.min(m.bottom - m.top, r.bottom - r.top) && m.left <= r.right + 24 && m.right >= r.left - 24);
            if (row) {
                if (m.left < row.left) [row.left, row.first] = [m.left, m.first];
                if (m.right > row.right) [row.right, row.final] = [m.right, m.final];
                row.top = Math.min(row.top, m.top);
                row.bottom = Math.max(row.bottom, m.bottom);
            } else {
                rows.push({ left: m.left, top: m.top, right: m.right, bottom: m.bottom, first: m.first, final: m.final });
            }
        }
        const out = [];
        for (const row of rows.sort((a, b) => a.top - b.top || a.left - b.left)) {
            const block = out.find((b) => {
                const last = b[b.length - 1];
                return row.top > last.top + 4 && row.top - last.bottom <= Math.min(row.bottom - row.top, last.bottom - last.top) && Math.min(row.right, last.right) - Math.max(row.left, last.left) > 4;
            });
            if (!block) {
                out.push([row]);
                continue;
            }
            const last = block[block.length - 1];
            last.bottom = row.top = (last.bottom + row.top) / 2;
            block.push(row);
        }
        /* a selection that goes on past a line takes it to the edge of its column: ends that follow every line's length
           make a ragged shape. Only where the selection itself begins and ends does the mark stop at the letter. */
        for (const b of out) {
            const left = Math.min(...b.map((r) => r.left)), right = Math.max(...b.map((r) => r.right));
            b.forEach((r, i) => {
                if (i > 0 && !r.first) r.left = left;
                if (i < b.length - 1 && !r.final) r.right = right;
                /* a last line, or a first, that nearly reaches the edge is taken there too (a step of a few pixels looks
                   like a flaw) */
                if (!r.first && r.left - left < 2 * ROUND) r.left = left;
                if (!r.final && right - r.right < 2 * ROUND) r.right = right;
            });
        }
        return out;
    }

    /* the outline of one block, every corner round, those that turn inwards too */
    function outline(block) {
        let points = [];
        for (const r of block) points.push([r.right, r.top, r.final], [r.right, r.bottom, r.final]);
        for (const r of block.slice().reverse()) points.push([r.left, r.bottom, r.first], [r.left, r.top, r.first]);
        /* a point in the middle of a straight edge, or twice the same, is no corner */
        const near = (a, b) => Math.abs(a - b) < 0.5;
        for (let i = 0; points.length > 4 && i < points.length; ) {
            const a = points[(i + points.length - 1) % points.length], p = points[i], b = points[(i + 1) % points.length];
            if ((near(a[0], p[0]) && near(p[0], b[0])) || (near(a[1], p[1]) && near(p[1], b[1])) || (near(a[0], p[0]) && near(a[1], p[1]))) {
                points.splice(i, 1);
                i = Math.max(i - 1, 0);
            } else {
                i++;
            }
        }
        const toward = (p, q, d) => {
            const length = Math.hypot(q[0] - p[0], q[1] - p[1]) || 1;
            return [p[0] + ((q[0] - p[0]) / length) * d, p[1] + ((q[1] - p[1]) / length) * d];
        };
        const at = (p) => p[0].toFixed(1) + " " + p[1].toFixed(1);
        let path = "";
        points.forEach((p, i) => {
            const a = points[(i + points.length - 1) % points.length], b = points[(i + 1) % points.length];
            const r = Math.min(p[2] ? SHARP : ROUND, Math.hypot(p[0] - a[0], p[1] - a[1]) / 2, Math.hypot(p[0] - b[0], p[1] - b[1]) / 2);
            path += (i ? "L" : "M") + at(toward(p, a, r)) + "Q" + at(p) + " " + at(toward(p, b, r));
        });
        return path + "Z";
    }

    /* Dragging through the gap between two paragraphs, WebKit for a moment ends the selection at a whole box instead of
       in a text, and it leaps over what is beside (a table, the rest of the page). While the button is held, such an end
       is put back where it last was in a text; Chromium stays there too. */
    let held = false, good = null;

    function steady() {
        const s = getSelection();
        if (!held || !s || !s.focusNode) return;
        if (s.focusNode.nodeType === Node.TEXT_NODE) {
            good = [s.focusNode, s.focusOffset];
        } else if (good && good[0].isConnected && s.anchorNode && !s.isCollapsed) {
            s.setBaseAndExtent(s.anchorNode, s.anchorOffset, good[0], Math.min(good[1], good[0].length));
        }
    }

    addEventListener("mousedown", (e) => { held = e.button === 0 && e.detail < 2; good = null; }, true);
    addEventListener("mouseup", () => { held = false; }, true);
    addEventListener("blur", () => { held = false; });

    function later() {
        if (!waiting) {
            waiting = true;
            requestAnimationFrame(draw);
        }
    }

    /* drawn at once: waiting for the next frame would show the marks one frame behind */
    document.addEventListener("selectionchange", () => { steady(); draw(); });
    /* text in a box of its own moved, or other lines came near: the marks follow at once */
    const moved = () => {
        if (drawn) {
            jump = true;
            later();
        }
    };
    addEventListener("scroll", moved, { capture: true, passive: true });
    addEventListener("resize", moved, { passive: true });
})();
