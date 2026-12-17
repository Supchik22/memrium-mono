package ua.memrium.mobile;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.DownloadManager;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.drawable.GradientDrawable;
import android.net.Uri;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.os.Message;
import android.provider.MediaStore;
import android.provider.Settings;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.util.Base64;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowInsetsController;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.webkit.CookieManager;
import android.webkit.GeolocationPermissions;
import android.webkit.MimeTypeMap;
import android.webkit.PermissionRequest;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.ServiceWorkerClient;
import android.webkit.ServiceWorkerController;
import android.webkit.URLUtil;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebStorage;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;
import java.io.OutputStream;
import java.net.URLDecoder;
import java.text.DateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * Memrium Web on the phone: pages in Android's WebView, and around them what the desktop browser has: the address
 * field with suggestions, tabs, bookmarks, history, a new-tab page, settings, the shield, and the sync with the paired
 * computer. The data and its merging are in the native library (Web, web/core).
 */
public class BrowserActivity extends Activity {
    private static final int FILES = 1;
    /** WebViews kept alive at once. */
    private static final int ALIVE = 5;
    private static final long LOOK_EVERY = 2000;

    /** Whether the browser is on the screen: a page sent by the computer then needs no notification. */
    static volatile boolean visible;

    private final Handler handler = new Handler(Looper.getMainLooper());
    private final ExecutorService disk = Executors.newSingleThreadExecutor();
    private final List<BrowserTab> tabs = new ArrayList<>();
    private int current;
    private long clock;

    private Look look;
    private Prefs prefs;

    private FrameLayout root;
    private FrameLayout content;
    private FrameLayout over;
    private LinearLayout suggestions;
    private View progress;
    private LinearLayout findBar;
    private EditText findField;
    private TextView findCount;
    private EditText address;
    private ImageView shieldButton, reloadButton, backButton, forwardButton;
    private LinearLayout buttons;
    private TextView tabCount;
    /** how much of the pages' foot lies under the panel of glass (0 without glass) */
    private int room;
    /** the address field's text is being set by us */
    private boolean setting;

    private final List<Sheet> sheets = new ArrayList<>();
    private View video;
    private WebChromeClient.CustomViewCallback videoDone;
    private ValueCallback<Uri[]> choosing;
    private int ticks;

