// Marks on the page the passages that were saved to Notes. The engine runs this in the world "memrium" with the list of
// passages after it; the marks are CSS highlights, so the page's own tree is left as it is.
(function (passages) {
    if (!window.CSS || !CSS.highlights || typeof Highlight !== "function") return;
    const NAME = "memrium-note";
    const mine = (window.memriumQuotes = (window.memriumQuotes || 0) + 1);
    if (!document.getElementById("memrium-note-style")) {
        const style = document.createElement("style");
        style.id = "memrium-note-style";
        style.textContent = "::highlight(" + NAME + "){background-color:rgba(255,196,0,.42)}";
        (document.head || document.documentElement).appendChild(style);
    }

    // the page's text with its blanks taken out, and where each letter of it stands
    function read() {
        let text = "";
        const at = [];
        const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT, {
            acceptNode(n) {
                const p = n.parentElement;
                if (!p || /^(SCRIPT|STYLE|NOSCRIPT|TEXTAREA)$/.test(p.tagName)) return NodeFilter.FILTER_REJECT;
                return p.getClientRects().length ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT;
            },
        });
        for (let n = walker.nextNode(); n; n = walker.nextNode()) {
            const s = n.data;
            for (let i = 0; i < s.length; i++) {
                if (/\s/.test(s[i])) continue;
                // (a capital made by the style sheet is copied as one)
                text += s[i].toLowerCase()[0];
                at.push([n, i]);
            }
        }
        return [text, at];
    }

    function mark() {
        if (mine !== window.memriumQuotes || !document.body) return true;
        const [text, at] = read();
        const found = new Highlight();
        let all = true;
        for (const passage of passages) {
            const want = Array.from(passage.replace(/\s+/g, ""), (c) => c.toLowerCase()[0]).join("");
            if (want.length < 2) continue;
            const from = text.indexOf(want);
            if (from < 0) {
                all = false;
                continue;
            }
            const first = at[from], last = at[from + want.length - 1];
            const range = document.createRange();
            range.setStart(first[0], first[1]);
            range.setEnd(last[0], last[1] + 1);
            found.add(range);
        }
        CSS.highlights.set(NAME, found);
        return all;
    }

    // a page that fills itself in later is looked at again
    if (!mark()) {
        setTimeout(() => mark() || setTimeout(mark, 3000), 1200);
    }
})
