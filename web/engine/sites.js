// What the user turned on for a site, or asked of the page in front. The engine puts `("feature", argument)` after this
// function: at the start of every page of such a site, or once, for a button.
(function (feature, arg) {
  "use strict";

  // Listeners of the window's capture phase run before the page's own: stopped here, the page never hears of it.
  const swallow = (types, when) => types.forEach(type => window.addEventListener(type, e => {
    if (!when || when(e)) e.stopImmediatePropagation();
  }, true));
  const chord = keys => e => (e.ctrlKey || e.metaKey) && keys.includes((e.key || "").toLowerCase());

  const style = css => {
    const s = document.createElement("style");
    s.textContent = css;
    const put = () => (document.head || document.documentElement).appendChild(s);
    document.documentElement ? put() : document.addEventListener("DOMContentLoaded", put);
  };

  // every video, those inside shadow trees too
  const videos = root => {
    let found = [...root.querySelectorAll("video")];
    for (const e of root.querySelectorAll("*")) if (e.shadowRoot) found = found.concat(videos(e.shadowRoot));
    return found;
  };
  const largest = () => {
    const room = v => { const r = v.getBoundingClientRect(); return r.width * r.height + (v.paused ? 0 : 1); };
    return videos(document).sort((a, b) => room(b) - room(a))[0];
  };
  const drive = what => {
    const v = largest();
    if (!v) {
      // none here: the frames inside are asked (players of other sites)
      for (const f of document.querySelectorAll("iframe")) f.contentWindow && f.contentWindow.postMessage({ memriumVideo: what }, "*");
      return "";
    }
    if (what === "faster") v.playbackRate = Math.min(4, v.playbackRate + 0.25);
    else if (what === "slower") v.playbackRate = Math.max(0.25, v.playbackRate - 0.25);
    else if (what === "normal") v.playbackRate = 1;
    else if (what === "back") v.currentTime = Math.max(0, v.currentTime - 10);
    else if (what === "forward") v.currentTime += 10;
    else if (what === "controls") { v.controls = !v.controls; v.style.pointerEvents = "auto"; v.style.zIndex = "2147483646"; }
    else if (what === "toggle") v.paused ? v.play() : v.pause();
    return "";
  };

  // The screen and the window answer with the page's own size while `when()` is true, with the real ones otherwise.
  const screenIs = when => {
    const answer = (target, name, own) => {
      const real = Object.getOwnPropertyDescriptor(target, name);
      if (!real || !real.get) return;
      Object.defineProperty(target, name, { configurable: true, enumerable: real.enumerable, get() { return when() ? own() : real.get.call(this); } });
    };
    const wide = () => window.innerWidth, high = () => window.innerHeight;
    for (const [name, own] of [["width", wide], ["availWidth", wide], ["height", high], ["availHeight", high]]) answer(Screen.prototype, name, own);
    answer(window, "outerWidth", wide);
    answer(window, "outerHeight", high);
    for (const name of ["screenX", "screenY", "screenLeft", "screenTop"]) answer(window, name, () => 0);
    for (const name of ["availLeft", "availTop"]) answer(Screen.prototype, name, () => 0);
  };

  // What is marked on a page for an extension: colours by name, and the places painted with them
  const MARK_COLOURS = { yellow: "255,214,10", green: "52,199,89", blue: "10,132,255", pink: "255,55,95", orange: "255,159,10", purple: "175,82,222" };
  // The page's documents: its own and those of its frames of the same site (a frame of another site cannot be read, and is left alone)
  const documents = (root = document, out = []) => {
    out.push(root);
    for (const f of root.querySelectorAll("iframe, frame")) {
      try { if (f.contentDocument && f.contentDocument.body) documents(f.contentDocument, out); } catch (e) { /* another site's */ }
    }
    return out;
  };
  const unmark = () => {
    for (const d of documents()) {
      const w = d.defaultView;
      if (w.CSS && w.CSS.highlights) for (const name of Object.keys(MARK_COLOURS)) w.CSS.highlights.delete("memrium-mark-" + name);
      const st = d.getElementById("memrium-mark-style");
      if (st) st.remove();
      for (const m of [...d.querySelectorAll("mark[data-memrium-mark]")]) m.replaceWith(...m.childNodes);
    }
  };
  // The places of `marks` in one document: the ranges, by colour
  const places = (d, marks) => {
    const w = d.defaultView;
    // every visible letter of the document in reading order, and where it stands
    const letters = [], where = [];
    const walker = d.createTreeWalker(d.body, w.NodeFilter.SHOW_TEXT, {
      acceptNode(n) {
        const p = n.parentElement;
        if (!p || /^(SCRIPT|STYLE|NOSCRIPT|TEXTAREA)$/.test(p.tagName)) return w.NodeFilter.FILTER_REJECT;
        const st = w.getComputedStyle(p);
        return st.display === "none" || st.visibility === "hidden" ? w.NodeFilter.FILTER_REJECT : w.NodeFilter.FILTER_ACCEPT;
      }
    });
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      const t = n.nodeValue;
      for (let k = 0; k < t.length; k++) if (!/\s/.test(t[k])) { letters.push(t[k]); where.push([n, k]); }
    }
    const flat = letters.join("");
    const groups = {};
    for (const m of marks) {
      const need = String(m.text || "").replace(/\s+/g, "");
      if (!need || !MARK_COLOURS[m.colour]) continue;
      for (let from = 0, i; (i = flat.indexOf(need, from)) >= 0; from = i + need.length) {
        const r = d.createRange();
        r.setStart(where[i][0], where[i][1]);
        r.setEnd(where[i + need.length - 1][0], where[i + need.length - 1][1] + 1);
        (groups[m.colour] = groups[m.colour] || []).push(r);
      }
    }
    return groups;
  };
  const paint = (d, groups) => {
    const w = d.defaultView;
    if (w.CSS && w.CSS.highlights && w.Highlight) {
      let css = "";
      for (const [name, ranges] of Object.entries(groups)) {
        w.CSS.highlights.set("memrium-mark-" + name, new w.Highlight(...ranges));
        css += "::highlight(memrium-mark-" + name + ") { background-color: rgba(" + MARK_COLOURS[name] + ", .5); }";
      }
      const st = d.createElement("style");
      st.id = "memrium-mark-style";
      st.textContent = css;
      (d.head || d.documentElement).appendChild(st);
    } else {
      // no highlight API: the places inside one piece of text are wrapped
      for (const [name, ranges] of Object.entries(groups)) for (const r of ranges.reverse()) {
        if (r.startContainer !== r.endContainer) continue;
        const mark = d.createElement("mark");
        mark.dataset.memriumAi = "1";
        mark.style.cssText = "background-color: rgba(" + MARK_COLOURS[name] + ", .5); color: inherit;";
        r.surroundContents(mark);
      }
    }
  };

  switch (feature) {
    case "listen":
      window.addEventListener("message", e => { if (e.data && typeof e.data.memriumVideo === "string") drive(e.data.memriumVideo); });
      return "";

    case "video":
      return drive(arg);

    // picture in picture: the video (or else the largest frame, a player of another site) fills the little window
    case "fill": {
      const v = largest();
      const room = f => { const r = f.getBoundingClientRect(); return r.width * r.height; };
      const e = v || [...document.querySelectorAll("iframe")].filter(f => room(f) > 40000).sort((a, b) => room(b) - room(a))[0];
      if (!e) return "";
      e.requestFullscreen();
      const w = v && v.videoWidth || 16, h = v && v.videoHeight || 9;
      return (v && v.paused ? "0 " : "1 ") + w + " " + h;
    }

    // whether it plays, after being told to stop or go on
    case "toggle": {
      drive("toggle");
      const v = largest();
      return v && v.paused ? "0" : "1";
    }

    case "copy":
      swallow(["copy", "cut", "contextmenu", "selectstart", "dragstart"]);
      swallow(["mousedown", "mouseup"], e => e.button === 2);
      swallow(["keydown", "keyup", "keypress"], chord(["c", "x", "a"]));
      style("*, *::before, *::after { -webkit-user-select: text !important; user-select: text !important; }");
      return "";

    case "paste":
      swallow(["paste", "drop"]);
      swallow(["beforeinput"], e => e.inputType === "insertFromPaste" || e.inputType === "insertFromDrop");
      swallow(["keydown", "keyup", "keypress"], chord(["v"]));
      return "";

    case "awake": {
      const say = (name, value) => Object.defineProperty(Document.prototype, name, { configurable: true, get: () => value });
      say("hidden", false);
      say("webkitHidden", false);
      say("visibilityState", "visible");
      say("webkitVisibilityState", "visible");
      Document.prototype.hasFocus = () => true;
      swallow(["visibilitychange", "webkitvisibilitychange"]);
      // (a field losing the keyboard is the page's business; the window losing it is not)
      swallow(["blur", "focusout"], e => e.target === window || e.target === document);
      swallow(["mouseleave", "mouseout"], e => e.target === document || e.target === document.documentElement);
      return "";
    }

    case "nohold": {
      // a page may add to the history when the user does something, not on its own to keep "Back" on itself
      let touched = -1e9;
      ["pointerdown", "keydown"].forEach(t => window.addEventListener(t, () => { touched = performance.now(); }, true));
      const push = History.prototype.pushState;
      History.prototype.pushState = function (...a) {
        const own = performance.now() - touched > 5000;
        return (own ? History.prototype.replaceState : push).apply(this, a);
      };
      swallow(["beforeunload"]);
      return "";
    }

    // "full screen stays in tab": the page is told it has the whole screen while the window stays as it is. A page that
    // has it asks the screen and the window their size (to lay a player out): they answer with the page's own, as long
    // as something of it has the screen, and with the real ones otherwise.
    case "tabfull":
      screenIs(() => {
        try { if (document.fullscreenElement || document.webkitFullscreenElement) return true; } catch (e) { /* a frame */ }
        try { return !!(window.top.document.fullscreenElement || window.top.document.webkitFullscreenElement); } catch (e) { return false; }
      });
      return "";

    // "hide screen size": the screen is as big as the window, always, and the place of the window on it is the corner:
    // every person's browser says the same (what Firefox's "resist fingerprinting" does). The pointer's place on the
    // screen is told in the same terms, so the numbers agree with one another.
    case "hidescreen": {
      screenIs(() => true);
      for (const [name, client] of [["screenX", "clientX"], ["screenY", "clientY"]]) {
        const real = Object.getOwnPropertyDescriptor(MouseEvent.prototype, name);
        if (real && real.get) Object.defineProperty(MouseEvent.prototype, name, { configurable: true, enumerable: real.enumerable, get() { return this[client]; } });
      }
      return "";
    }

    // the text of the page and of its frames of the same site, for Claude to read beside the picture
    case "pagetext": {
      const t = documents().map(d => (d.body && d.body.innerText) || "").filter(x => x.trim()).join("\n\n");
      return t.length > 120000 ? t.slice(0, 120000) : t;
    }

    case "unmark":
      unmark();
      return "";

    // `arg`: [{colour, text}]: the places where the text stands (whitespace aside) are painted, in the frames too; the first is
    // shown. Answers how many places there were.
    case "mark": {
      unmark();
      let total = 0, first = null;
      for (const d of documents()) {
        if (total >= 400) break;
        const groups = places(d, Array.isArray(arg) ? arg : []);
        for (const name of Object.keys(groups)) groups[name] = groups[name].slice(0, 400 - total), total += groups[name].length;
        paint(d, groups);
        first = first || Object.values(groups).flat().map(r => r.startContainer.parentElement).find(e => e);
      }
      if (first) first.scrollIntoView({ block: "center", behavior: "smooth" });
      return String(total);
    }

    case "dark": {
      const shade = e => {
        const m = e && getComputedStyle(e).backgroundColor.match(/[\d.]+/g);
        return m && (m.length < 4 || +m[3] > 0.5) ? 0.299 * m[0] + 0.587 * m[1] + 0.114 * m[2] : null;
      };
      // a page that is dark already is left as it is (one with no colour of its own is white)
      if ((shade(document.body) ?? shade(document.documentElement) ?? 255) < 110) return "";
      const back = "filter: invert(1) hue-rotate(180deg) !important;";
      style("html { " + back + " background: #fff !important; }" +
        "img, video, canvas, iframe, embed, object, svg image, [style*='background-image'] { " + back + " }" +
        "video:fullscreen, :fullscreen video { filter: none !important; }");
      return "";
    }

    // `arg`: [background, ink, accent] of the desktop's theme, each [r, g, b]. The page's own colours are written over
    // with them: light and dark become the theme's ground and ink by how far they stood from each other, pictures are
    // left as they are. Run again (another palette) it repaints.
    case "theme": {
      if (window.memriumTheme) { window.memriumTheme(arg); return ""; }
      let [ground, ink, accent] = arg;
      const root = document.documentElement;
      if (!root) return "";
      const sheet = document.createElement("style");
      (document.head || root).appendChild(sheet);
      const still = document.createElement("style");
      still.textContent = "*, *::before, *::after { transition: none !important; }";

      const pen = document.createElement("canvas").getContext("2d", { willReadFrequently: true });
      const known = new Map();
      // any colour the engine can paint, as [r, g, b, a]
      const read = text => {
        let c = known.get(text);
        if (!c) {
          pen.clearRect(0, 0, 1, 1);
          pen.fillStyle = "#000";
          pen.fillStyle = text;
          pen.fillRect(0, 0, 1, 1);
          const d = pen.getImageData(0, 0, 1, 1).data;
          known.set(text, c = [d[0], d[1], d[2], d[3] / 255]);
        }
        return c;
      };
      const luma = c => (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]) / 255;
      const colourful = c => Math.max(c[0], c[1], c[2]) - Math.min(c[0], c[1], c[2]) > 60;
      const mix = (a, b, t) => [0, 1, 2].map(i => Math.round(a[i] + (b[i] - a[i]) * t));
      const css = (c, a) => "rgba(" + c[0] + "," + c[1] + "," + c[2] + "," + a + ")";

      // the lightness of the page's own ground: every ground is told from it, every letter from the ground under it
      let page = 1;
      const grounds = new WeakMap();
      const under = e => {
        for (; e; e = e.parentElement || (e.getRootNode() || {}).host) {
          const g = grounds.get(e);
          if (g !== undefined) return g;
        }
        return page;
      };

      const rules = new Map();
      const rule = body => {
        let n = rules.get(body);
        if (n === undefined) {
          rules.set(body, n = rules.size);
          sheet.sheet.insertRule('[data-memrium-theme="' + n + '"] {' + body + "}", sheet.sheet.cssRules.length);
        }
        return String(n);
      };
      const SKIP = new Set(["IMG", "VIDEO", "CANVAS", "IFRAME", "EMBED", "OBJECT", "STYLE", "SCRIPT", "META", "LINK", "HEAD", "TITLE", "BR"]);

      // the page's own colours of `e`, turned into the theme's (read while our sheet is off)
      const dress = e => {
        if (SKIP.has(e.tagName) || e.tagName.startsWith("MEMRIUM-")) return null;
        const s = getComputedStyle(e);
        let body = "";
        const back = read(s.backgroundColor);
        if (back[3] > 0.05) {
          const l = luma(back);
          // a coloured thing (a button, a badge) keeps its colour, a little closer to the ground
          const to = colourful(back) ? mix(back, ground, 0.2) : mix(ground, ink, Math.min(0.3, Math.abs(l - page) * 0.3));
          body += "background-color:" + css(to, back[3]) + " !important;";
          // (what is written on a coloured thing was chosen for that colour: -1)
          if (back[3] > 0.5) grounds.set(e, colourful(back) ? -1 : l);
        }
        // (a painted fade would stay light under light letters)
        if (s.backgroundImage.includes("gradient(") && !s.backgroundImage.includes("url(")) body += "background-image:none !important;";
        const low = under(e);
        const text = read(s.color);
        const far = Math.abs(luma(text) - low);
        const to = low < 0 ? text
          : e.closest("a[href]") ? accent
          : colourful(text) ? mix(text, ink, 0.35)
          : mix(ground, ink, Math.min(1, Math.max(0.45, 0.2 + far)));
        body += "color:" + css(to, text[3]) + " !important;";
        for (const side of ["Top", "Right", "Bottom", "Left"]) {
          if (parseFloat(s["border" + side + "Width"]) === 0) continue;
          const c = read(s["border" + side + "Color"]);
          if (c[3] > 0.05) body += "border-" + side.toLowerCase() + "-color:" + css(colourful(c) ? c : mix(ground, ink, 0.22), c[3]) + " !important;";
        }
        return body;
      };

      const paint = list => {
        sheet.disabled = true;
        (document.head || root).appendChild(still);
        const found = [];
        for (const e of list) {
          if (!e.isConnected) continue;
          const body = dress(e);
          if (body !== null) found.push([e, body]);
        }
        sheet.disabled = false;
        for (const [e, body] of found) e.setAttribute("data-memrium-theme", rule(body));
        // (a repaint of the same frame: nothing is seen of the page's own colours)
        getComputedStyle(root).color;
        still.remove();
      };

      const whole = () => {
        sheet.disabled = true;
        const of = e => e && read(getComputedStyle(e).backgroundColor);
        const own = [of(document.body), of(root)].find(c => c && c[3] > 0.5);
        page = own ? luma(own) : 1;
        sheet.disabled = false;
        rules.clear();
        while (sheet.sheet.cssRules.length) sheet.sheet.deleteRule(0);
        const dark = luma(ground) < 0.5;
        sheet.sheet.insertRule("html { background-color:" + css(ground, 1) + " !important; color-scheme:" + (dark ? "dark" : "light") + " !important; }", 0);
        sheet.sheet.insertRule("a:hover, button:hover, [role=button]:hover, [role=menuitem]:hover { filter: brightness(" + (dark ? 1.25 : 0.92) + "); }", 1);
        paint([root, ...root.querySelectorAll("*")]);
      };

      let waiting = new Set(), timer = 0;
      const later = (e, deep) => {
        if (e.nodeType !== 1 || e === sheet || e === still) return;
        waiting.add(e);
        if (deep) for (const c of e.querySelectorAll("*")) waiting.add(c);
        timer = timer || setTimeout(() => {
          const now = waiting;
          waiting = new Set();
          timer = 0;
          paint(now);
        }, 120);
      };
      new MutationObserver(changes => {
        for (const c of changes) {
          if (c.type === "attributes") later(c.target, c.target === root || c.target === document.body);
          else for (const n of c.addedNodes) later(n, true);
        }
      }).observe(root, { subtree: true, childList: true, attributes: true, attributeFilter: ["class", "style"] });

      window.memriumTheme = palette => { [ground, ink, accent] = palette; whole(); };
      whole();
      // sheets that come late change what was read
      if (document.readyState !== "complete") window.addEventListener("load", whole, { once: true });
      return "";
    }

    case "unclutter": {
      const all = (document.body && document.body.innerText || "").length;
      for (const e of document.querySelectorAll("body *")) {
        if (e.localName === "memrium-selection") continue;
        const at = getComputedStyle(e).position;
        // (a fixed thing holding most of the text is the page itself)
        if (at === "fixed" && (e.innerText || "").length <= all / 2) e.remove();
        else if (at === "sticky") e.style.setProperty("position", "static", "important");
      }
      for (const e of [document.documentElement, document.body]) {
        if (!e) continue;
        e.style.setProperty("overflow", "auto", "important");
        if (getComputedStyle(e).position === "fixed") e.style.setProperty("position", "static", "important");
      }
      document.querySelectorAll("[inert]").forEach(e => e.removeAttribute("inert"));
      return "";
    }

    case "place": {
      const [lat, lon, zone] = arg;
      const where = () => ({ coords: { latitude: lat, longitude: lon, accuracy: 25, altitude: null, altitudeAccuracy: null, heading: null, speed: null }, timestamp: Date.now() });
      if (navigator.geolocation) {
        Geolocation.prototype.getCurrentPosition = ok => { setTimeout(() => ok(where()), 120); };
        Geolocation.prototype.watchPosition = ok => { setTimeout(() => ok(where()), 120); return 1; };
        Geolocation.prototype.clearWatch = () => {};
      }
      const Format = Intl.DateTimeFormat;
      const there = options => Object.assign({ timeZone: zone }, options);
      const Zoned = function (locales, options) { return new Format(locales, there(options)); };
      Zoned.prototype = Format.prototype;
      Zoned.supportedLocalesOf = Format.supportedLocalesOf;
      Intl.DateTimeFormat = Zoned;
      const P = Date.prototype;
      const clock = new Format("en-US", { timeZone: zone, hourCycle: "h23", year: "numeric", month: "numeric", day: "numeric", hour: "numeric", minute: "numeric", second: "numeric" });
      const offset = d => {
        const n = {};
        for (const p of clock.formatToParts(d)) n[p.type] = +p.value;
        return Math.round((d.getTime() - Date.UTC(n.year, n.month - 1, n.day, n.hour, n.minute, n.second, d.getUTCMilliseconds())) / 60000);
      };
      const moved = d => new Date(d.getTime() - offset(d) * 60000);
      P.getTimezoneOffset = function () { return isNaN(this) ? NaN : offset(this); };
      for (const name of ["FullYear", "Month", "Date", "Day", "Hours", "Minutes"]) {
        const utc = P["getUTC" + name];
        P["get" + name] = function () { return isNaN(this) ? NaN : utc.call(moved(this)); };
      }
      const two = n => String(n).padStart(2, "0");
      P.toDateString = function () { return isNaN(this) ? "Invalid Date" : moved(this).toUTCString().replace(/^(\w+), (\d+) (\w+) (\d+).*/, "$1 $3 $2 $4"); };
      P.toTimeString = function () {
        if (isNaN(this)) return "Invalid Date";
        const off = -offset(this), a = Math.abs(off);
        return moved(this).toISOString().slice(11, 19) + " GMT" + (off < 0 ? "-" : "+") + two(Math.floor(a / 60)) + two(a % 60);
      };
      P.toString = function () { return isNaN(this) ? "Invalid Date" : this.toDateString() + " " + this.toTimeString(); };
      for (const name of ["toLocaleString", "toLocaleDateString", "toLocaleTimeString"]) {
        const usual = P[name];
        P[name] = function (locales, options) { return usual.call(this, locales, there(options)); };
      }
      return "";
    }
  }
  return "";
})