    private final Runnable keep = this::keepSession;
    private final Runnable tick = new Runnable() {
        @Override
        public void run() {
            takeArrived(false);
            if (++ticks % 5 == 0) disk.execute(() -> Web.tell(BrowserActivity.this, "flush"));
            handler.postDelayed(this, LOOK_EVERY);
        }
    };

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        prefs = new Prefs(this);
        Shield.settings(prefs);
        build();
        // pages' own workers ask for things too
        ServiceWorkerController.getInstance().setServiceWorkerClient(new ServiceWorkerClient() {
            @Override
            public WebResourceResponse shouldInterceptRequest(WebResourceRequest request) {
                String from = request.getRequestHeaders().get("Referer");
                return Shield.intercept(from, request);
            }
        });
        if (prefs.block()) Shield.refresh(this, false, this::refreshSheet);
        restoreTabs();
        String asked = saved == null ? asked(getIntent()) : null;
        if (asked != null) {
            open(asked, true, true);
        } else if (tabs.isEmpty()) {
            open(start(), true, false);
        } else {
            show(current);
        }
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        String url = asked(intent);
        if (url != null) {
            closeSheets();
            open(url, true, true);
        }
    }

    /** What another program asks to have opened: a web page or words to look for, never a file or a script. */
    private String asked(Intent intent) {
        if (intent == null || (intent.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) return null;
        if (Intent.ACTION_VIEW.equals(intent.getAction())) {
            Uri u = intent.getData();
            if (u == null) return null;
            String s = u.getScheme();
            return "http".equalsIgnoreCase(s) || "https".equalsIgnoreCase(s) ? u.toString() : null;
        }
        if (Intent.ACTION_SEND.equals(intent.getAction())) {
            CharSequence text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT);
            if (text == null) return null;
            for (String word : text.toString().split("\\s+")) {
                if (word.startsWith("https://") || word.startsWith("http://")) return word;
            }
            return resolve(text.toString());
        }
        return null;
    }

    private String resolve(String typed) {
        return Web.string(this, "address", "typed", typed, "search", prefs.search());
    }

    private String start() {
        return prefs.home().isEmpty() ? BrowserTab.NEW : prefs.home();
    }

    // ---- the window ----

    private void build() {
        look = new Look(this);
        Window w = getWindow();
        w.setStatusBarColor(look.bar);
        boolean glass = prefs.glass() && Glass.possible();
        room = 0;
        w.setNavigationBarColor(glass ? look.page : look.bar);
        WindowInsetsController bars = w.getDecorView().getWindowInsetsController();
        if (bars != null) {
            int light = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
            bars.setSystemBarsAppearance(look.dark ? 0 : light, light);
        }
        root = new FrameLayout(this);
        root.setBackgroundColor(look.bar);
        // what takes the focus when the address field lets go of it
        root.setFocusableInTouchMode(true);
        LinearLayout column = look.column();
        content = glass ? new Glass.Source(this) : new FrameLayout(this);
        content.setBackgroundColor(look.page);
        FrameLayout middle = new FrameLayout(this);
        middle.addView(content);
        suggestions = look.column();
        suggestions.setBackground(look.shape(look.bar, 18));
        suggestions.setVisibility(View.GONE);
        suggestions.setClickable(true);
        FrameLayout.LayoutParams low = new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM);
        low.setMargins(look.dp(8), 0, look.dp(8), look.dp(4));
        middle.addView(suggestions, low);
        // with glass the pages take the whole window, and what is below lies over them
        if (glass) root.addView(middle);
        else column.addView(middle, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));
        LinearLayout foot = glass ? look.column() : column;

        progress = new View(this);
        progress.setBackgroundColor(look.accent);
        progress.setPivotX(0);
        foot.addView(progress, ViewGroup.LayoutParams.MATCH_PARENT, look.dp(2));

        findBar = look.row();
        findBar.setPadding(look.dp(8), look.dp(4), look.dp(8), 0);
        findBar.setVisibility(View.GONE);
        findField = field("Find in page");
        findField.addTextChangedListener(new Typed(s -> {
            WebView web = web();
            if (web != null) web.findAllAsync(s);
        }));
        findBar.addView(findField, new LinearLayout.LayoutParams(0, look.dp(40), 1));
        findCount = look.text("", 12.5f, look.dim);
        findCount.setPadding(look.dp(8), 0, look.dp(4), 0);
        findBar.addView(findCount);
        findBar.addView(look.button("up", "Previous match", v -> findNext(false)), look.dp(40), look.dp(40));
        findBar.addView(look.button("down", "Next match", v -> findNext(true)), look.dp(40), look.dp(40));
        findBar.addView(look.button("close", "Close the search", v -> closeFind()), look.dp(40), look.dp(40));
        if (glass) findBar.setBackgroundColor(look.bar);
        foot.addView(findBar);

        LinearLayout panel = look.column();
        panel.setPadding(look.dp(10), look.dp(6), look.dp(10), look.dp(4));
        LinearLayout pill = look.row();
        GradientDrawable shape = look.shape(glass ? (look.field & 0x00FFFFFF) | 0x59000000 : look.field, 24);
        shape.setStroke(look.dp(1), look.line);
        pill.setBackground(shape);
        shieldButton = look.button("shield", "Shield", v -> shieldMenu());
        pill.addView(shieldButton, look.dp(44), look.dp(44));
        address = field("Search or type an address");
        address.setBackground(null);
        address.setPadding(0, 0, 0, 0);
        address.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        address.setImeOptions(EditorInfo.IME_ACTION_GO | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        address.setSelectAllOnFocus(true);
        address.setOnFocusChangeListener((v, on) -> editing(on));
        address.addTextChangedListener(new Typed(s -> {
            if (!setting && address.hasFocus()) suggest(s);
        }));
        address.setOnEditorActionListener((v, action, event) -> {
            String url = resolve(address.getText().toString());
            if (url != null) {
                stopEditing();
                go(url);
            }
            return true;
        });
        pill.addView(address, new LinearLayout.LayoutParams(0, look.dp(44), 1));
        reloadButton = look.button("reload", "Reload", v -> {
            if (address.hasFocus()) {
                address.setText("");
                return;
            }
            WebView web = web();
            if (web == null) return;
            if (tab().loading) web.stopLoading();
            else web.reload();
        });
        pill.addView(reloadButton, look.dp(44), look.dp(44));
        panel.addView(pill);
        buttons = look.row();
        backButton = look.button("back", "Back", v -> {
            WebView web = web();
            if (web != null && web.canGoBack()) web.goBack();
        });
        forwardButton = look.button("forward", "Forward", v -> {
            WebView web = web();
            if (web != null && web.canGoForward()) web.goForward();
        });
        FrameLayout tabsButton = new FrameLayout(this);
        tabsButton.addView(look.button("tabs", "Tabs", v -> tabsSheet()), new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        tabCount = look.bold("1", 11);
        tabCount.setGravity(Gravity.CENTER);
        tabsButton.addView(tabCount, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        View[] all = {backButton, forwardButton, look.button("plus", "New tab", v -> open(start(), true, false)), tabsButton, look.button("menu", "Menu", v -> menu())};
        for (View b : all) buttons.addView(b, new LinearLayout.LayoutParams(0, look.dp(46), 1));
        panel.addView(buttons);
        if (glass) {
            foot.addView(slab(panel, (Glass.Source) content));
            root.addView(foot, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM));
            foot.addOnLayoutChangeListener((v, l, t, r, b, ol, ot, or, ob) -> {
                if (b - t != room) {
                    room = b - t;
                    v.post(this::makeRoom);
                }
            });
        } else {
            column.addView(panel);
            root.addView(column);
        }
        over = new FrameLayout(this);
        root.addView(over);
        setContentView(root);
    }

    /** The panel as a slab of glass floating over the pages. */
    private View slab(LinearLayout panel, Glass.Source under) {
        int side = look.dp(8), gap = look.dp(8);
        Glass.Pane pane = new Glass.Pane(look, under, side, gap, look.dp(30));
        FrameLayout slab = new FrameLayout(this) {
            @Override
            protected void onMeasure(int wide, int tall) {
                super.onMeasure(wide, tall);
                pane.measure(MeasureSpec.makeMeasureSpec(getMeasuredWidth(), MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(getMeasuredHeight(), MeasureSpec.EXACTLY));
            }
        };
        slab.addView(pane, new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
        FrameLayout.LayoutParams inside = new FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        inside.setMargins(side, 0, side, gap);
        slab.addView(panel, inside);
        return slab;
    }

    /** The ends of the pages (and the suggestions) must be able to come out from under the glass. */
    private void makeRoom() {
        FrameLayout.LayoutParams low = (FrameLayout.LayoutParams) suggestions.getLayoutParams();
        low.bottomMargin = room + look.dp(4);
        suggestions.setLayoutParams(low);
        View shown = content.getChildCount() == 0 ? null : content.getChildAt(content.getChildCount() - 1);
        if (shown instanceof WebView) makeRoom((WebView) shown);
        else if (shown instanceof ViewGroup) {
            ((ViewGroup) shown).setClipToPadding(false);
            shown.setPadding(shown.getPaddingLeft(), shown.getPaddingTop(), shown.getPaddingRight(), room);
        }
    }

    private void makeRoom(WebView page) {
        if (room <= 0) return;
        int tall = Math.round(room / getResources().getDisplayMetrics().density);
        page.evaluateJavascript("(function(){if(!document.body)return;var d=document.getElementById('memrium-room');"
                + "if(!d){d=document.createElement('div');d.id='memrium-room';d.setAttribute('aria-hidden','true');document.body.appendChild(d)}"
                + "d.style.cssText='display:block;clear:both;pointer-events:none;height:" + tall + "px';"
                // a site's own bar stuck to the foot is lifted above the glass (looked for again: pages change)
                + "window.__memriumRoom=" + tall + ";if(window.__memriumLift)return;"
                + "window.__memriumLift=function(){if(document.hidden)return;var H=innerHeight;[0.1,0.5,0.9].forEach(function(f){"
                + "var e=document.elementFromPoint(innerWidth*f,H-3);while(e&&e!==document.body&&e!==document.documentElement){"
                + "var s=getComputedStyle(e);if(s.position==='fixed'){var r=e.getBoundingClientRect();"
                + "if(r.bottom>H-6&&r.height<H*0.3)e.style.setProperty('bottom',((parseFloat(s.bottom)||0)+window.__memriumRoom)+'px','important');"
                + "break}e=e.parentElement}})};"
                + "window.__memriumLift();setInterval(window.__memriumLift,800)})()", null);
    }

    /** The window made anew around the same pages. */
    private void rebuild() {
        content.removeAllViews();
        sheets.clear();
        video = null;
        build();
        if (!tabs.isEmpty()) show(current);
    }

    private EditText field(String hint) {
        EditText e = new EditText(this);
        e.setHint(hint);
        e.setSingleLine(true);
        e.setTextSize(15.5f);
        e.setTextColor(look.ink);
        e.setHintTextColor(look.dim);
        e.setBackground(look.shape(look.field, 20));
        e.setPadding(look.dp(14), 0, look.dp(14), 0);
        return e;
    }

    private static final class Typed implements TextWatcher {
        private final java.util.function.Consumer<String> then;

        Typed(java.util.function.Consumer<String> then) {
            this.then = then;
        }

        @Override
        public void beforeTextChanged(CharSequence s, int a, int b, int c) {}

        @Override
        public void onTextChanged(CharSequence s, int a, int b, int c) {}

        @Override
        public void afterTextChanged(Editable s) {
            then.accept(s.toString());
        }
    }

    @Override
    public void onConfigurationChanged(Configuration now) {
        super.onConfigurationChanged(now);
        boolean wasDark = look.dark;
        Look next = new Look(this);
        if (next.dark == wasDark) return;
        // the colours changed
        rebuild();
    }

    // ---- tabs ----

    private BrowserTab tab() {
        return tabs.get(current);
    }

    private WebView web() {
        return tabs.isEmpty() || tab().isNew() ? null : tab().web;
    }

    private BrowserTab open(String url, boolean front, boolean child) {
        BrowserTab t = new BrowserTab();
        t.url = url;
        t.child = child;
        tabs.add(tabs.isEmpty() ? 0 : current + 1, t);
        if (front) {
            show(tabs.indexOf(t));
        } else {
            updateBar();
            keepSoon();
        }
        return t;
    }

    private void show(int at) {
        closeFind();
        stopEditing();
        WebView before = current < tabs.size() ? tabs.get(current).web : null;
        current = Math.max(0, Math.min(at, tabs.size() - 1));
        BrowserTab t = tab();
        t.used = ++clock;
        if (before != null && before != t.web) before.onPause();
        clearContent(t);
        if (t.isNew()) {
            content.addView(newTabPage());
        } else {
            if (t.web == null) wake(t);
            t.web.setTranslationX(0);
            // (one kept in the window comes to the front without being taken out of it)
            if (t.web.getParent() == content) t.web.bringToFront();
            else {
                detach(t.web);
                content.addView(t.web);
            }
            t.web.onResume();
        }
        letGo();
        if (room > 0) makeRoom();
        updateBar();
        keepSoon();
    }

    /**
     * Takes away what was shown. A page that must not know it was left stays in the window, pushed aside and under
     * what comes next: taken out of it, it would be told it is hidden.
     */
    private void clearContent(BrowserTab next) {
        for (int i = content.getChildCount() - 1; i >= 0; i--) {
            View v = content.getChildAt(i);
            if (v != next.web && v instanceof PageView && ((PageView) v).awake()) v.setTranslationX(100000);
            else content.removeViewAt(i);
        }
    }

    private static void detach(View v) {
        if (v.getParent() instanceof ViewGroup) ((ViewGroup) v.getParent()).removeView(v);
    }

    private void wake(BrowserTab t) {
        t.web = newWebView(t);
        if (t.state == null || t.web.restoreState(t.state) == null) {
            t.page = t.url;
            t.web.loadUrl(t.url);
        }
        t.state = null;
    }

    /** Of many open pages only the ones seen last stay in memory. */
    private void letGo() {
        while (true) {
            int alive = 0;
            BrowserTab oldest = null;
            for (BrowserTab t : tabs) {
                if (t.web == null) continue;
                alive++;
                if (t != tab() && (oldest == null || t.used < oldest.used)) oldest = t;
            }
            if (alive <= ALIVE || oldest == null) return;
            Bundle state = new Bundle();
            oldest.web.saveState(state);
            oldest.state = state;
            destroy(oldest);
        }
    }

    private void destroy(BrowserTab t) {
        if (t.web == null) return;
        detach(t.web);
        t.web.destroy();
        t.web = null;
        t.loading = false;
    }

    private void close(BrowserTab t) {
        int at = tabs.indexOf(t);
        if (at < 0) return;
        BrowserTab front = tab();
        destroy(t);
        tabs.remove(at);
        if (tabs.isEmpty()) {
            current = 0;
            open(start(), true, false);
            return;
        }
        if (t == front) {
            current = Math.min(at, tabs.size() - 1);
            show(current);
        } else {
            current = tabs.indexOf(front);
            updateBar();
            keepSoon();
        }
    }

    private void go(String url) {
        BrowserTab t = tab();
        if (url.equals(BrowserTab.NEW)) {
            destroy(t);
            t.url = url;
            t.title = "";
        } else {
            if (t.web == null) t.web = newWebView(t);
            t.url = url;
            t.page = url;
            t.state = null;
            t.web.loadUrl(url);
        }
        show(current);
    }

    private void restoreTabs() {
        if (!prefs.restore()) return;
        JSONObject s = Web.object(this, "session");
        JSONArray saved = s.optJSONArray("tabs");
        if (saved == null) return;
        for (int i = 0; i < saved.length(); i++) {
            JSONObject o = saved.optJSONObject(i);
            if (o == null || o.optString("url").isEmpty()) continue;
            BrowserTab t = new BrowserTab();
            t.url = o.optString("url");
            t.title = o.optString("title");
            t.visited = t.url;
            tabs.add(t);
        }
        current = Math.max(0, Math.min(s.optInt("current"), tabs.size() - 1));
    }

    private void keepSoon() {
        handler.removeCallbacks(keep);
        handler.postDelayed(keep, 800);
    }

    private void keepSession() {
        try {
            JSONArray out = new JSONArray();
            int front = 0;
            for (int i = 0; i < tabs.size(); i++) {
                BrowserTab t = tabs.get(i);
                if (t.isNew() || t.url.isEmpty() || t.url.startsWith("about:")) continue;
                if (i <= current) front = out.length();
                out.put(new JSONObject().put("url", t.url).put("title", t.title));
            }
            Web.tell(this, "keep_session", "session", new JSONObject().put("current", front).put("tabs", out));
        } catch (JSONException e) {
            // nothing in it can fail to be written
        }
    }

    // ---- the address field ----

    private void updateBar() {
        if (tabs.isEmpty() || current >= tabs.size()) return;
        BrowserTab t = tab();
        String says = t.isNew() ? "" : shown(t.url);
        // only when it changed: a new text lays the whole window out again, and this runs at every step of a load
        if (!address.hasFocus() && !says.contentEquals(address.getText())) {
            setting = true;
            address.setText(says);
            setting = false;
        }
        tabCount.setText(String.valueOf(Math.min(tabs.size(), 99)));
        WebView web = web();
        enable(backButton, web != null && web.canGoBack());
        enable(forwardButton, web != null && web.canGoForward());
        enable(reloadButton, web != null || address.hasFocus());
        String glyph = address.hasFocus() || t.loading && web != null ? "close" : "reload";
        reloadButton.setImageDrawable(new Look.Glyph(glyph, look.ink, look.dp(20)));
        boolean guarded = !t.isNew() && Shield.activeOn(t.url);
        String mark = t.isNew() || address.hasFocus() ? "search" : guarded ? "shield" : "shield-off";
        shieldButton.setImageDrawable(new Look.Glyph(mark, guarded && !address.hasFocus() ? look.accent : look.dim, look.dp(20)));
        progress.setVisibility(t.loading && web != null ? View.VISIBLE : View.INVISIBLE);
        progress.setScaleX(Math.max(0.05f, t.progress / 100f));
    }

    private static void enable(View v, boolean on) {
        v.setEnabled(on);
        v.setAlpha(on ? 1f : 0.35f);
    }

    /** The host without "www.", as the desktop's address pill leads with it; the whole address while it is edited. */
    private static String shown(String url) {
        if (url.startsWith("https://")) {
            String rest = url.substring(8);
            if (rest.startsWith("www.")) rest = rest.substring(4);
            return rest.endsWith("/") && rest.indexOf('/') == rest.length() - 1 ? rest.substring(0, rest.length() - 1) : rest;
        }
        return url;
    }

    private void editing(boolean on) {
        if (tabs.isEmpty() || current >= tabs.size()) return;
        buttons.setVisibility(on ? View.GONE : View.VISIBLE);
        if (on) {
            BrowserTab t = tab();
            setting = true;
            address.setText(t.isNew() ? "" : t.url);
            address.selectAll();
            setting = false;
            suggest("");
        } else {
            suggestions.setVisibility(View.GONE);
        }
        updateBar();
    }

    private void edit() {
        address.requestFocus();
        getSystemService(InputMethodManager.class).showSoftInput(address, InputMethodManager.SHOW_IMPLICIT);
    }

    private void stopEditing() {
        if (!address.hasFocus()) return;
        getSystemService(InputMethodManager.class).hideSoftInputFromWindow(address.getWindowToken(), 0);
        address.clearFocus();
        root.requestFocus();
    }

    private void suggest(String typed) {
        suggestions.removeAllViews();
        JSONArray found = Web.list(this, "suggest", "typed", typed, "n", 5);
        for (int i = 0; i < found.length(); i++) {
            JSONObject o = found.optJSONObject(i);
            String url = o.optString("url"), title = o.optString("title");
            LinearLayout row = look.row();
            row.setPadding(look.dp(16), look.dp(8), look.dp(16), look.dp(8));
            ImageView icon = new ImageView(this);
            icon.setImageDrawable(new Look.Glyph(o.optBoolean("bookmark") ? "star" : "globe", look.dim, look.dp(18)));
            row.addView(icon);
            LinearLayout words = look.column();
            words.setPadding(look.dp(14), 0, 0, 0);
            words.addView(look.line(title.isEmpty() ? url : title, 14.5f, look.ink));
            words.addView(look.line(shown(url), 12, look.dim));
            row.addView(words, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
            row.setBackground(look.pressable(null, 14));
            row.setOnClickListener(v -> {
                stopEditing();
                go(url);
            });
            // the best one lies nearest the field
            suggestions.addView(row, 0);
        }
        suggestions.setVisibility(found.length() == 0 ? View.GONE : View.VISIBLE);
    }

    // ---- the new tab ----

    private View newTabPage() {
        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        LinearLayout box = look.column();
        box.setGravity(Gravity.CENTER_HORIZONTAL);
        box.setPadding(look.dp(20), look.dp(64), look.dp(20), look.dp(24));
        TextView name = look.bold("Memrium", 32);
        name.setGravity(Gravity.CENTER);
        box.addView(name);
        TextView pill = look.text("Search or type an address", 15, look.dim);
        pill.setPadding(look.dp(20), look.dp(14), look.dp(20), look.dp(14));
        GradientDrawable shape = look.shape(look.bar, 26);
        shape.setStroke(look.dp(1), look.line);
        pill.setBackground(shape);
        pill.setOnClickListener(v -> edit());
        LinearLayout.LayoutParams wide = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
        wide.setMargins(0, look.dp(24), 0, look.dp(24));
        box.addView(pill, wide);
        JSONArray offered = Web.list(this, "offered", "n", 8);
        LinearLayout row = null;
        for (int i = 0; i < offered.length(); i++) {
            if (i % 4 == 0) {
                row = look.row();
                row.setGravity(Gravity.TOP);
                box.addView(row, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
            }
            JSONObject o = offered.optJSONObject(i);
            String url = o.optString("url"), title = o.optString("title");
            LinearLayout tile = look.column();
            tile.setGravity(Gravity.CENTER_HORIZONTAL);
            tile.setPadding(look.dp(2), look.dp(8), look.dp(2), look.dp(8));
            TextView round = look.bold(title.isEmpty() ? "?" : title.substring(0, title.offsetByCodePoints(0, 1)).toUpperCase(), 20);
            round.setGravity(Gravity.CENTER);
            round.setBackground(look.shape(look.bar, 27));
            tile.addView(round, look.dp(54), look.dp(54));
            TextView label = look.line(title, 12, look.ink);
            label.setGravity(Gravity.CENTER);
            label.setPadding(0, look.dp(6), 0, 0);
            tile.addView(label, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
            tile.setBackground(look.pressable(null, 16));
            tile.setOnClickListener(v -> go(url));
            row.addView(tile, new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        }
        // (a last row that is not full keeps the tiles' width)
        for (int i = offered.length(); row != null && i % 4 != 0; i++) {
            row.addView(new View(this), new LinearLayout.LayoutParams(0, 1, 1));
        }
        JSONObject sync = Web.object(this, "sync");
        JSONArray there = sync.optJSONArray("tabs");
        if (sync.optBoolean("on") && there != null && there.length() > 0) {
            TextView head = look.text("Open on " + sync.optString("computer"), 13, look.accent);
            head.setPadding(0, look.dp(20), 0, look.dp(4));
            box.addView(head, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
            for (int i = 0; i < Math.min(5, there.length()); i++) {
                JSONObject o = there.optJSONObject(i);
                String url = o.optString("url"), title = o.optString("title");
                TextView line = look.line(title.isEmpty() ? shown(url) : title, 14.5f, look.ink);
                line.setPadding(look.dp(4), look.dp(12), look.dp(4), look.dp(12));
                line.setBackground(look.pressable(null, 12));
                line.setOnClickListener(v -> go(url));
                box.addView(line, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT));
            }
        }
        scroll.addView(box);
        return scroll;
    }

    // ---- WebView ----

    @SuppressWarnings("SetJavaScriptEnabled")
    private WebView newWebView(BrowserTab t) {
        WebView web = new PageView(this);
        web.setBackgroundColor(0xFFFFFFFF);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setDatabaseEnabled(true);
        s.setUseWideViewPort(true);
        s.setLoadWithOverviewMode(true);
        s.setBuiltInZoomControls(true);
        s.setDisplayZoomControls(false);
        s.setSupportMultipleWindows(true);
        // pages stay away from the phone's files (what the user picks in the chooser is handed to them)
        s.setAllowFileAccess(false);
        s.setGeolocationEnabled(false);
        s.setUserAgentString(agent(t.desktop));
        web.setWebViewClient(new Pages(t));
        web.setWebChromeClient(new Chrome(t));
        web.setDownloadListener((url, agent, disposition, mime, length) -> download(url, agent, disposition, mime));
        web.setOnLongClickListener(v -> held((WebView) v));
        web.setFindListener((at, count, done) -> {
            if (done) findCount.setText(count == 0 ? "0" : (at + 1) + "/" + count);
        });
        return web;
    }

    /** The phone's own browser name without the marks of an embedded view, which some sites turn away. */
    private String agent(boolean desktop) {
        String usual = WebSettings.getDefaultUserAgent(this).replace("; wv)", ")").replace("Version/4.0 ", "");
        if (!desktop) return usual;
        return usual.replaceFirst("\\([^)]*\\)", "(X11; Linux x86_64)").replace(" Mobile ", " ");
    }

    private final class Pages extends WebViewClient {
        private final BrowserTab t;

        Pages(BrowserTab t) {
            this.t = t;
        }

        @Override
        public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
            String scheme = request.getUrl().getScheme();
            if (scheme == null || scheme.equals("http") || scheme.equals("https") || scheme.equals("about") || scheme.equals("blob") || scheme.equals("data")) return false;
            // another program's address: only for something the user pressed, and only after a yes
            if (request.isForMainFrame() && request.hasGesture()) elsewhere(request.getUrl().toString());
            return true;
        }

        @Override
        public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
            if (request.isForMainFrame()) {
                t.page = request.getUrl().toString();
                return null;
            }
            return Shield.intercept(t.page, request);
        }

        @Override
        public void onPageStarted(WebView view, String url, Bitmap icon) {
            t.url = url;
            t.page = url;
            t.loading = true;
            t.progress = 0;
            t.icon = null;
            ((PageView) view).awake(prefs.awake(Shield.site(url)));
            changed();
        }

        @Override
        public void onPageCommitVisible(WebView view, String url) {
            hide(view, url);
        }

        @Override
        public void onPageFinished(WebView view, String url) {
            t.loading = false;
            hide(view, url);
            makeRoom(view);
            changed();
        }

        private void hide(WebView view, String url) {
            String script = Shield.hiding(url);
            if (script != null) view.evaluateJavascript(script, null);
        }

        @Override
        public void doUpdateVisitedHistory(WebView view, String url, boolean reload) {
            t.url = url;
            t.page = url;
            if (!reload && !url.equals(t.visited)) {
                t.visited = url;
                Web.tell(BrowserActivity.this, "visit", "url", url);
            }
            changed();
        }

        @Override
        public boolean onRenderProcessGone(WebView view, RenderProcessGoneDetail detail) {
            // the process that draws pages died; without this the whole app (the launcher with it) would be ended
            for (BrowserTab other : tabs) {
                if (other.web == view) {
                    boolean front = other == tab();
                    destroy(other);
                    other.state = null;
                    if (front) {
                        content.removeAllViews();
                        TextView lost = look.text("The page stopped. Press to load it again.", 15, look.dim);
                        lost.setGravity(Gravity.CENTER);
                        lost.setOnClickListener(v -> show(current));
                        content.addView(lost);
                        updateBar();
                    }
                    return true;
                }
            }
            return true;
        }

        private void changed() {
            if (!tabs.isEmpty() && tab() == t) updateBar();
            keepSoon();
        }
    }

    private final class Chrome extends WebChromeClient {
        private final BrowserTab t;

        Chrome(BrowserTab t) {
            this.t = t;
        }

        @Override
        public void onProgressChanged(WebView view, int p) {
            t.progress = p;
            if (!tabs.isEmpty() && tab() == t) updateBar();
        }

        @Override
        public void onReceivedTitle(WebView view, String title) {
            t.title = title == null ? "" : title;
            String url = view.getUrl();
            if (url != null) Web.tell(BrowserActivity.this, "title", "url", url, "title", t.title);
            keepSoon();
        }

        @Override
        public void onReceivedIcon(WebView view, Bitmap icon) {
            t.icon = icon;
        }

        @Override
        public boolean onCreateWindow(WebView view, boolean dialog, boolean gesture, Message result) {
            // windows only for something the user pressed
            if (!gesture) return false;
            BrowserTab next = new BrowserTab();
            next.url = "about:blank";
            next.child = true;
            next.desktop = t.desktop;
            next.web = newWebView(next);
            tabs.add(current + 1, next);
            ((WebView.WebViewTransport) result.obj).setWebView(next.web);
            result.sendToTarget();
            show(tabs.indexOf(next));
            return true;
        }

        @Override
        public void onCloseWindow(WebView window) {
            if (t.child) close(t);
        }

        @Override
        public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> chosen, FileChooserParams params) {
            if (choosing != null) choosing.onReceiveValue(null);
            choosing = chosen;
            Intent pick = params.createIntent();
            if (params.getMode() == FileChooserParams.MODE_OPEN_MULTIPLE) pick.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
            try {
                startActivityForResult(pick, FILES);
            } catch (ActivityNotFoundException e) {
                choosing = null;
                toast("No program to choose files with");
                return false;
            }
            return true;
        }

        @Override
        public void onPermissionRequest(PermissionRequest request) {
            // camera, microphone and the like: not yet, as on the desktop
            request.deny();
        }

        @Override
        public void onGeolocationPermissionsShowPrompt(String origin, GeolocationPermissions.Callback answer) {
            answer.invoke(origin, false, false);
        }

        @Override
        public void onShowCustomView(View view, CustomViewCallback done) {
            if (video != null) {
                done.onCustomViewHidden();
                return;
            }
            video = view;
            videoDone = done;
            view.setBackgroundColor(0xFF000000);
            root.addView(view);
            getWindow().getDecorView().getWindowInsetsController().hide(android.view.WindowInsets.Type.systemBars());
        }

        @Override
        public void onHideCustomView() {
            leaveVideo();
        }
    }

    private void leaveVideo() {
        if (video == null) return;
        root.removeView(video);
        video = null;
        getWindow().getDecorView().getWindowInsetsController().show(android.view.WindowInsets.Type.systemBars());
        videoDone.onCustomViewHidden();
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        if (request != FILES || choosing == null) return;
        Uri[] files = null;
        if (result == RESULT_OK && data != null && data.getClipData() != null) {
            ClipData all = data.getClipData();
            files = new Uri[all.getItemCount()];
            for (int i = 0; i < files.length; i++) files[i] = all.getItemAt(i).getUri();
        } else {
            files = WebChromeClient.FileChooserParams.parseResult(result, data);
        }
        choosing.onReceiveValue(files);
        choosing = null;
    }

    private void elsewhere(String url) {
        try {
            Intent i;
            if (url.startsWith("intent:")) {
                i = Intent.parseUri(url, Intent.URI_INTENT_SCHEME);
            } else {
                i = new Intent(Intent.ACTION_VIEW, Uri.parse(url));
            }
            String scheme = i.getScheme();
            if ("file".equals(scheme) || "content".equals(scheme) || "javascript".equals(scheme)) return;
            // only what any web page may ask of a program, and no program named by the page
            i.addCategory(Intent.CATEGORY_BROWSABLE);
            i.setComponent(null);
            i.setSelector(null);
            i.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            String instead = i.getStringExtra("browser_fallback_url");
            new AlertDialog.Builder(this)
                    .setMessage("Open another program for this link?")
                    .setPositiveButton("Open", (d, w) -> {
                        try {
                            startActivity(i);
                        } catch (ActivityNotFoundException | SecurityException e) {
                            if (instead != null && (instead.startsWith("https://") || instead.startsWith("http://"))) go(instead);
                            else toast("No program opens this link");
                        }
                    })
                    .setNegativeButton("Cancel", null)
                    .show();
        } catch (java.net.URISyntaxException e) {
            toast("This link cannot be read");
        }
    }

    // ---- downloads ----

    private void download(String url, String agent, String disposition, String mime) {
        String name = URLUtil.guessFileName(url, disposition, mime);
        boolean data = url.startsWith("data:");
        if (!data && !url.startsWith("http://") && !url.startsWith("https://")) {
            toast("This kind of download is not supported yet");
            return;
        }
        BrowserTab from = tabs.isEmpty() ? null : tab();
        new AlertDialog.Builder(this)
                .setTitle("Download?")
                .setMessage(name)
                .setPositiveButton("Download", (d, w) -> {
                    if (data) saveData(url, mime);
                    else fetch(url, agent, name, mime);
                })
                .setNegativeButton("Cancel", null)
                .show();
        // a tab opened only for the file has nothing to show
        if (from != null && from.child && from.web != null && from.web.copyBackForwardList().getSize() == 0) close(from);
    }

    private void fetch(String url, String agent, String name, String mime) {
        try {
            DownloadManager.Request r = new DownloadManager.Request(Uri.parse(url));
            String cookies = CookieManager.getInstance().getCookie(url);
            if (cookies != null) r.addRequestHeader("Cookie", cookies);
            if (agent != null) r.addRequestHeader("User-Agent", agent);
            r.setTitle(name);
            if (mime != null && !mime.isEmpty()) r.setMimeType(mime);
            r.setNotificationVisibility(DownloadManager.Request.VISIBILITY_VISIBLE_NOTIFY_COMPLETED);
            r.setDestinationInExternalPublicDir(Environment.DIRECTORY_DOWNLOADS, name);
            getSystemService(DownloadManager.class).enqueue(r);
            toast("Downloading " + name);
        } catch (RuntimeException e) {
            toast("The download could not be started");
        }
    }

    /** A file a page made itself, carried in its address. */
    private void saveData(String url, String mime) {
        int comma = url.indexOf(',');
        if (comma < 0) return;
        String head = url.substring(5, comma);
        String type = head.split(";", 2)[0];
        if (type.isEmpty()) type = mime == null ? "application/octet-stream" : mime;
        String end = MimeTypeMap.getSingleton().getExtensionFromMimeType(type);
        android.content.ContentValues v = new android.content.ContentValues();
        v.put(MediaStore.Downloads.DISPLAY_NAME, "download" + (end == null ? "" : "." + end));
        v.put(MediaStore.Downloads.MIME_TYPE, type);
        try {
            byte[] bytes = head.endsWith(";base64")
                    ? Base64.decode(url.substring(comma + 1), Base64.DEFAULT)
                    : URLDecoder.decode(url.substring(comma + 1).replace("+", "%2B"), "UTF-8").getBytes("UTF-8");
            Uri file = getContentResolver().insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, v);
            try (OutputStream out = getContentResolver().openOutputStream(file)) {
                out.write(bytes);
            }
            toast("Saved to Downloads");
        } catch (Exception e) {
            toast("The file could not be saved");
        }
    }

    // ---- menus and sheets ----

    /** A long press on a link or a picture. */
    private boolean held(WebView web) {
        WebView.HitTestResult hit = web.getHitTestResult();
        int kind = hit.getType();
        String extra = hit.getExtra();
        if (kind == WebView.HitTestResult.SRC_ANCHOR_TYPE) {
            linkMenu(extra, null);
            return true;
        }
        if (kind == WebView.HitTestResult.IMAGE_TYPE) {
            linkMenu(null, extra);
            return true;
        }
        if (kind == WebView.HitTestResult.SRC_IMAGE_ANCHOR_TYPE) {
            Message ask = new Handler(Looper.getMainLooper(), m -> {
                linkMenu(m.getData().getString("url"), extra);
                return true;
            }).obtainMessage();
            web.requestFocusNodeHref(ask);
            return true;
        }
        return false;
    }

    private void linkMenu(String link, String picture) {
        List<Sheet.Row> rows = new ArrayList<>();
        if (link != null) {
            rows.add(Sheet.Row.heading(shown(link)));
            // (a "javascript:" link opens nowhere but where it stands)
            if (web(link)) {
                rows.add(item("plus", "Open in a new tab", () -> open(link, true, true)));
                rows.add(item("tabs", "Open behind", () -> open(link, false, false)));
            }
            rows.add(item("globe", "Copy the link", () -> copy(link)));
            rows.add(item("forward", "Share the link", () -> share(link)));
            if (syncOn()) rows.add(item("forward", "Send to the computer", () -> send(link, "")));
        }
        if (picture != null) {
            if (link == null) rows.add(Sheet.Row.heading("Picture"));
            rows.add(item("down", "Download the picture", () -> download(picture, agent(false), null, null)));
            if (web(picture)) rows.add(item("globe", "Open the picture", () -> open(picture, true, true)));
        }
        low(rows);
    }

    private static boolean web(String url) {
        return url.startsWith("https://") || url.startsWith("http://");
    }

    private Sheet.Row item(String glyph, String title, Runnable then) {
        return Sheet.Row.of(glyph, title, null, () -> {
            closeSheet();
            then.run();
        });
    }

    private void low(List<Sheet.Row> rows) {
        put(new Sheet(look, "", true, null, null, this::closeSheet, () -> rows));
    }

    private void menu() {
        BrowserTab t = tab();
        boolean page = !t.isNew();
        List<Sheet.Row> rows = new ArrayList<>();
        if (page) {
            boolean kept = Web.yes(this, "bookmarked", "url", t.url);
            rows.add(item(kept ? "star-full" : "star", kept ? "Remove the bookmark" : "Bookmark this page", () -> {
                boolean now = Web.yes(this, "toggle", "url", t.url, "title", t.title);
                toast(now ? "Bookmarked" : "Bookmark removed");
            }));
        }
        rows.add(item("star", "Bookmarks", this::bookmarksSheet));
        rows.add(item("reload", "History", this::historySheet));
        rows.add(item("down", "Downloads", () -> {
            try {
                startActivity(new Intent(DownloadManager.ACTION_VIEW_DOWNLOADS));
            } catch (ActivityNotFoundException e) {
                toast("This phone has no list of downloads");
            }
        }));
        if (syncOn()) {
            if (page) rows.add(item("forward", "Send to the computer", () -> send(t.url, t.title)));
            rows.add(item("tabs", "Tabs on the computer", this::computerSheet));
        }
        if (page) {
            rows.add(item("search", "Find in page", this::openFind));
            rows.add(item("forward", "Share", () -> share(t.url)));
            rows.add(item("globe", t.desktop ? "Mobile site" : "Desktop site", () -> {
                t.desktop = !t.desktop;
                if (t.web != null) {
                    t.web.getSettings().setUserAgentString(agent(t.desktop));
                    t.web.reload();
                }
            }));
        }
        rows.add(item("menu", "Settings", this::settingsSheet));
        low(rows);
    }

    private void put(Sheet s) {
        stopEditing();
        sheets.add(s);
        over.removeAllViews();
        over.addView(s.view);
    }

    private void closeSheet() {
        if (sheets.isEmpty()) return;
        sheets.remove(sheets.size() - 1);
        over.removeAllViews();
        if (!sheets.isEmpty()) {
            Sheet under = sheets.get(sheets.size() - 1);
            under.refresh();
            over.addView(under.view);
        } else if (!tabs.isEmpty() && tab().isNew()) {
            show(current);
        } else {
            updateBar();
        }
    }

    private void closeSheets() {
        while (!sheets.isEmpty()) closeSheet();
    }

    private void refreshSheet() {
        if (!sheets.isEmpty()) sheets.get(sheets.size() - 1).refresh();
        if (!tabs.isEmpty()) updateBar();
    }

    private void tabsSheet() {
        Sheet.Row add = Sheet.Row.of("plus", "New tab", null, () -> {
            closeSheets();
            open(start(), true, false);
        });
        put(new Sheet(look, "Tabs", false, null, add, this::closeSheet, () -> {
            List<Sheet.Row> rows = new ArrayList<>();
            for (BrowserTab t : tabs) {
                Sheet.Row r = Sheet.Row.of("globe", t.name(), t.isNew() ? null : shown(t.url), () -> {
                    closeSheets();
                    show(tabs.indexOf(t));
                });
                r.strong = t == tab();
                r.with("close", "Close the tab", () -> {
                    close(t);
                    refreshSheet();
                });
                rows.add(r);
            }
            return rows;
        }));
    }

    private Sheet.Row page(String glyph, String url, String title, String detail) {
        return Sheet.Row.of(glyph, title.isEmpty() ? shown(url) : title, detail, () -> {
            closeSheets();
            go(url);
        });
    }

    private void bookmarksSheet() {
        put(new Sheet(look, "Bookmarks", false, null, null, this::closeSheet, () -> {
            List<Sheet.Row> rows = new ArrayList<>();
            JSONArray all = Web.list(this, "bookmarks");
            for (int i = 0; i < all.length(); i++) {
                JSONObject o = all.optJSONObject(i);
                String url = o.optString("url"), title = o.optString("title");
                rows.add(page("star", url, title, shown(url)).with("close", "Remove", () -> {
                    Web.tell(this, "toggle", "url", url, "title", title);
                    refreshSheet();
                }));
            }
            if (rows.isEmpty()) rows.add(Sheet.Row.of(null, "No bookmarks yet", "The menu keeps the page in front.", null));
            return rows;
        }));
    }

    private void historySheet() {
        final String[] filter = {""};
        put(new Sheet(look, "History", false, s -> filter[0] = s, null, this::closeSheet, () -> {
            List<Sheet.Row> rows = new ArrayList<>();
            JSONArray all = Web.list(this, "history", "filter", filter[0], "n", 300);
            DateFormat day = DateFormat.getDateInstance(DateFormat.FULL);
            String last = "";
            for (int i = 0; i < all.length(); i++) {
                JSONObject o = all.optJSONObject(i);
                String on = day.format(new Date(o.optLong("last")));
                if (!on.equals(last)) rows.add(Sheet.Row.heading(on));
                last = on;
                String url = o.optString("url");
                rows.add(page("globe", url, o.optString("title"), shown(url)));
            }
            if (rows.isEmpty()) rows.add(Sheet.Row.of(null, "Nothing here", null, null));
            return rows;
        }));
    }

    private void computerSheet() {
        put(new Sheet(look, "On the computer", false, null, null, this::closeSheet, () -> {
            JSONObject s = Web.object(this, "sync");
            List<Sheet.Row> rows = new ArrayList<>();
            JSONArray all = s.optJSONArray("tabs");
            if (s.optLong("heard") > 0) {
                String when = DateFormat.getDateTimeInstance(DateFormat.MEDIUM, DateFormat.SHORT).format(new Date(s.optLong("heard")));
                rows.add(Sheet.Row.heading(s.optString("computer") + " · " + when));
            }
            for (int i = 0; all != null && i < all.length(); i++) {
                JSONObject o = all.optJSONObject(i);
                String url = o.optString("url");
                rows.add(Sheet.Row.of("globe", o.optString("title").isEmpty() ? shown(url) : o.optString("title"), shown(url), () -> {
                    closeSheets();
                    open(url, true, false);
                }));
            }
            if (all == null || all.length() == 0) {
                rows.add(Sheet.Row.of(null, "No tabs heard of", "Both switches must be on, here and in Settings on the computer.", null));
            }
            return rows;
        }));
    }

    private void shieldMenu() {
        if (address.hasFocus() || tab().isNew()) {
            edit();
            return;
        }
        String host = Shield.site(tab().url);
        List<Sheet.Row> rows = new ArrayList<>();
        rows.add(Sheet.Row.heading(host));
        boolean here = Shield.activeOn(tab().url);
        rows.add(Sheet.Row.of(here ? "shield" : "shield-off", "Block on this site", Shield.status(), () -> {
            if (!prefs.block()) prefs.block(true);
            prefs.unblocked(host, here);
            shieldChanged();
        }).toggle(here));
        rows.add(Sheet.Row.of("shield", "Block on all sites", null, () -> {
            prefs.block(!prefs.block());
            shieldChanged();
        }).toggle(prefs.block()));
        boolean awake = prefs.awake(host);
        rows.add(Sheet.Row.of("globe", "Always in front of the screen", "The page is not told that you left it", () -> {
            prefs.awake(host, !awake);
            for (BrowserTab t : tabs) {
                if (t.web != null && Shield.site(t.url).equals(host)) ((PageView) t.web).awake(!awake);
            }
            closeSheet();
        }).toggle(awake));
        low(rows);
    }

    private void shieldChanged() {
        Shield.settings(prefs);
        if (prefs.block()) Shield.refresh(this, false, this::refreshSheet);
        closeSheet();
        WebView web = web();
        if (web != null) web.reload();
    }

    private boolean syncOn() {
        return Web.object(this, "sync").optBoolean("on");
    }

    private void settingsSheet() {
        put(new Sheet(look, "Settings", false, null, null, this::closeSheet, () -> {
            List<Sheet.Row> rows = new ArrayList<>();
            JSONArray engines = Web.list(this, "searches");
            String chosen = prefs.search(), name = chosen;
            String[] names = new String[engines.length()], ids = new String[engines.length()];
            int at = 0;
            for (int i = 0; i < engines.length(); i++) {
                names[i] = engines.optJSONObject(i).optString("name");
                ids[i] = engines.optJSONObject(i).optString("id");
                if (ids[i].equals(chosen)) {
                    at = i;
                    name = names[i];
                }
            }
            final int now = at;
            rows.add(Sheet.Row.heading("Search and start"));
            rows.add(Sheet.Row.of("search", "Search with", name, () -> new AlertDialog.Builder(this)
                    .setTitle("Search with")
                    .setSingleChoiceItems(names, now, (d, i) -> {
                        prefs.search(ids[i]);
                        d.dismiss();
                        refreshSheet();
                    })
                    .show()));
            rows.add(Sheet.Row.of("globe", "Home page", prefs.home().isEmpty() ? "The new-tab page" : prefs.home(), this::askHome));
            rows.add(Sheet.Row.of("tabs", "Bring back last tabs", null, () -> {
                prefs.restore(!prefs.restore());
                refreshSheet();
            }).toggle(prefs.restore()));

            if (Glass.possible()) {
                rows.add(Sheet.Row.heading("Look"));
                rows.add(Sheet.Row.of("tabs", "Liquid glass panel", "The page passes under it", () -> {
                    prefs.glass(!prefs.glass());
                    rebuild();
                    settingsSheet();
                }).toggle(prefs.glass()));
            }

            rows.add(Sheet.Row.heading("Computer"));
            JSONObject sync = Web.object(this, "sync");
            boolean on = sync.optBoolean("on");
            boolean paired = LinkService.isPaired(this);
            String state = !paired ? "Pair with the computer first (Memrium Link)"
                    : !on ? "Bookmarks, history and open tabs, over Memrium Link"
                    : sync.optString("computer").isEmpty() ? "Waiting for the computer. Its switch: Settings > Phone."
                    : "With " + sync.optString("computer") + (sync.optInt("waiting") > 0 ? " · " + sync.optInt("waiting") + " to be sent" : "");
            rows.add(Sheet.Row.of("forward", "Sync with the computer", state, () -> setSync(!on)).toggle(on));
            rows.add(Sheet.Row.of("globe", "Memrium Link", paired ? LinkService.nativeStatus() : "Not paired", () -> startActivity(new Intent(this, LinkActivity.class))));

            rows.add(Sheet.Row.heading("Privacy"));
            rows.add(Sheet.Row.of("shield", "Block ads and trackers", Shield.status(), () -> {
                prefs.block(!prefs.block());
                Shield.settings(prefs);
                if (prefs.block()) Shield.refresh(this, false, this::refreshSheet);
                refreshSheet();
            }).toggle(prefs.block()));
            rows.add(Sheet.Row.of("reload", "Update the filter lists", null, () -> {
                Shield.refresh(this, true, this::refreshSheet);
                refreshSheet();
            }));
            for (String host : prefs.unblocked()) {
                rows.add(Sheet.Row.of("shield-off", host, "Nothing is blocked here", null).with("close", "Block again", () -> {
                    prefs.unblocked(host, false);
                    Shield.settings(prefs);
                    refreshSheet();
                }));
            }
            rows.add(Sheet.Row.of("close", "Clear browsing data", "History, cookies, site storage and the cache of this phone", this::askClear));

            rows.add(Sheet.Row.heading("Android"));
            rows.add(Sheet.Row.of("star", "Default browser", "Choose in Android's settings", () -> {
                try {
                    startActivity(new Intent(Settings.ACTION_MANAGE_DEFAULT_APPS_SETTINGS));
                } catch (ActivityNotFoundException e) {
                    toast("Not offered by this phone");
                }
            }));
            return rows;
        }));
    }

    private void askHome() {
        EditText e = new EditText(this);
        e.setSingleLine(true);
        e.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_URI);
        e.setHint("Empty for the new-tab page");
        e.setText(prefs.home());
        new AlertDialog.Builder(this)
                .setTitle("Home page")
                .setView(e)
                .setPositiveButton("Save", (d, w) -> {
                    String url = resolve(e.getText().toString());
                    prefs.home(url == null ? "" : url);
                    refreshSheet();
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    private void askClear() {
        new AlertDialog.Builder(this)
                .setTitle("Clear browsing data?")
                .setMessage("History, cookies, site storage and the cache on this phone are removed, and you are signed "
                        + "out of sites. Bookmarks stay. The computer keeps its own history; the cleared pages do not "
                        + "come back from it.")
                .setPositiveButton("Clear", (d, w) -> {
                    Web.tell(this, "clear_history");
                    CookieManager.getInstance().removeAllCookies(null);
                    WebStorage.getInstance().deleteAllData();
                    WebView any = new WebView(this);
                    any.clearCache(true);
                    any.destroy();
                    for (BrowserTab t : tabs) {
                        if (t.web != null) t.web.clearHistory();
                        t.state = null;
                    }
                    toast("Cleared");
                    refreshSheet();
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    private void setSync(boolean on) {
        if (!on) {
            Web.tell(this, "set_sync", "on", false);
            refreshSheet();
            return;
        }
        if (!LinkService.isPaired(this)) {
            startActivity(new Intent(this, LinkActivity.class));
            return;
        }
        new AlertDialog.Builder(this)
                .setTitle("Sync with the computer?")
                .setMessage("The paired computer will receive this browser's bookmarks, history and open tabs, and can "
                        + "send pages to it. Its bookmarks, history and tabs come here. Everything goes directly over "
                        + "your own network or cable. The computer has a switch of its own.")
                .setPositiveButton("Turn on", (d, w) -> {
                    Web.tell(this, "set_sync", "on", true);
                    // a service already connected serves the browser from the next exchange on
                    LinkService.start(this, null);
                    refreshSheet();
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    private void send(String url, String title) {
        toast(Web.yes(this, "send", "url", url, "title", title) ? "The page goes to the computer" : "This page cannot be sent");
        if (LinkService.isPaired(this)) LinkService.start(this, null);
    }

    /** Pages the computer sent: in front when the browser was just opened, else behind with a word about it. */
    private void takeArrived(boolean front) {
        JSONArray pages = Web.list(this, "arrived");
        for (int i = 0; i < pages.length(); i++) {
            JSONObject o = pages.optJSONObject(i);
            BrowserTab t = open(o.optString("url"), false, false);
            t.title = o.optString("title");
            if (front && i == pages.length() - 1 && sheets.isEmpty()) show(tabs.indexOf(t));
            else toast("A tab from " + o.optString("from") + " was added");
        }
        if (pages.length() > 0) refreshSheet();
    }

    private void copy(String text) {
        getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText("link", text));
    }

    private void share(String url) {
        startActivity(Intent.createChooser(new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, url), null));
    }

    private void toast(String s) {
        Toast.makeText(this, s, Toast.LENGTH_SHORT).show();
    }

    private void openFind() {
        findBar.setVisibility(View.VISIBLE);
        findField.setText("");
        findCount.setText("");
        findField.requestFocus();
        getSystemService(InputMethodManager.class).showSoftInput(findField, InputMethodManager.SHOW_IMPLICIT);
    }

    private void findNext(boolean forward) {
        WebView web = web();
        if (web != null) web.findNext(forward);
    }

    private void closeFind() {
        if (findBar.getVisibility() != View.VISIBLE) return;
        getSystemService(InputMethodManager.class).hideSoftInputFromWindow(findField.getWindowToken(), 0);
        findBar.setVisibility(View.GONE);
        WebView web = web();
        if (web != null) web.clearMatches();
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (video != null) {
            leaveVideo();
        } else if (!sheets.isEmpty()) {
            closeSheet();
        } else if (address.hasFocus()) {
            stopEditing();
        } else if (findBar.getVisibility() == View.VISIBLE) {
            closeFind();
        } else if (web() != null && web().canGoBack()) {
            web().goBack();
        } else if (tab().child && tabs.size() > 1) {
            close(tab());
        } else {
            moveTaskToBack(true);
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        visible = true;
        // sync travels over the Link service: make sure it runs
        if (LinkService.isPaired(this) && syncOn()) LinkService.start(this, null);
        WebView web = web();
        if (web != null) web.onResume();
        takeArrived(true);
        // a new tab shows what may have changed meanwhile, the computer's tabs among it
        if (sheets.isEmpty() && tab().isNew() && !address.hasFocus()) show(current);
        refreshSheet();
        handler.removeCallbacks(tick);
        handler.postDelayed(tick, LOOK_EVERY);
    }

    @Override
    protected void onPause() {
        super.onPause();
        visible = false;
        handler.removeCallbacks(tick);
        handler.removeCallbacks(keep);
        keepSession();
        WebView web = web();
        if (web != null) web.onPause();
        CookieManager.getInstance().flush();
        disk.execute(() -> Web.tell(this, "flush"));
    }

    @Override
    protected void onDestroy() {
        for (BrowserTab t : tabs) destroy(t);
        disk.shutdown();
        super.onDestroy();
    }
}
