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
