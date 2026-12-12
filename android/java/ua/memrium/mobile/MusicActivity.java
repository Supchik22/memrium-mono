package ua.memrium.mobile;

import android.Manifest;
import android.animation.ValueAnimator;
import android.app.Activity;
import android.content.ContentResolver;
import android.content.SharedPreferences;
import android.content.res.ColorStateList;
import android.content.pm.PackageManager;
import android.database.Cursor;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Outline;
import android.graphics.Paint;
import android.graphics.RectF;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.provider.MediaStore;
import android.text.TextUtils;
import android.util.LruCache;
import android.util.Size;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.ViewOutlineProvider;
import android.view.Window;
import android.view.animation.AccelerateInterpolator;
import android.view.animation.AlphaAnimation;
import android.view.animation.AnimationSet;
import android.view.animation.DecelerateInterpolator;
import android.view.animation.LayoutAnimationController;
import android.view.animation.OvershootInterpolator;
import android.view.animation.TranslateAnimation;
import android.view.WindowInsetsController;
import android.widget.BaseAdapter;
import android.widget.FrameLayout;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.ScrollView;
import android.widget.SectionIndexer;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.Calendar;
import java.util.Collections;
import java.util.Comparator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import ua.memrium.mobile.MusicService.Song;

/**
 * Memrium Endorphin on the phone: the music MediaStore knows (Opus and all) as songs, albums and artists, a small player under
 * the list, the whole player over it, and the Statistics page: what the listening history (this phone's and, through
 * Memrium Link, the computer's) says about a month, a year or all time. Playback is MusicService's.
 */
public class MusicActivity extends Activity {
    static {
        System.loadLibrary("memrium_mobile");
    }

    /** The statistics as lines of tab-separated fields (see `android/src/music.rs`). */
    private static native String nativeReport(String dir, int kind, int year, int month);

    /** The cover in a file's tags, or a cover.jpg (folder.png ...) beside it, as the computer finds it; null for none. */
    private static native byte[] nativeCover(String path);

    /** The colour of a cover's RGBA pixels as `music-core` picks it (the computer asks the same); 0 for a grey one. */
    private static native int nativeTone(byte[] rgba);

    /** How well each text answers what was typed (0 none), by the search every Memrium program shares. */
    private static native int[] nativeScores(String query, String[] texts);

    /** The indices of `texts` that answer `typed`, best first; all of them for nothing typed. */
    private static List<Integer> best(String typed, List<String> texts) {
        List<Integer> out = new ArrayList<>();
        int[] score = null;
        try {
            score = nativeScores(typed, texts.toArray(new String[0]));
        } catch (Throwable e) {
            // (no native library: a plain search)
        }
        for (int i = 0; i < texts.size(); i++) {
            if (score != null ? score[i] > 0 : texts.get(i).toLowerCase(Locale.ROOT).contains(typed.toLowerCase(Locale.ROOT))) out.add(i);
        }
        final int[] sc = score;
        if (sc != null) out.sort((a, b) -> sc[b] - sc[a]);
        return out;
    }

    /** A cover from `music-core`, made about `side` pixels across. */
    static Bitmap ownCover(String path, int side) {
        if (path.isEmpty()) return null;
        byte[] bytes;
        try {
            bytes = nativeCover(path);
        } catch (Throwable e) {
            return null;
        }
        if (bytes == null) return null;
        android.graphics.BitmapFactory.Options o = new android.graphics.BitmapFactory.Options();
        o.inJustDecodeBounds = true;
        android.graphics.BitmapFactory.decodeByteArray(bytes, 0, bytes.length, o);
        o.inSampleSize = 1;
        while (Math.min(o.outWidth, o.outHeight) / (o.inSampleSize * 2) >= side) o.inSampleSize *= 2;
        o.inJustDecodeBounds = false;
        return android.graphics.BitmapFactory.decodeByteArray(bytes, 0, bytes.length, o);
    }

    private static final String[] TABS = {"Songs", "Albums", "Artists", "Statistics"};
    private static final String[] MONTHS = {"January", "February", "March", "April", "May", "June", "July", "August",
            "September", "October", "November", "December"};

    private static MusicActivity shown;

    /** The player's state changed. */
    static void changed() {
        MusicActivity a = shown;
        if (a != null) a.handler.post(a::refreshPlayer);
    }

    private final Handler handler = new Handler(Looper.getMainLooper());
    private Look look;
    private final List<Song> songs = new ArrayList<>();
    private boolean loaded;
    private int tab;
    /** A list opened from Albums or Artists: its title and its songs; null for the tab itself. */
    private String openTitle;
    private List<Song> openSongs;
    /** The artist whose page is open (the list is then laid out like a streaming service's), or null. */
    private String artistPage;

    /** The top of an artist's page, and the small headings between its parts. */
    private static final class Hero {
        final String name;
        final List<Song> songs;
        final int albums;

        Hero(String name, List<Song> songs, int albums) {
            this.name = name;
            this.songs = songs;
            this.albums = albums;
        }
    }

    private static final class Label {
        final String text;

        Label(String text) {
            this.text = text;
        }
    }

    private SharedPreferences prefs;
    /** The player shows a record instead of the cover (Settings). */
    private boolean vinylLook;
    /** The play button takes the colour of the cover (Settings). */
    private boolean coverButton;
    /** The disc as drawn, and the colour it is dyed now (0: as drawn). */
    private Bitmap discArt;
    private int discTone;
    private Bitmap tonedFrom;
    private int tone;
    private FrameLayout root;
    private LinearLayout column;
    /** The search: the field under the title, what is typed in it, and whether it is open. */
    private LinearLayout searchRow;
    private android.widget.EditText searchField;
    private String query = "";
    private boolean searching;
    private LinearLayout tabs;
    private LinearLayout back;
    private TextView backTitle;
    private ListView list;
    private ScrollView stats;
    private LinearLayout statsBox;
    private final Rows rows = new Rows();

    private LinearLayout bar;
    private ImageView barCover, barPlay;
    private TextView barTitle, barArtist;

    private LinearLayout now;
    /** The whole player is up (or on its way up). */
    private boolean nowOpen;
    private Vinyl bigVinyl, peek;
    private android.animation.ValueAnimator peekMove;
    private FrameLayout settings;
    private LinearLayout settingsCard;
    private LinearLayout coverTile, vinylTile;
    private ImageView tileCover;
    private Vinyl tileVinyl;
    private ImageView nowCover, nowPlay, nowShuffle, nowRepeat;
    private TextView nowTitle, nowArtist, nowAlbum, nowDot, nowAt, nowLength;
    private Wave nowSeek;
    private boolean seeking;

    /** The span of the Statistics page: 0 month, 1 year, 2 all time. */
    private int spanKind = 1, spanYear, spanMonth;

    private final LruCache<Long, Bitmap> covers = new LruCache<Long, Bitmap>(64 << 20) {
        @Override
        protected int sizeOf(Long key, Bitmap b) {
            return b.getByteCount();
        }
    };
    private final Set<Long> noCover = new HashSet<>();
    private FrameLayout content;
    private FrameLayout nowCoverBox;
    private final Set<Long> asked = new HashSet<>();
    private final ExecutorService loader = Executors.newFixedThreadPool(3);

    private final Runnable tick = new Runnable() {
        @Override
        public void run() {
            refreshPlayer();
            handler.postDelayed(this, 500);
        }
    };

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        look = new Look(this);
        Calendar c = Calendar.getInstance();
        spanYear = c.get(Calendar.YEAR);
        spanMonth = c.get(Calendar.MONTH) + 1;
        Window w = getWindow();
        w.setStatusBarColor(look.page);
        w.setNavigationBarColor(look.page);
        WindowInsetsController sys = w.getDecorView().getWindowInsetsController();
        if (sys != null) {
            int light = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
            sys.setSystemBarsAppearance(look.dark ? 0 : light, light);
        }
        prefs = getSharedPreferences("endorphin", MODE_PRIVATE);
        vinylLook = "vinyl".equals(prefs.getString("look", "cover"));
        coverButton = prefs.getBoolean("cover_button", false);
        root = new FrameLayout(this);
        root.setBackgroundColor(look.page);
        column = look.column();
        root.addView(column, new FrameLayout.LayoutParams(-1, -1));

        LinearLayout head = look.row();
        TextView title = look.bold("Endorphin", 30);
        title.setPadding(look.dp(20), look.dp(18), look.dp(8), look.dp(6));
        head.addView(title, new LinearLayout.LayoutParams(0, -2, 1));
        LinearLayout.LayoutParams gl = new LinearLayout.LayoutParams(look.dp(48), look.dp(48));
        gl.setMargins(0, look.dp(12), look.dp(10), 0);
        LinearLayout.LayoutParams sl0 = new LinearLayout.LayoutParams(look.dp(48), look.dp(48));
        sl0.setMargins(0, look.dp(12), 0, 0);
        head.addView(look.button("search", "Search", v -> { if (searching) closeSearch(); else openSearch(); }), sl0);
        head.addView(look.button("tune", "Settings", v -> openSettings()), gl);
        column.addView(head);

        searchRow = look.row();
        searchRow.setPadding(look.dp(16), 0, look.dp(16), look.dp(6));
        searchField = new android.widget.EditText(this);
        searchField.setSingleLine(true);
        searchField.setHint("Songs, albums, artists");
        searchField.setHintTextColor(look.dim);
        searchField.setTextColor(look.ink);
        searchField.setTextSize(16);
        searchField.setPadding(look.dp(18), 0, look.dp(18), 0);
        searchField.setBackground(look.shape(look.bar, 24));
        searchField.setImeOptions(android.view.inputmethod.EditorInfo.IME_ACTION_SEARCH);
        searchField.addTextChangedListener(new android.text.TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int a, int b, int c) {
            }

            @Override
            public void onTextChanged(CharSequence s, int a, int b, int c) {
                query = s.toString().trim();
                if (searching && openSongs == null) {
                    rows.fill();
                    list.setSelection(0);
                }
            }

            @Override
            public void afterTextChanged(android.text.Editable s) {
            }
        });
        searchRow.addView(searchField, new LinearLayout.LayoutParams(0, look.dp(48), 1f));
        searchRow.setVisibility(View.GONE);
        column.addView(searchRow);

        tabs = look.row();
        tabs.setPadding(look.dp(14), look.dp(4), look.dp(14), look.dp(8));
        column.addView(tabs);
        for (int i = 0; i < TABS.length; i++) {
            final int t = i;
            TextView chip = look.line(TABS[i], 14, look.ink);
            chip.setGravity(Gravity.CENTER);
            chip.setPadding(look.dp(4), look.dp(8), look.dp(4), look.dp(8));
            chip.setOnClickListener(v -> showTab(t));
            LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, -2, 1);
            lp.setMargins(look.dp(3), 0, look.dp(3), 0);
            tabs.addView(chip, lp);
        }

        back = look.row();
        back.setPadding(look.dp(8), 0, look.dp(12), look.dp(4));
        back.addView(look.button("back", "Back", v -> closeList()), new LinearLayout.LayoutParams(look.dp(44), look.dp(44)));
        backTitle = look.line("", 18, look.ink);
        backTitle.setTypeface(look.bold("", 18).getTypeface());
        back.addView(backTitle, new LinearLayout.LayoutParams(0, -2, 1));
        back.addView(look.button("shuffle", "Shuffle", v -> playShuffled()), new LinearLayout.LayoutParams(look.dp(44), look.dp(44)));
        back.setVisibility(View.GONE);
        column.addView(back);

        content = new FrameLayout(this);
        column.addView(content, new LinearLayout.LayoutParams(-1, 0, 1));
        list = new ListView(this);
        list.setDivider(null);
        list.setSelector(android.R.color.transparent);
        list.setAdapter(rows);
        list.setOnItemClickListener((p, v, i, id) -> rows.tap(i));
        // the rows of a new list rise in one after the other
        AnimationSet rise = new AnimationSet(true);
        rise.addAnimation(new AlphaAnimation(0f, 1f));
        rise.addAnimation(new TranslateAnimation(0, 0, look.dp(18), 0));
        rise.setDuration(260);
        rise.setInterpolator(new DecelerateInterpolator(1.8f));
        list.setLayoutAnimation(new LayoutAnimationController(rise, 0.07f));
        // a finger on the right edge drags through the list by its first letters
        list.setFastScrollEnabled(true);
        list.setFastScrollAlwaysVisible(true);
        list.setScrollBarStyle(View.SCROLLBARS_OUTSIDE_OVERLAY);
        content.addView(list, new FrameLayout.LayoutParams(-1, -1));
        stats = new ScrollView(this);
        statsBox = look.column();
        statsBox.setPadding(look.dp(18), 0, look.dp(18), look.dp(24));
        stats.addView(statsBox);
        stats.setVisibility(View.GONE);
        content.addView(stats, new FrameLayout.LayoutParams(-1, -1));

        column.addView(buildBar());
        // the record looking out from behind the small player: over the list, under the whole player
        peek = new Vinyl(this, look, false);
        peek.peek = true;
        peek.setOnTouchListener(new View.OnTouchListener() {
            private final Swipe swipe = new Swipe(MusicActivity.this, opening, MusicActivity.this::openNow);

            @Override
            public boolean onTouch(View v, MotionEvent e) {
                swipe.feed(e, true);
                return true;
            }
        });
        int disc = Math.round(Math.min(getResources().getDisplayMetrics().widthPixels * 0.4f, look.dp(170)));
        root.addView(peek, new FrameLayout.LayoutParams(disc + 2 * peek.pad(), disc / 2 + peek.pad() - look.dp(6),
                Gravity.TOP | Gravity.CENTER_HORIZONTAL));
        peek.setVisibility(View.GONE);
        root.addView(buildNow(), new FrameLayout.LayoutParams(-1, -1));
        root.addView(buildSettings(), new FrameLayout.LayoutParams(-1, -1));
        root.getViewTreeObserver().addOnPreDrawListener(() -> {
            placePeek();
            return true;
        });
        setContentView(root);
        applyLook();
        showTab(0);
        load();
    }

    @Override
    protected void onResume() {
        super.onResume();
        shown = this;
        handler.post(tick);
        if (tab == 3) buildStats();
    }

    @Override
    protected void onPause() {
        shown = null;
        handler.removeCallbacks(tick);
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        loader.shutdownNow();
        super.onDestroy();
    }

    @Override
    public void onBackPressed() {
        if (settings.getVisibility() == View.VISIBLE) {
            closeSettings();
        } else if (nowOpen) {
            closeNow();
        } else if (openSongs != null) {
            closeList();
        } else if (searching) {
            closeSearch();
        } else {
            super.onBackPressed();
        }
    }

    // ---- the music of the phone ----

    private boolean mayRead() {
        if (Environment.isExternalStorageManager()) return true;
        String p = Build.VERSION.SDK_INT >= 33 ? Manifest.permission.READ_MEDIA_AUDIO : Manifest.permission.READ_EXTERNAL_STORAGE;
        if (checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED) return true;
        requestPermissions(new String[]{p}, 1);
        return false;
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] what, int[] granted) {
        if (granted.length > 0 && granted[0] == PackageManager.PERMISSION_GRANTED) load();
        else rows.empty("Memrium Endorphin may not read your music. Allow it in Settings › Apps › Memrium › Permissions.");
    }

    private void load() {
        if (!mayRead()) return;
        ContentResolver resolver = getContentResolver();
        loader.execute(() -> {
            List<Song> found = new ArrayList<>();
            String[] cols = {MediaStore.Audio.Media._ID, MediaStore.Audio.Media.TITLE, MediaStore.Audio.Media.ARTIST,
                    MediaStore.Audio.Media.ALBUM, MediaStore.Audio.Media.ALBUM_ID, MediaStore.Audio.Media.DURATION,
                    MediaStore.Audio.Media.TRACK, MediaStore.Audio.Media.RELATIVE_PATH, MediaStore.Audio.Media.DISPLAY_NAME,
                    MediaStore.Audio.Media.DATA};
            try (Cursor c = resolver.query(MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, cols,
                    MediaStore.Audio.Media.IS_MUSIC + " != 0", null, null)) {
                while (c != null && c.moveToNext()) {
                    String artist = c.getString(2);
                    if (artist == null || artist.equals("<unknown>")) artist = "";
                    String album = c.getString(3);
                    if (!song(nonNull(c.getString(7)), nonNull(c.getString(8)), artist, c.getLong(5))) continue;
                    Song song = new Song(c.getLong(0), nonNull(c.getString(1)), artist, nonNull(album), c.getLong(4),
                            c.getLong(5), c.getInt(6) % 1000);
                    song.path = nonNull(c.getString(9));
                    found.add(song);
                }
            } catch (Exception e) {
                // nothing to show then
            }
            found.sort((a, b) -> byName(a.title, b.title));
            handler.post(() -> {
                songs.clear();
                songs.addAll(found);
                loaded = true;
                showTab(tab);
            });
        });
    }

    /**
     * Whether a sound MediaStore calls music is a song: not a voice message or a short clip saved from a messenger (Telegram
     * keeps them beside the songs in Music/Telegram, untagged and named like 2_5224327759915944930.m4a), not a
     * ringtone, a notification sound or a recording.
     */
    static boolean song(String folder, String file, String artist, long ms) {
        String f = folder.toLowerCase(Locale.ROOT);
        for (String not : new String[]{"ringtones/", "notifications/", "alarms/", "recordings/", "voice recorder/", "call/",
                "sounds/", "android/media/"}) {
            if (f.startsWith(not) || f.contains("/" + not)) return false;
        }
        if (ms > 0 && ms < 15_000) return false;
        boolean messenger = f.contains("telegram") || f.contains("viber") || f.contains("whatsapp") || f.contains("signal");
        if (messenger && (artist.isEmpty() || ms < 20_000)) return false;
        // a messenger's own file names: digits and underscores, or what a voice tool wrote
        String name = file.replaceFirst("\\.[^.]*$", "");
        return !(artist.isEmpty() && (name.matches("[0-9_-]{8,}") || name.startsWith("tts_") || name.startsWith("voice_")));
    }

    private static String nonNull(String s) {
        return s == null ? "" : s;
    }

    private static final java.text.Collator NAMES = java.text.Collator.getInstance(new Locale("uk"));

    static {
        NAMES.setStrength(java.text.Collator.SECONDARY);
    }

    /** The order of the lists: numbers and signs (#) first, then the letters as Ukrainian (and English) sorts them. */
    static int byName(String a, String b) {
        boolean na = letter(a).equals("#"), nb = letter(b).equals("#");
        if (na != nb) return na ? -1 : 1;
        return NAMES.compare(a.trim(), b.trim());
    }

    /** The letter a name is filed under: its first letter, or # for a number or a sign. */
    static String letter(String name) {
        for (int i = 0; i < name.length(); ) {
            int c = name.codePointAt(i);
            if (Character.isLetter(c)) return new String(Character.toChars(Character.toUpperCase(c)));
            if (Character.isDigit(c)) return "#";
            i += Character.charCount(c);
        }
        return "#";
    }

    private static String artistOf(Song s) {
        return s.artist.isEmpty() ? "Unknown artist" : s.artist;
    }

    /** The artists of a song: "Каданов, Кононов" is two of them, each with the song on their page. */
    private static List<String> artistNames(Song s) {
        List<String> out = new ArrayList<>();
        for (String part : artistOf(s).split("\\s*[,;]\\s*")) {
            // (YouTube names its automatic channels "Artist - Topic")
            String n = part.trim().replaceAll("(?i)\\s+-\\s+topic$", "");
            if (!n.isEmpty() && !out.contains(n)) out.add(n);
        }
        if (out.isEmpty()) out.add(artistOf(s));
        return out;
    }

    // ---- the lists ----

    private void openSearch() {
        if (tab == 3) showTab(0);
        searching = true;
        searchRow.setVisibility(View.VISIBLE);
        searchField.requestFocus();
        android.view.inputmethod.InputMethodManager im = (android.view.inputmethod.InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
        if (im != null) im.showSoftInput(searchField, 0);
        rows.fill();
    }

    private void closeSearch() {
        searching = false;
        query = "";
        searchField.setText("");
        searchRow.setVisibility(View.GONE);
        android.view.inputmethod.InputMethodManager im = (android.view.inputmethod.InputMethodManager) getSystemService(INPUT_METHOD_SERVICE);
        if (im != null) im.hideSoftInputFromWindow(searchField.getWindowToken(), 0);
        if (openSongs == null) rows.fill();
    }

    private void showTab(int t) {
        if (searching) closeSearch();
        tab = t;
        // the history is read again each time the page is opened
        if (t == 3) buildStats();
        openSongs = null;
        openTitle = null;
        artistPage = null;
        for (int i = 0; i < tabs.getChildCount(); i++) {
            TextView chip = (TextView) tabs.getChildAt(i);
            boolean on = i == t;
            chip.setBackground(on ? look.shape(look.accent, 18) : look.pressable(look.shape(look.bar, 18), 18));
            chip.setTextColor(on ? (look.dark ? 0xFF101114 : 0xFFFFFFFF) : look.ink);
        }
        back.setVisibility(View.GONE);
        list.setVisibility(t == 3 ? View.GONE : View.VISIBLE);
        stats.setVisibility(t == 3 ? View.VISIBLE : View.GONE);
        if (t != 3) rows.fill();
        enter(content, 0, look.dp(14));
    }

    /** A page coming in: from `dx`, `dy` away, fading up. */
    private void enter(View v, float dx, float dy) {
        v.animate().cancel();
        v.setAlpha(0f);
        v.setTranslationX(dx);
        v.setTranslationY(dy);
        v.animate().alpha(1f).translationX(0).translationY(0).setDuration(240).setInterpolator(new DecelerateInterpolator(2f)).start();
    }

    /** A press that gives: down a little, back with a spring. */
    private static void bounce(View v) {
        v.animate().cancel();
        v.animate().scaleX(0.82f).scaleY(0.82f).setDuration(80).setInterpolator(new DecelerateInterpolator())
                .withEndAction(() -> v.animate().scaleX(1f).scaleY(1f).setDuration(320).setInterpolator(new OvershootInterpolator(4f)).start())
                .start();
    }

    /** The whole player slides up from the small one (or the rest of the way, after a pull). */
    private void openNow() {
        if (nowOpen || MusicService.current() == null) return;
        nowOpen = true;
        now.animate().cancel();
        float h = root.getHeight();
        boolean pulled = now.getVisibility() == View.VISIBLE;
        if (!pulled) {
            now.setVisibility(View.VISIBLE);
            now.setTranslationY(h * 0.6f);
            now.setAlpha(0f);
        }
        long ms = pulled ? 160 + (long) (220 * Math.min(1, now.getTranslationY() / h)) : 340;
        now.animate().translationY(0).alpha(1f).setDuration(ms).setInterpolator(new DecelerateInterpolator(2.4f)).start();
        nowCoverBox.setScaleX(0.7f);
        nowCoverBox.setScaleY(0.7f);
        float scale = coverScale(MusicService.playing());
        nowCoverBox.animate().scaleX(scale).scaleY(scale).setStartDelay(60).setDuration(520).setInterpolator(new OvershootInterpolator(1.4f)).start();
        bigVinyl.settle();
        peekTo(1, 0, 200, new AccelerateInterpolator(1.5f));
    }

    private void closeNow() {
        if (!nowOpen) return;
        nowOpen = false;
        float h = root.getHeight(), from = now.getTranslationY();
        now.animate().cancel();
        now.animate().translationY(Math.max(h * 0.6f, from + h * 0.25f)).alpha(0f).setDuration(240)
                .setInterpolator(new AccelerateInterpolator(1.8f))
                .withEndAction(() -> {
                    if (nowOpen) return;
                    now.setVisibility(View.GONE);
                    now.setTranslationY(0);
                    now.setAlpha(1f);
                }).start();
        // the record comes back up from behind the small player
        peekTo(0, 140, 560, new OvershootInterpolator(1.3f));
    }

    /** The cover stands up while the song plays and steps back when it is paused; a record just turns or stops. */
    private float coverScale(boolean playing) {
        return vinylLook || playing ? 1f : 0.86f;
    }

    /** Pulling the small player (or its record) up brings the whole player up under the finger. */
    private final Swipe.Pull opening = new Swipe.Pull() {
        @Override
        public boolean wants(float dy) {
            return dy < 0 && !nowOpen && MusicService.current() != null;
        }

        @Override
        public void moved(float dy) {
            float h = root.getHeight();
            if (now.getVisibility() != View.VISIBLE) {
                now.animate().cancel();
                now.setVisibility(View.VISIBLE);
                now.setAlpha(1f);
                bigVinyl.settle();
            }
            now.setTranslationY(Math.max(0, Math.min(h, h + dy * 1.4f)));
            if (peekMove != null) peekMove.cancel();
            peek.drop = 1 - now.getTranslationY() / h;
            peek.invalidate();
        }

        @Override
        public void ended(float dy, float speed) {
            float h = root.getHeight(), density = getResources().getDisplayMetrics().density;
            if (dy < -h * 0.12f || speed < -0.5f * density) {
                openNow();
                return;
            }
            now.animate().cancel();
            now.animate().translationY(h).setDuration(220).setInterpolator(new AccelerateInterpolator(1.5f))
                    .withEndAction(() -> {
                        if (nowOpen) return;
                        now.setVisibility(View.GONE);
                        now.setTranslationY(0);
                    }).start();
            peekTo(0, 60, 460, new OvershootInterpolator(1.3f));
        }
    };

    /** Pulling the whole player down puts it away. */
    private final Swipe.Pull closing = new Swipe.Pull() {
        @Override
        public boolean wants(float dy) {
            return dy > 0 && nowOpen;
        }

        @Override
        public void moved(float dy) {
            now.animate().cancel();
            now.setTranslationY(Math.max(0, dy));
            if (peekMove != null) peekMove.cancel();
            peek.drop = 1 - 0.6f * Math.min(1, Math.max(0, dy) / root.getHeight());
            peek.invalidate();
        }

        @Override
        public void ended(float dy, float speed) {
            float density = getResources().getDisplayMetrics().density;
            if (dy > now.getHeight() * 0.18f || speed > 0.5f * density) {
                closeNow();
                return;
            }
            now.animate().translationY(0).setDuration(320).setInterpolator(new OvershootInterpolator(1.1f)).start();
            peekTo(1, 0, 200, new DecelerateInterpolator());
        }
    };

    /** Sinks the peeking record behind the small player (1) or brings it up (0). */
    private void peekTo(float drop, long delay, long ms, android.animation.TimeInterpolator how) {
        if (peekMove != null) peekMove.cancel();
        peekMove = android.animation.ValueAnimator.ofFloat(peek.drop, drop);
        peekMove.setStartDelay(delay);
        peekMove.setDuration(ms);
        peekMove.setInterpolator(how);
        peekMove.addUpdateListener(a -> {
            peek.drop = (float) a.getAnimatedValue();
            peek.invalidate();
        });
        peekMove.start();
    }

    /** Keeps the peeking record standing on the small player's top edge, wherever the bar is. */
    private void placePeek() {
        if (peek.getVisibility() != View.VISIBLE) return;
        float top = column.getTop() + bar.getTop() + bar.getTranslationY();
        peek.setTranslationY(top - peek.getHeight());
        peek.setAlpha(bar.getAlpha());
    }

    /** Cover or record, as Settings says. */
    private void applyLook() {
        nowCover.setVisibility(vinylLook ? View.GONE : View.VISIBLE);
        bigVinyl.setVisibility(vinylLook ? View.VISIBLE : View.GONE);
        boolean peeking = vinylLook && bar.getVisibility() == View.VISIBLE;
        if (peeking && peek.getVisibility() != View.VISIBLE) {
            peek.drop = 1;
            peek.setVisibility(View.VISIBLE);
            if (!nowOpen) peekTo(0, 120, 600, new OvershootInterpolator(1.3f));
        }
        if (!peeking) peek.setVisibility(View.GONE);
        // the end of the list can scroll up past the record
        int under = peeking ? peek.getLayoutParams().height - peek.pad() : 0;
        list.setClipToPadding(false);
        list.setPadding(0, 0, 0, under);
        stats.setClipToPadding(false);
        stats.setPadding(0, 0, 0, under);
        float scale = coverScale(MusicService.playing());
        nowCoverBox.setScaleX(scale);
        nowCoverBox.setScaleY(scale);
    }

    // ---- Settings ----

    private View buildSettings() {
        settings = new FrameLayout(this);
        settings.setBackgroundColor(0x66000000);
        settings.setOnClickListener(v -> closeSettings());
        Swipe.Layout card = new Swipe.Layout(this, LinearLayout.VERTICAL);
        settingsCard = card;
        card.swipe = new Swipe(this, new Swipe.Pull() {
            @Override
            public boolean wants(float dy) {
                return dy > 0;
            }

            @Override
            public void moved(float dy) {
                card.setTranslationY(Math.max(0, dy));
            }

            @Override
            public void ended(float dy, float speed) {
                if (dy > card.getHeight() * 0.25f || speed > 0.5f * getResources().getDisplayMetrics().density) closeSettings();
                else card.animate().translationY(0).setDuration(260).setInterpolator(new OvershootInterpolator(1.1f)).start();
            }
        }, null);
        card.setClickable(true);
        GradientDrawable bg = new GradientDrawable();
        bg.setColor(look.page);
        float r = look.dp(26);
        bg.setCornerRadii(new float[]{r, r, r, r, 0, 0, 0, 0});
        card.setBackground(bg);
        card.setPadding(look.dp(18), look.dp(10), look.dp(18), look.dp(28));
        View grab = new View(this);
        grab.setBackground(look.shape(look.dark ? 0x40FFFFFF : 0x30000000, 3));
        LinearLayout.LayoutParams grl = new LinearLayout.LayoutParams(look.dp(38), look.dp(5));
        grl.gravity = Gravity.CENTER_HORIZONTAL;
        grl.bottomMargin = look.dp(12);
        card.addView(grab, grl);
        TextView title = look.bold("Settings", 22);
        title.setPadding(look.dp(4), 0, 0, 0);
        card.addView(title);
        TextView what = look.text("The player shows", 14, look.dim);
        what.setPadding(look.dp(4), look.dp(16), 0, look.dp(10));
        card.addView(what);
        LinearLayout pair = look.row();
        coverTile = lookTile(false);
        vinylTile = lookTile(true);
        LinearLayout.LayoutParams tl = new LinearLayout.LayoutParams(0, -2, 1);
        tl.setMargins(look.dp(4), 0, look.dp(4), 0);
        pair.addView(coverTile, tl);
        pair.addView(vinylTile, new LinearLayout.LayoutParams(tl));
        card.addView(pair);
        android.widget.Switch tinted = new android.widget.Switch(this);
        tinted.setText("Colours from the cover");
        tinted.setTextColor(look.ink);
        tinted.setTextSize(15);
        tinted.setChecked(coverButton);
        tinted.setPadding(look.dp(4), look.dp(18), look.dp(4), 0);
        ColorStateList thumb = new ColorStateList(new int[][]{{android.R.attr.state_checked}, {}}, new int[]{look.accent, 0xFFB4B6BE});
        tinted.setThumbTintList(thumb);
        tinted.setTrackTintList(thumb);
        tinted.setOnCheckedChangeListener((v, on) -> {
            coverButton = on;
            prefs.edit().putBoolean("cover_button", on).apply();
            Song s = MusicService.current();
            dyePlay(s == null ? null : covers.get(s.albumId));
        });
        card.addView(tinted, new LinearLayout.LayoutParams(-1, -2));
        settings.addView(card, new FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM));
        settings.setVisibility(View.GONE);
        return settings;
    }

    /** One way the player can look: a little picture of it (with the song that plays) and its name. */
    private LinearLayout lookTile(boolean vinyl) {
        LinearLayout tile = look.column();
        tile.setGravity(Gravity.CENTER_HORIZONTAL);
        tile.setPadding(look.dp(10), look.dp(16), look.dp(10), look.dp(14));
        View pic;
        if (vinyl) {
            tileVinyl = new Vinyl(this, look, true);
            tileVinyl.playing = true;
            tileVinyl.progress = 0.3f;
            pic = tileVinyl;
        } else {
            tileCover = new ImageView(this);
            rounded(tileCover, 12);
            pic = tileCover;
        }
        int side = look.dp(vinyl ? 118 : 100);
        LinearLayout.LayoutParams pl = new LinearLayout.LayoutParams(side, side);
        if (!vinyl) pl.setMargins(0, look.dp(9), 0, look.dp(9));
        tile.addView(pic, pl);
        TextView name = look.text(vinyl ? "Vinyl" : "Cover", 16, look.ink);
        name.setGravity(Gravity.CENTER);
        name.setPadding(0, look.dp(10), 0, look.dp(2));
        tile.addView(name);
        TextView about = look.text(vinyl ? "A record that turns while it plays" : "The album's cover, large", 12, look.dim);
        about.setGravity(Gravity.CENTER);
        tile.addView(about);
        tile.setOnClickListener(v -> {
            bounce(pic);
            chooseLook(vinyl);
        });
        return tile;
    }

    private void markTiles() {
        for (LinearLayout t : new LinearLayout[]{coverTile, vinylTile}) {
            boolean on = (t == vinylTile) == vinylLook;
            GradientDrawable d = look.shape(on ? (look.accent & 0x00FFFFFF) | 0x1F000000 : look.bar, 20);
            if (on) d.setStroke(look.dp(2), look.accent);
            t.setBackground(look.pressable(d, 20));
        }
    }

    private void chooseLook(boolean vinyl) {
        if (vinyl == vinylLook) return;
        vinylLook = vinyl;
        prefs.edit().putString("look", vinyl ? "vinyl" : "cover").apply();
        markTiles();
        applyLook();
    }

    private void openSettings() {
        Song s = MusicService.current();
        if (s == null && !songs.isEmpty()) s = songs.get(0);
        showCover(tileCover, s, 100);
        tileVinyl.setCover(s == null ? null : covers.get(s.albumId));
        markTiles();
        settings.setVisibility(View.VISIBLE);
        settings.setAlpha(0f);
        settings.animate().alpha(1f).setDuration(200).start();
        settingsCard.setTranslationY(look.dp(320));
        settingsCard.animate().translationY(0).setDuration(380).setInterpolator(new DecelerateInterpolator(2.4f)).start();
    }

    private void closeSettings() {
        settingsCard.animate().translationY(settingsCard.getHeight() + look.dp(20)).setDuration(220)
                .setInterpolator(new AccelerateInterpolator(1.6f)).start();
        settings.animate().alpha(0f).setDuration(240).withEndAction(() -> {
            settings.setVisibility(View.GONE);
            settingsCard.setTranslationY(0);
        }).start();
    }

    private void openList(String title, List<Song> of) {
        artistPage = null;
        openTitle = title;
        openSongs = of;
        backTitle.setText(title);
        back.setVisibility(View.VISIBLE);
        rows.fill();
        list.setSelection(0);
        enter(content, look.dp(48), 0);
        enter(back, look.dp(48), 0);
    }

    /** From the big player to the page of an artist: all their songs, as in Artists. */
    private void showArtist(String name) {
        List<Song> of = new ArrayList<>();
        for (Song s : songs) if (artistNames(s).contains(name)) of.add(s);
        if (of.isEmpty()) return;
        of.sort(Comparator.comparing((Song s) -> s.album.toLowerCase(Locale.ROOT)).thenComparingInt(s -> s.track));
        closeNow();
        showTab(2);
        openArtist(name, of);
    }

    /** An artist's page: who they are, their albums, then all their songs. */
    private void openArtist(String name, List<Song> of) {
        openList("Artists", of);
        artistPage = name;
        rows.fill();
        list.setSelection(0);
    }

    /** From the big player to the page of an album: its songs in track order, as in Albums. */
    private void showAlbum(long album, String name) {
        List<Song> of = new ArrayList<>();
        for (Song s : songs) if (s.albumId == album) of.add(s);
        if (of.isEmpty()) return;
        of.sort(Comparator.comparingInt((Song s) -> s.track).thenComparing(s -> s.title));
        closeNow();
        showTab(1);
        openList(name, of);
    }

    private void closeList() {
        artistPage = null;
        openSongs = null;
        openTitle = null;
        back.setVisibility(View.GONE);
        rows.fill();
        enter(content, -look.dp(48), 0);
    }

    private void playShuffled() {
        if (openSongs == null || openSongs.isEmpty()) return;
        MusicService.setShuffle(true);
        List<Song> mixed = new ArrayList<>(openSongs);
        Collections.shuffle(mixed);
        MusicService.play(this, mixed, 0);
    }

    /** What the list shows: songs, or albums or artists that open into their songs. */
    private final class Rows extends BaseAdapter implements SectionIndexer {
        private final List<Object> items = new ArrayList<>();
        /** The first letters down the list, where each starts, and which one each row is under. */
        private String[] sections = new String[0];
        private int[] starts = new int[0];
        private int[] under = new int[0];
        private final Map<Object, List<Song>> groups = new HashMap<>();
        private String emptyText;

        void empty(String why) {
            items.clear();
            emptyText = why;
            notifyDataSetChanged();
        }

        void fill() {
            items.clear();
            groups.clear();
            emptyText = null;
            if (searching && !query.isEmpty() && openSongs == null) {
                // names, album titles and songs are all asked in one go each (the matching is native)
                Map<String, List<Song>> allArtists = new LinkedHashMap<>();
                Map<Long, List<Song>> allAlbums = new LinkedHashMap<>();
                for (Song s : songs) {
                    for (String n : artistNames(s)) allArtists.computeIfAbsent(n, k -> new ArrayList<>()).add(s);
                    if (!s.album.isEmpty()) allAlbums.computeIfAbsent(s.albumId, k -> new ArrayList<>()).add(s);
                }
                Map<String, List<Song>> artists = new LinkedHashMap<>();
                List<String> artistKeys = new ArrayList<>(allArtists.keySet());
                for (int i : best(query, artistKeys)) artists.put(artistKeys.get(i), allArtists.get(artistKeys.get(i)));
                Map<Long, List<Song>> albums = new LinkedHashMap<>();
                List<Long> albumKeys = new ArrayList<>(allAlbums.keySet());
                List<String> albumNames = new ArrayList<>();
                for (Long k : albumKeys) albumNames.add(allAlbums.get(k).get(0).album);
                for (int i : best(query, albumNames)) albums.put(albumKeys.get(i), allAlbums.get(albumKeys.get(i)));
                List<Song> found = new ArrayList<>();
                List<String> lines = new ArrayList<>();
                for (Song s : songs) lines.add(s.title + " " + artistOf(s) + " " + s.album);
                for (int i : best(query, lines)) found.add(songs.get(i));
                if (!artists.isEmpty()) {
                    items.add(new Label("Artists"));
                    for (Map.Entry<String, List<Song>> e : artists.entrySet()) {
                        items.add(e.getKey());
                        groups.put(e.getKey(), e.getValue());
                    }
                }
                if (!albums.isEmpty()) {
                    items.add(new Label("Albums"));
                    for (List<Song> a : albums.values()) {
                        a.sort(Comparator.comparingInt((Song s) -> s.track).thenComparing(s -> s.title));
                        items.add(a);
                        groups.put(a, a);
                    }
                }
                if (!found.isEmpty()) {
                    items.add(new Label("Songs"));
                    items.addAll(found);
                }
                if (items.isEmpty()) emptyText = "Nothing found";
                index();
                notifyDataSetChanged();
                return;
            }
            if (openSongs != null && artistPage != null) {
                Map<Long, List<Song>> albums = new LinkedHashMap<>();
                for (Song s : openSongs) albums.computeIfAbsent(s.albumId, k -> new ArrayList<>()).add(s);
                items.add(new Hero(artistPage, openSongs, albums.size()));
                if (albums.size() > 1) {
                    items.add(new Label("Albums"));
                    for (List<Song> a : albums.values()) {
                        a.sort(Comparator.comparingInt((Song s) -> s.track).thenComparing(s -> s.title));
                        items.add(a);
                        groups.put(a, a);
                    }
                }
                items.add(new Label("Songs"));
                items.addAll(openSongs);
            } else if (openSongs != null) {
                items.addAll(openSongs);
            } else if (tab == 0) {
                items.addAll(songs);
            } else if (tab == 1) {
                Map<Long, List<Song>> albums = new LinkedHashMap<>();
                for (Song s : songs) albums.computeIfAbsent(s.albumId, k -> new ArrayList<>()).add(s);
                List<List<Song>> all = new ArrayList<>(albums.values());
                for (List<Song> a : all) a.sort(Comparator.comparingInt((Song s) -> s.track).thenComparing(s -> s.title));
                all.sort((a, b) -> {
                    int by = byName(artistOf(a.get(0)), artistOf(b.get(0)));
                    return by != 0 ? by : byName(a.get(0).album, b.get(0).album);
                });
                for (List<Song> a : all) {
                    items.add(a);
                    groups.put(a, a);
                }
            } else if (tab == 2) {
                Map<String, List<Song>> artists = new HashMap<>();
                for (Song s : songs) for (String n : artistNames(s)) artists.computeIfAbsent(n, k -> new ArrayList<>()).add(s);
                List<String> names = new ArrayList<>(artists.keySet());
                names.sort(MusicActivity::byName);
                for (String n : names) {
                    List<Song> of = artists.get(n);
                    of.sort(Comparator.comparing((Song s) -> s.album.toLowerCase(Locale.ROOT)).thenComparingInt(s -> s.track));
                    items.add(n);
                    groups.put(n, of);
                }
            }
            if (items.isEmpty()) emptyText = loaded ? "No music on this phone yet.\nSongs in Music or Download appear here." : "Looking for music…";
            index();
            notifyDataSetChanged();
            list.scheduleLayoutAnimation();
            // the scroller learns the new letters
            list.setFastScrollEnabled(false);
            list.setFastScrollEnabled(openSongs == null && items.size() > 12);
            list.setFastScrollAlwaysVisible(openSongs == null && items.size() > 12);
        }

        /** What a row is sorted by, as the list shows it. */
        private String sortedBy(Object o) {
            if (o instanceof Song) return ((Song) o).title;
            if (o instanceof String) return (String) o;
            if (o instanceof Hero || o instanceof Label) return "";
            @SuppressWarnings("unchecked") List<Song> a = (List<Song>) o;
            return artistOf(a.get(0));
        }

        private void index() {
            List<String> names = new ArrayList<>();
            List<Integer> at = new ArrayList<>();
            under = new int[items.size()];
            for (int i = 0; i < items.size(); i++) {
                String letter = letter(sortedBy(items.get(i)));
                if (names.isEmpty() || !names.get(names.size() - 1).equals(letter)) {
                    names.add(letter);
                    at.add(i);
                }
                under[i] = names.size() - 1;
            }
            sections = names.toArray(new String[0]);
            starts = new int[at.size()];
            for (int i = 0; i < starts.length; i++) starts[i] = at.get(i);
        }

        @Override
        public Object[] getSections() {
            return sections;
        }

        @Override
        public int getPositionForSection(int section) {
            if (starts.length == 0) return 0;
            return starts[Math.max(0, Math.min(section, starts.length - 1))];
        }

        @Override
        public int getSectionForPosition(int position) {
            if (under.length == 0) return 0;
            return under[Math.max(0, Math.min(position, under.length - 1))];
        }

        void tap(int i) {
            if (i >= items.size()) return;
            Object o = items.get(i);
            if (o instanceof Song) {
                List<Song> shown = new ArrayList<>();
                for (Object x : items) if (x instanceof Song) shown.add((Song) x);
                MusicService.play(MusicActivity.this, shown, shown.indexOf(o));
            } else if (o instanceof Hero || o instanceof Label) {
                return;
            } else if (o instanceof String) {
                openArtist((String) o, groups.get(o));
            } else {
                @SuppressWarnings("unchecked") List<Song> a = (List<Song>) o;
                openList(a.get(0).album.isEmpty() ? "Unknown album" : a.get(0).album, a);
            }
        }

        @Override
        public int getCount() {
            return emptyText != null ? 1 : items.size();
        }

        @Override
        public Object getItem(int i) {
            return i < items.size() ? items.get(i) : null;
        }

        @Override
        public long getItemId(int i) {
            return i;
        }

        @Override
        public boolean isEnabled(int i) {
            return emptyText == null && i < items.size() && !(items.get(i) instanceof Hero) && !(items.get(i) instanceof Label);
        }

        @Override
        public int getViewTypeCount() {
            return 4;
        }

        @Override
        public int getItemViewType(int i) {
            if (emptyText != null || i >= items.size()) return 3;
            Object o = items.get(i);
            return o instanceof Hero ? 1 : o instanceof Label ? 2 : 0;
        }

        @Override
        public View getView(int i, View old, ViewGroup parent) {
            if (emptyText != null) {
                TextView t = look.text(emptyText, 15, look.dim);
                t.setGravity(Gravity.CENTER);
                t.setPadding(look.dp(32), look.dp(80), look.dp(32), 0);
                return t;
            }
            Object o = items.get(i);
            if (o instanceof Hero) return hero((Hero) o);
            if (o instanceof Label) {
                TextView h = look.bold(((Label) o).text, 20);
                h.setPadding(look.dp(18), look.dp(22), look.dp(18), look.dp(6));
                return h;
            }
            Row r = old instanceof Row ? (Row) old : new Row();
            Song playing = MusicService.current();
            if (o instanceof Song) {
                Song s = (Song) o;
                boolean inAlbum = openSongs != null && tab == 1;
                r.set(s, s.title, inAlbum ? artistOf(s) : artistOf(s) + (s.album.isEmpty() ? "" : " · " + s.album),
                        time(s.duration), playing != null && playing.id == s.id);
            } else {
                List<Song> of = groups.get(o);
                String n = of.size() + (of.size() == 1 ? " song" : " songs");
                if (o instanceof String) r.set(of.get(0), (String) o, n, "", false);
                else r.set(of.get(0), of.get(0).album.isEmpty() ? "Unknown album" : of.get(0).album, artistOf(of.get(0)) + " · " + n, "", false);
            }
            return r;
        }
    }

    /** The top of an artist's page: a round picture, the name, how much there is, and Play and Shuffle. */
    private View hero(Hero h) {
        LinearLayout col = look.column();
        col.setGravity(Gravity.CENTER_HORIZONTAL);
        col.setPadding(look.dp(18), look.dp(8), look.dp(18), look.dp(4));
        ImageView pic = new ImageView(this);
        int side = look.dp(168);
        pic.setOutlineProvider(new ViewOutlineProvider() {
            @Override
            public void getOutline(View view, Outline o) {
                o.setOval(0, 0, view.getWidth(), view.getHeight());
            }
        });
        pic.setClipToOutline(true);
        showCover(pic, h.songs.get(0), 168);
        col.addView(pic, new LinearLayout.LayoutParams(side, side));
        TextView name = look.bold(h.name, 28);
        name.setGravity(Gravity.CENTER);
        name.setPadding(0, look.dp(16), 0, look.dp(2));
        col.addView(name, new LinearLayout.LayoutParams(-1, -2));
        int n = h.songs.size();
        String about = n + (n == 1 ? " song" : " songs") + (h.albums > 0 ? " · " + h.albums + (h.albums == 1 ? " album" : " albums") : "");
        TextView sub = look.line(about, 14, look.dim);
        sub.setGravity(Gravity.CENTER);
        col.addView(sub, new LinearLayout.LayoutParams(-1, -2));
        LinearLayout buttons = look.row();
        buttons.setGravity(Gravity.CENTER);
        buttons.setPadding(0, look.dp(16), 0, 0);
        TextView play = pill("Play", true);
        play.setOnClickListener(v -> {
            MusicService.setShuffle(false);
            MusicService.play(this, h.songs, 0);
        });
        TextView mix = pill("Shuffle", false);
        mix.setOnClickListener(v -> {
            MusicService.setShuffle(true);
            List<Song> mixed = new ArrayList<>(h.songs);
            Collections.shuffle(mixed);
            MusicService.play(this, mixed, 0);
        });
        LinearLayout.LayoutParams bl = new LinearLayout.LayoutParams(0, look.dp(46), 1f);
        bl.setMargins(look.dp(5), 0, look.dp(5), 0);
        buttons.addView(play, bl);
        buttons.addView(mix, new LinearLayout.LayoutParams(bl));
        col.addView(buttons, new LinearLayout.LayoutParams(-1, -2));
        return col;
    }

    private TextView pill(String label, boolean main) {
        TextView b = look.text(label, 15, main ? (look.dark ? 0xFF101114 : 0xFFFFFFFF) : look.ink);
        b.setTypeface(b.getTypeface(), android.graphics.Typeface.BOLD);
        b.setGravity(Gravity.CENTER);
        b.setBackground(look.pressable(look.shape(main ? look.accent : look.bar, 23), 23));
        return b;
    }

    /** One line of the list: a cover, two lines of text and the length. */
    private final class Row extends LinearLayout {
        final ImageView cover = new ImageView(MusicActivity.this);
        final TextView title = look.line("", 16, look.ink);
        final TextView sub = look.line("", 13, look.dim);
        final TextView right = look.text("", 13, look.dim);
        final Eq eq = new Eq();

        Row() {
            super(MusicActivity.this);
            eq.setVisibility(View.GONE);
            setOrientation(HORIZONTAL);
            setGravity(Gravity.CENTER_VERTICAL);
            setPadding(look.dp(18), look.dp(7), look.dp(18), look.dp(7));
            setBackground(look.pressable(null, 0));
            rounded(cover, 8);
            FrameLayout art = new FrameLayout(MusicActivity.this);
            art.addView(cover, new FrameLayout.LayoutParams(-1, -1));
            art.addView(eq, new FrameLayout.LayoutParams(-1, -1));
            addView(art, new LayoutParams(look.dp(48), look.dp(48)));
            LinearLayout text = look.column();
            text.setPadding(look.dp(14), 0, look.dp(10), 0);
            text.addView(title);
            text.addView(sub);
            addView(text, new LayoutParams(0, -2, 1));
            addView(right);
        }

        void set(Song art, String t, String s, String r, boolean on) {
            title.setText(t);
            title.setTextColor(on ? look.accent : look.ink);
            eq.setVisibility(on ? View.VISIBLE : View.GONE);
            eq.invalidate();
            sub.setText(s);
            right.setText(r);
            showCover(cover, art, 48);
        }
    }

    private void rounded(View v, float radius) {
        v.setOutlineProvider(new ViewOutlineProvider() {
            @Override
            public void getOutline(View view, Outline o) {
                o.setRoundRect(0, 0, view.getWidth(), view.getHeight(), look.dp(radius));
            }
        });
        v.setClipToOutline(true);
    }

    /** Puts a cover that just arrived into the pictures under `group` that wait for it (the page stays as it is). */
    private void coverArrived(ViewGroup group, long album) {
        for (int i = 0; i < group.getChildCount(); i++) {
            View v = group.getChildAt(i);
            if (v instanceof ViewGroup) coverArrived((ViewGroup) v, album);
            else if (v instanceof ImageView && Long.valueOf(album).equals(v.getTag())) showCover((ImageView) v, songOfAlbum(album), 42);
        }
    }

    private Song songOfAlbum(long album) {
        for (Song s : songs) if (s.albumId == album) return s;
        return null;
    }

    /** The album's cover in `v`, or a note on a tinted plate while there is none (yet). */
    private void showCover(ImageView v, Song s, int dp) {
        v.setTag(s == null ? null : s.albumId);
        Bitmap b = s == null ? null : covers.get(s.albumId);
        if (b != null) {
            boolean wasPlaceholder = v.getScaleType() == ImageView.ScaleType.CENTER;
            v.setScaleType(ImageView.ScaleType.CENTER_CROP);
            v.setBackground(null);
            if (v.getDrawable() instanceof android.graphics.drawable.BitmapDrawable
                    && ((android.graphics.drawable.BitmapDrawable) v.getDrawable()).getBitmap() == b) return;
            v.setImageBitmap(b);
            if (wasPlaceholder) {
                // a cover that just arrived fades in
                v.setAlpha(0f);
                v.animate().alpha(1f).setDuration(220).start();
            }
            return;
        }
        v.setScaleType(ImageView.ScaleType.CENTER);
        v.setBackground(look.shape((look.accent & 0x00FFFFFF) | 0x33000000, 0));
        v.setImageDrawable(new Look.Glyph("music", look.accent, look.dp(dp * 0.45f)));
        if (s == null || noCover.contains(s.albumId) || !asked.add(s.albumId)) return;
        ContentResolver resolver = getContentResolver();
        final long album = s.albumId;
        final android.net.Uri uri = s.uri();
        final String path = s.path;
        // the other songs of the album: any of them may be the one that carries the picture
        final List<String> mates = new ArrayList<>();
        for (Song o : songs) if (o.albumId == album && o.path != null && !o.path.equals(path)) mates.add(o.path);
        loader.execute(() -> {
            // ours first (the same reader as on the computer, fast, and it never waits on the system); Android's
            // thumbnail only when ours finds nothing
            Bitmap got = ownCover(path, 320);
            if (got == null) {
                try {
                    got = resolver.loadThumbnail(uri, new Size(320, 320), null);
                } catch (Exception e) {
                    got = null;
                }
            }
            for (int i = 0; got == null && i < mates.size() && i < 6; i++) got = ownCover(mates.get(i), 320);
            if (got == null) android.util.Log.w("memrium", "no cover for album " + album + " (" + path + ")");
            final Bitmap done = got;
            handler.post(() -> {
                // (asked = on its way: a cover the cache let go of is asked for again when it is needed)
                asked.remove(album);
                if (done == null) {
                    noCover.add(album);
                    return;
                }
                covers.put(album, done);
                rows.notifyDataSetChanged();
                refreshPlayer();
                if (tab == 3) coverArrived(statsBox, album);
            });
        });
    }

    // ---- the player under the list ----

    private View buildBar() {
        Swipe.Layout pulled = new Swipe.Layout(this, LinearLayout.HORIZONTAL);
        pulled.setGravity(Gravity.CENTER_VERTICAL);
        pulled.swipe = new Swipe(this, opening, null);
        bar = pulled;
        bar.setPadding(look.dp(10), look.dp(8), look.dp(6), look.dp(8));
        bar.setBackground(look.pressable(look.shape(look.bar, 18), 18));
        barCover = new ImageView(this);
        rounded(barCover, 8);
        bar.addView(barCover, new LinearLayout.LayoutParams(look.dp(44), look.dp(44)));
        LinearLayout text = look.column();
        text.setPadding(look.dp(12), 0, look.dp(6), 0);
        barTitle = look.line("", 15, look.ink);
        barArtist = look.line("", 13, look.dim);
        text.addView(barTitle);
        text.addView(barArtist);
        bar.addView(text, new LinearLayout.LayoutParams(0, -2, 1));
        barPlay = look.button("play", "Play", v -> {
            bounce(v);
            MusicService.toggle();
        });
        bar.addView(barPlay, new LinearLayout.LayoutParams(look.dp(48), look.dp(48)));
        bar.addView(look.button("next", "Next", v -> {
            bounce(v);
            MusicService.next();
        }), new LinearLayout.LayoutParams(look.dp(48), look.dp(48)));
        bar.setOnClickListener(v -> openNow());
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(-1, -2);
        lp.setMargins(look.dp(10), look.dp(4), look.dp(10), look.dp(10));
        bar.setLayoutParams(lp);
        bar.setVisibility(View.GONE);
        return bar;
    }

    private View buildNow() {
        Swipe.Layout sheet = new Swipe.Layout(this, LinearLayout.VERTICAL);
        sheet.swipe = new Swipe(this, closing, null);
        now = sheet;
        now.setBackgroundColor(look.page);
        now.setClickable(true);
        now.setPadding(look.dp(24), look.dp(8), look.dp(24), look.dp(24));
        LinearLayout top = look.row();
        top.addView(look.button("down", "Close", v -> closeNow()), new LinearLayout.LayoutParams(look.dp(44), look.dp(44)));
        now.addView(top);
        nowCover = new ImageView(this);
        rounded(nowCover, 18);
        nowCover.setElevation(look.dp(8));
        FrameLayout coverBox = nowCoverBox = new FrameLayout(this) {
            @Override
            protected void onMeasure(int w, int h) {
                // a square as wide as the page allows, never taller than half the screen
                int side = Math.min(MeasureSpec.getSize(w), getResources().getDisplayMetrics().heightPixels / 2);
                int exact = MeasureSpec.makeMeasureSpec(side, MeasureSpec.EXACTLY);
                super.onMeasure(exact, exact);
            }
        };
        coverBox.addView(nowCover, new FrameLayout.LayoutParams(-1, -1));
        bigVinyl = new Vinyl(this, look, true);
        bigVinyl.setOnClickListener(v -> MusicService.toggle());
        bigVinyl.setContentDescription("Play or pause");
        coverBox.addView(bigVinyl, new FrameLayout.LayoutParams(-1, -1));
        LinearLayout.LayoutParams cl = new LinearLayout.LayoutParams(-2, -2);
        cl.gravity = Gravity.CENTER_HORIZONTAL;
        cl.topMargin = look.dp(16);
        now.addView(coverBox, cl);
        nowTitle = look.bold("", 22);
        nowTitle.setSingleLine(true);
        nowTitle.setEllipsize(TextUtils.TruncateAt.END);
        nowTitle.setPadding(0, look.dp(28), 0, look.dp(2));
        now.addView(nowTitle);
        // the artist and the album are two links: each goes to its own page
        LinearLayout names = look.row();
        nowArtist = look.line("", 16, look.dim);
        nowArtist.setSingleLine(true);
        nowArtist.setEllipsize(TextUtils.TruncateAt.END);
        nowArtist.setMaxWidth(getResources().getDisplayMetrics().widthPixels * 11 / 20);
        nowArtist.setOnClickListener(v -> {
            Song s = MusicService.current();
            if (s == null) return;
            List<String> who = artistNames(s);
            if (who.size() == 1) {
                showArtist(who.get(0));
                return;
            }
            // several artists: choose whose page
            android.widget.PopupMenu menu = new android.widget.PopupMenu(this, nowArtist);
            for (int i = 0; i < who.size(); i++) menu.getMenu().add(0, i, i, who.get(i));
            menu.setOnMenuItemClickListener(item -> {
                showArtist(who.get(item.getItemId()));
                return true;
            });
            menu.show();
        });
        nowDot = look.line(" · ", 16, look.dim);
        nowAlbum = look.line("", 16, look.dim);
        nowAlbum.setSingleLine(true);
        nowAlbum.setEllipsize(TextUtils.TruncateAt.END);
        nowAlbum.setOnClickListener(v -> {
            Song s = MusicService.current();
            if (s != null && !s.album.isEmpty()) showAlbum(s.albumId, s.album);
        });
        for (TextView link : new TextView[]{nowArtist, nowAlbum}) {
            link.setPadding(0, look.dp(6), 0, look.dp(6));
        }
        names.addView(nowArtist, new LinearLayout.LayoutParams(-2, -2));
        names.addView(nowDot, new LinearLayout.LayoutParams(-2, -2));
        names.addView(nowAlbum, new LinearLayout.LayoutParams(0, -2, 1f));
        now.addView(names);
        nowSeek = new Wave();
        LinearLayout.LayoutParams sl = new LinearLayout.LayoutParams(-1, look.dp(40));
        sl.topMargin = look.dp(20);
        now.addView(nowSeek, sl);
        LinearLayout times = look.row();
        times.setPadding(look.dp(2), 0, look.dp(2), 0);
        nowAt = look.text("0:00", 12, look.dim);
        nowLength = look.text("0:00", 12, look.dim);
        times.addView(nowAt, new LinearLayout.LayoutParams(0, -2, 1));
        times.addView(nowLength);
        now.addView(times);
        LinearLayout controls = look.row();
        controls.setGravity(Gravity.CENTER);
        nowShuffle = look.button("shuffle", "Shuffle", v -> {
            bounce(v);
            MusicService.setShuffle(!MusicService.shuffled());
            refreshPlayer();
        });
        nowRepeat = look.button("repeat", "Repeat", v -> {
            bounce(v);
            MusicService.cycleRepeat();
            refreshPlayer();
        });
        nowPlay = new ImageView(this);
        nowPlay.setScaleType(ImageView.ScaleType.CENTER);
        // the plate of Endorphin's icon, round (examples/jelly_disc.rs renders it with the icon renderer)
        int disc = getResources().getIdentifier("play_disc", "drawable", getPackageName());
        nowPlay.setBackground(disc != 0 ? getDrawable(disc) : look.shape(look.accent, 36));
        discArt = disc != 0 ? android.graphics.BitmapFactory.decodeResource(getResources(), disc) : null;
        discTone = 0;
        nowPlay.setContentDescription("Play");
        nowPlay.setOnClickListener(v -> {
            bounce(v);
            MusicService.toggle();
        });
        int small = look.dp(52);
        controls.addView(nowShuffle, new LinearLayout.LayoutParams(small, small));
        controls.addView(look.button("previous", "Previous", v -> {
            bounce(v);
            MusicService.previous();
        }), new LinearLayout.LayoutParams(small, small));
        // the picture is the disc and its shadow: a little larger than the disc itself
        LinearLayout.LayoutParams pl = new LinearLayout.LayoutParams(look.dp(80), look.dp(80));
        pl.setMargins(look.dp(14), 0, look.dp(14), 0);
        controls.addView(nowPlay, pl);
        controls.addView(look.button("next", "Next", v -> {
            bounce(v);
            MusicService.next();
        }), new LinearLayout.LayoutParams(small, small));
        controls.addView(nowRepeat, new LinearLayout.LayoutParams(small, small));
        LinearLayout.LayoutParams ctl = new LinearLayout.LayoutParams(-1, -2);
        ctl.topMargin = look.dp(18);
        now.addView(controls, ctl);
        now.setVisibility(View.GONE);
        return now;
    }

    /** Dyes the play button's disc in the colour of `cover` when Settings asks for it, else leaves it as drawn. */
    private void dyePlay(Bitmap cover) {
        int want = 0;
        if (coverButton && cover != null) {
            if (cover != tonedFrom) {
                tonedFrom = cover;
                Bitmap small = Bitmap.createScaledBitmap(cover, 48, 48, true).copy(Bitmap.Config.ARGB_8888, false);
                java.nio.ByteBuffer pixels = java.nio.ByteBuffer.allocate(small.getByteCount());
                small.copyPixelsToBuffer(pixels);
                tone = nativeTone(pixels.array());
            }
            want = tone;
        }
        if (want == discTone || discArt == null) return;
        discTone = want;
        nowSeek.invalidate();
        Bitmap dyed = want == 0 ? discArt : dye(discArt, want);
        // one colour fades into the next
        android.graphics.drawable.TransitionDrawable fade = new android.graphics.drawable.TransitionDrawable(new android.graphics.drawable.Drawable[]{
                last(nowPlay.getBackground()), new android.graphics.drawable.BitmapDrawable(getResources(), dyed)});
        fade.setCrossFadeEnabled(true);
        nowPlay.setBackground(fade);
        fade.startTransition(320);
    }

    /** What a background shows once its fade is over. */
    private static android.graphics.drawable.Drawable last(android.graphics.drawable.Drawable d) {
        return d instanceof android.graphics.drawable.TransitionDrawable ? ((android.graphics.drawable.TransitionDrawable) d).getDrawable(1) : d;
    }

    /** The disc in another colour: its shading stays, hue and strength move; the grey shadow is left alone. */
    private static Bitmap dye(Bitmap art, int colour) {
        int w = art.getWidth(), h = art.getHeight();
        int[] px = new int[w * h];
        art.getPixels(px, 0, w, 0, 0, w, h);
        float[] to = new float[3], mid = new float[3], c = new float[3];
        Color.colorToHSV(colour, to);
        Color.colorToHSV(px[h / 2 * w + w / 2], mid);
        float s = to[1] / Math.max(0.1f, mid[1]), v = to[2] / Math.max(0.1f, mid[2]);
        for (int i = 0; i < px.length; i++) {
            Color.colorToHSV(px[i], c);
            if (c[1] < 0.12f) continue;
            c[0] = to[0];
            c[1] = Math.min(1, c[1] * s);
            c[2] = Math.min(1, c[2] * v);
            px[i] = Color.HSVToColor(px[i] >>> 24, c);
        }
        return Bitmap.createBitmap(px, w, h, Bitmap.Config.ARGB_8888);
    }

    private long shownSong = -1;
    private boolean shownPlaying;

    private void refreshPlayer() {
        Song s = MusicService.current();
        if (s != null && bar.getVisibility() != View.VISIBLE) {
            // the small player rises from under the page
            bar.setVisibility(View.VISIBLE);
            bar.setTranslationY(look.dp(90));
            bar.setAlpha(0f);
            bar.animate().translationY(0).alpha(1f).setDuration(420).setInterpolator(new OvershootInterpolator(1.1f)).start();
            applyLook();
        } else if (s == null && bar.getVisibility() == View.VISIBLE) {
            bar.setVisibility(View.GONE);
            applyLook();
        }
        if (s == null) {
            now.setVisibility(View.GONE);
            nowOpen = false;
            return;
        }
        boolean on = MusicService.playing();
        if (on != shownPlaying || s.id != shownSong) {
            // the cover stands up while it plays and steps back when paused
            float scale = coverScale(on);
            nowCoverBox.animate().scaleX(scale).scaleY(scale).setStartDelay(0).setDuration(480)
                    .setInterpolator(new OvershootInterpolator(on ? 1.6f : 0.8f)).start();
        }
        if (s.id != shownSong && shownSong != -1) {
            // another song: its names slide in, its cover fades up
            for (View v : new View[]{barTitle, barArtist, nowTitle, nowArtist, nowDot, nowAlbum}) enter(v, look.dp(28), 0);
            nowCover.setAlpha(0.2f);
            nowCover.animate().alpha(1f).setDuration(360).start();
        }
        if (s.id != shownSong || on != shownPlaying) {
            shownSong = s.id;
            shownPlaying = on;
            barTitle.setText(s.title);
            barArtist.setText(artistOf(s));
            nowTitle.setText(s.title);
            nowArtist.setText(artistOf(s));
            nowDot.setVisibility(s.album.isEmpty() ? View.GONE : View.VISIBLE);
            nowAlbum.setVisibility(s.album.isEmpty() ? View.GONE : View.VISIBLE);
            nowAlbum.setText(s.album);
            nowLength.setText(time(s.duration));
            nowSeek.max = Math.max(1, s.duration);
            barPlay.setImageDrawable(new Look.Glyph(on ? "pause" : "play", look.ink, look.dp(22)));
            barPlay.setContentDescription(on ? "Pause" : "Play");
            nowPlay.setImageDrawable(new Look.Glyph(on ? "pause" : "play", 0xFFFFFFFF, look.dp(30)));
            nowPlay.setContentDescription(on ? "Pause" : "Play");
            rows.notifyDataSetChanged();
        }
        showCover(barCover, s, 44);
        showCover(nowCover, s, 300);
        Bitmap art = covers.get(s.albumId);
        bigVinyl.setCover(art);
        peek.setCover(art);
        dyePlay(art);
        float played = MusicService.position() / (float) Math.max(1, s.duration);
        for (Vinyl v : new Vinyl[]{bigVinyl, peek}) {
            if (v.playing != on) v.invalidate();
            v.playing = on;
            v.progress = played;
        }
        int on1 = look.accent, off = look.dim;
        nowShuffle.setImageDrawable(new Look.Glyph("shuffle", MusicService.shuffled() ? on1 : off, look.dp(22)));
        int r = MusicService.repeating();
        nowRepeat.setImageDrawable(new Look.Glyph(r == MusicService.REPEAT_ONE ? "repeat-one" : "repeat",
                r == MusicService.REPEAT_OFF ? off : on1, look.dp(22)));
        nowSeek.playing = on;
        if (!seeking) {
            long at = MusicService.position();
            nowSeek.at = at;
            nowAt.setText(time(at));
        }
        nowSeek.invalidate();
    }

    static String time(long ms) {
        long s = Math.max(0, ms) / 1000;
        return s >= 3600 ? String.format(Locale.ROOT, "%d:%02d:%02d", s / 3600, s / 60 % 60, s % 60)
                : String.format(Locale.ROOT, "%d:%02d", s / 60, s % 60);
    }

    // ---- Statistics ----

    static String duration(long ms) {
        long min = ms / 60000;
        if (min == 0) return ms > 0 ? "under a minute" : "0 min";
        return min < 60 ? min + " min" : min / 60 + " h " + min % 60 + " min";
    }

    private static String grouped(long n) {
        return String.format(Locale.ROOT, "%,d", n).replace(',', ' ');
    }

    private String spanTitle() {
        if (spanKind == 0) return MONTHS[spanMonth - 1] + " " + spanYear;
        if (spanKind == 1) return Integer.toString(spanYear);
        return "All time";
    }

    private void step(int by) {
        if (spanKind == 0) {
            int i = spanYear * 12 + spanMonth - 1 + by;
            spanYear = Math.floorDiv(i, 12);
            spanMonth = Math.floorMod(i, 12) + 1;
        } else if (spanKind == 1) {
            spanYear += by;
        }
        buildStats();
    }

    private boolean future(int by) {
        Calendar c = Calendar.getInstance();
        int y = c.get(Calendar.YEAR), m = c.get(Calendar.MONTH) + 1;
        if (spanKind == 0) return spanYear * 12 + spanMonth + by > y * 12 + m;
        return spanKind == 1 && spanYear + by > y;
    }

    private Song songNamed(String title, String artist) {
        for (Song s : songs) {
            if (s.title.equalsIgnoreCase(title) && s.artist.equalsIgnoreCase(artist)) return s;
        }
        return null;
    }

    private void buildStats() {
        statsBox.removeAllViews();
        // the span: month, year or all time
        LinearLayout kinds = look.row();
        String[] names = {"Month", "Year", "All time"};
        for (int i = 0; i < 3; i++) {
            final int k = i;
            TextView chip = look.text(names[i], 14, i == spanKind ? look.ink : look.dim);
            chip.setGravity(Gravity.CENTER);
            chip.setPadding(0, look.dp(7), 0, look.dp(7));
            chip.setBackground(i == spanKind ? look.shape(look.field, 14) : null);
            chip.setOnClickListener(v -> {
                Calendar c = Calendar.getInstance();
                if (k == 0 && spanKind != 0) spanMonth = spanYear == c.get(Calendar.YEAR) ? c.get(Calendar.MONTH) + 1 : 12;
                spanKind = k;
                buildStats();
            });
            kinds.addView(chip, new LinearLayout.LayoutParams(0, -2, 1));
        }
        kinds.setPadding(look.dp(3), look.dp(3), look.dp(3), look.dp(3));
        kinds.setBackground(look.shape(look.bar, 17));
        statsBox.addView(kinds);

        LinearLayout head = look.row();
        head.setPadding(0, look.dp(16), 0, look.dp(8));
        head.addView(look.bold(spanTitle(), 24), new LinearLayout.LayoutParams(0, -2, 1));
        if (spanKind != 2) {
            head.addView(look.button("back", "Before", v -> step(-1)), new LinearLayout.LayoutParams(look.dp(44), look.dp(44)));
            ImageView after = look.button("forward", "After", v -> step(1));
            after.setEnabled(!future(1));
            after.setAlpha(future(1) ? 0.3f : 1f);
            head.addView(after, new LinearLayout.LayoutParams(look.dp(44), look.dp(44)));
        }
        statsBox.addView(head);

        String report;
        try {
            report = nativeReport(Recorder.folder(this).getAbsolutePath(), spanKind, spanYear, spanMonth);
        } catch (Throwable e) {
            report = null;
        }
        long played = 0, listens = 0, days = 0, artistCount = 0;
        int firstYear = spanYear;
        long[] bars = new long[0];
        List<String[]> tracks = new ArrayList<>(), artists = new ArrayList<>();
        for (String line : report == null ? new String[0] : report.split("\n")) {
            String[] f = line.split("\t", -1);
            switch (f[0]) {
                case "all":
                    played = Long.parseLong(f[1]);
                    listens = Long.parseLong(f[2]);
                    days = Long.parseLong(f[3]);
                    artistCount = Long.parseLong(f[4]);
                    firstYear = Integer.parseInt(f[5]);
                    break;
                case "bars":
                    bars = new long[f.length - 1];
                    for (int i = 1; i < f.length; i++) bars[i - 1] = Long.parseLong(f[i]);
                    break;
                case "track":
                    tracks.add(f);
                    break;
                case "artist":
                    artists.add(f);
                    break;
            }
        }

        if (played == 0) {
            TextView none = look.text(Recorder.on(this).exists()
                    ? "Nothing was played in " + (spanKind == 2 ? "the history" : spanTitle()) + " yet."
                    : "The listening history is off. Turn it on in Memrium Link: what you play here and in other players is then written down, on this phone only.", 15, look.dim);
            none.setPadding(0, look.dp(40), 0, 0);
            none.setGravity(Gravity.CENTER);
            statsBox.addView(none);
            return;
        }

        // the year in review, in one line
        if (spanKind == 1) {
            int busiest = 0;
            for (int i = 0; i < bars.length; i++) if (bars[i] > bars[busiest]) busiest = i;
            String line = "Your " + spanYear + " in music: " + duration(played)
                    + (artists.isEmpty() ? "" : ", most of all " + artists.get(0)[2])
                    + (bars.length == 12 ? ", busiest in " + MONTHS[busiest] : "");
            TextView review = look.text(line, 15, look.ink);
            review.setPadding(look.dp(16), look.dp(14), look.dp(16), look.dp(14));
            review.setBackground(look.shape((look.accent & 0x00FFFFFF) | 0x2A000000, 16));
            LinearLayout.LayoutParams rl = new LinearLayout.LayoutParams(-1, -2);
            rl.bottomMargin = look.dp(12);
            statsBox.addView(review, rl);
        }

        // four figures, two by two
        long[] counts = {played / 60000, listens, days, artistCount};
        String[][] figures = {
                {grouped(played / 60000), "minutes"},
                {grouped(listens), "listens"},
                {grouped(days), days == 1 ? "day with music" : "days with music"},
                {grouped(artistCount), artistCount == 1 ? "artist" : "artists"}};
        for (int r = 0; r < 2; r++) {
            LinearLayout line = look.row();
            for (int c = 0; c < 2; c++) {
                LinearLayout card = look.column();
                card.setPadding(look.dp(16), look.dp(12), look.dp(16), look.dp(12));
                card.setBackground(look.shape(look.bar, 16));
                TextView figure = look.bold(figures[r * 2 + c][0], 24);
                card.addView(figure);
                // the figures count up to what they are
                final long target = counts[r * 2 + c];
                grow(60 + (r * 2 + c) * 70L, 800, a -> figure.setText(grouped(Math.round(target * (float) a.getAnimatedValue()))));
                card.addView(look.text(figures[r * 2 + c][1], 12, look.dim));
                LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, -2, 1);
                lp.setMargins(c == 0 ? 0 : look.dp(5), 0, c == 0 ? look.dp(5) : 0, look.dp(10));
                line.addView(card, lp);
            }
            statsBox.addView(line);
        }

        // time per day / month / year
        String[] labels = new String[bars.length];
        String[] tips = new String[bars.length];
        for (int i = 0; i < bars.length; i++) {
            if (spanKind == 0) {
                labels[i] = i == 0 || (i + 1) % 5 == 0 ? Integer.toString(i + 1) : "";
                tips[i] = (i + 1) + " " + MONTHS[spanMonth - 1];
            } else if (spanKind == 1) {
                labels[i] = MONTHS[i].substring(0, 1);
                tips[i] = MONTHS[i];
            } else {
                labels[i] = Integer.toString(firstYear + i);
                tips[i] = labels[i];
            }
        }
        Bars chart = new Bars(bars, labels, tips, spanKind == 0 ? "Per day" : spanKind == 1 ? "Per month" : "Per year");
        chart.setBackground(look.shape(look.bar, 16));
        LinearLayout.LayoutParams chl = new LinearLayout.LayoutParams(-1, look.dp(190));
        chl.bottomMargin = look.dp(18);
        statsBox.addView(chart, chl);

        // top songs and artists
        statsBox.addView(look.bold("Top songs", 18));
        for (int i = 0; i < Math.min(10, tracks.size()); i++) {
            String[] t = tracks.get(i);
            LinearLayout row = look.row();
            row.setPadding(0, look.dp(6), 0, look.dp(6));
            TextView rank = look.text(Integer.toString(i + 1), 13, look.dim);
            rank.setGravity(Gravity.CENTER);
            row.addView(rank, new LinearLayout.LayoutParams(look.dp(22), -2));
            ImageView art = new ImageView(this);
            rounded(art, 7);
            showCover(art, songNamed(t[3], t[4]), 42);
            row.addView(art, new LinearLayout.LayoutParams(look.dp(42), look.dp(42)));
            LinearLayout text = look.column();
            text.setPadding(look.dp(12), 0, look.dp(8), 0);
            TextView name = look.line(t[3], 15, look.ink);
            text.addView(name);
            text.addView(look.line(t[4].isEmpty() ? "Unknown artist" : t[4], 13, look.dim));
            row.addView(text, new LinearLayout.LayoutParams(0, -2, 1));
            long n = Long.parseLong(t[1]);
            row.addView(look.text(n + (n == 1 ? " play" : " plays") + "\n" + duration(Long.parseLong(t[2])), 12, look.dim));
            statsBox.addView(row);
        }
        TextView ta = look.bold("Top artists", 18);
        ta.setPadding(0, look.dp(18), 0, look.dp(4));
        statsBox.addView(ta);
        long best = artists.isEmpty() ? 1 : Math.max(1, Long.parseLong(artists.get(0)[1]));
        for (int i = 0; i < Math.min(10, artists.size()); i++) {
            String[] a = artists.get(i);
            long ms = Long.parseLong(a[1]);
            LinearLayout line = look.row();
            line.setPadding(0, look.dp(8), 0, look.dp(2));
            line.addView(look.line(a[2], 15, look.ink), new LinearLayout.LayoutParams(0, -2, 1));
            line.addView(look.text(duration(ms), 13, look.dim));
            statsBox.addView(line);
            statsBox.addView(new Meter((float) ms / best, i), new LinearLayout.LayoutParams(-1, look.dp(6)));
        }
    }

    /**
     * The seek line of the whole player: what was played is a wave that runs while the song plays and lies down flat
     * when it pauses (or while a finger holds it); the rest is a thin straight rail. A drag seeks when let go.
     */
    private final class Wave extends View {
        long max = 1, at;
        boolean playing;
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final android.graphics.Path path = new android.graphics.Path();
        private float rise, phase;
        private long last;

        Wave() {
            super(MusicActivity.this);
            paint.setStyle(Paint.Style.STROKE);
            paint.setStrokeCap(Paint.Cap.ROUND);
            paint.setStrokeJoin(Paint.Join.ROUND);
        }

        @Override
        public boolean onTouchEvent(MotionEvent e) {
            float edge = look.dp(6);
            float part = Math.max(0, Math.min(1, (e.getX() - edge) / (getWidth() - 2 * edge)));
            at = (long) (part * max);
            nowAt.setText(time(at));
            switch (e.getAction()) {
                case MotionEvent.ACTION_DOWN:
                    seeking = true;
                    getParent().requestDisallowInterceptTouchEvent(true);
                    break;
                case MotionEvent.ACTION_UP:
                    seeking = false;
                    MusicService.seekTo(at);
                    break;
                case MotionEvent.ACTION_CANCEL:
                    seeking = false;
                    break;
            }
            invalidate();
            return true;
        }

        @Override
        protected void onDraw(Canvas c) {
            long now = android.os.SystemClock.uptimeMillis();
            float dt = last == 0 ? 0 : Math.min(0.1f, (now - last) / 1000f);
            last = now;
            float target = playing && !seeking ? 1 : 0;
            rise += (target - rise) * Math.min(1, dt * 5);
            if (rise > 0.001f) phase = (float) ((phase + dt * 5 * rise) % (2 * Math.PI));
            float edge = look.dp(6), w = getWidth() - 2 * edge, cy = getHeight() / 2f;
            float stroke = look.dp(3.5f);
            float kx = edge + w * Math.max(0, Math.min(1, at / (float) max));
            float gap = look.dp(5);
            paint.setStrokeWidth(stroke);
            paint.setColor(look.line);
            paint.setAlpha(255);
            paint.setColor(look.dark ? 0x40FFFFFF : 0x33000000);
            if (kx + gap < edge + w) c.drawLine(kx + gap, cy, edge + w, cy, paint);
            // the wave: tapered at both ends so it leaves the start and meets the knob on the line
            float amp = look.dp(4.5f) * rise, length = look.dp(26), end = kx - gap - edge, calm = look.dp(10);
            path.reset();
            path.moveTo(edge, cy);
            for (float x = 0; x <= end; x += look.dp(1)) {
                float taper = Math.max(0, Math.min(1, Math.min(x / calm, (end - x) / calm)));
                path.lineTo(edge + x, cy + amp * taper * (float) Math.sin(x * 2 * Math.PI / length - phase));
            }
            paint.setColor(discTone != 0 ? discTone : look.accent);
            if (end > 0) c.drawPath(path, paint);
            // the knob: an upright pill, taller while held
            float kh = look.dp(seeking ? 26 : 20);
            paint.setStrokeWidth(look.dp(seeking ? 6 : 5));
            c.drawLine(kx, cy - kh / 2 + look.dp(3), kx, cy + kh / 2 - look.dp(3), paint);
            if (rise > 0.001f || target != rise) postInvalidateOnAnimation();
            else last = 0;
        }
    }

    /** Three bars dancing over the cover of the song that plays; still and low while it is paused. */
    private final class Eq extends View {
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private float rise;
        private long last;

        Eq() {
            super(MusicActivity.this);
            rounded(this, 8);
        }

        @Override
        protected void onDraw(Canvas c) {
            long now = android.os.SystemClock.uptimeMillis();
            float dt = last == 0 ? 0 : Math.min(0.1f, (now - last) / 1000f);
            last = now;
            boolean on = MusicService.playing();
            rise += ((on ? 1 : 0) - rise) * Math.min(1, dt * 6);
            c.drawColor(0x8C000000);
            float w = getWidth(), h = getHeight(), bw = w * 0.13f, gap = w * 0.09f;
            float x0 = (w - 3 * bw - 2 * gap) / 2, base = h * 0.72f, top = h * 0.30f;
            paint.setColor(0xFFFFFFFF);
            double t = now / 1000.0;
            double[] speed = {7.1, 9.3, 5.7};
            for (int i = 0; i < 3; i++) {
                float wave = (float) (0.5 + 0.5 * Math.sin(t * speed[i] + i * 1.9) * Math.sin(t * speed[i] * 0.37 + i));
                float level = 0.18f + rise * 0.82f * Math.abs(wave);
                float y = base - (base - top) * level;
                float x = x0 + i * (bw + gap);
                c.drawRoundRect(x, y, x + bw, base, bw / 2, bw / 2, paint);
            }
            if (on || rise > 0.01f) postInvalidateOnAnimation();
            else last = 0;
        }
    }

    /** A value going from 0 to 1 once: `each` is called with it on every frame. */
    private static void grow(long delay, long ms, ValueAnimator.AnimatorUpdateListener each) {
        ValueAnimator a = ValueAnimator.ofFloat(0f, 1f);
        a.setStartDelay(delay);
        a.setDuration(ms);
        a.setInterpolator(new DecelerateInterpolator(2f));
        a.addUpdateListener(each);
        a.start();
    }

    /** A bar of how much, against the most. */
    private final class Meter extends View {
        private final float part;
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private float shown;

        Meter(float part, int order) {
            super(MusicActivity.this);
            this.part = part;
            grow(200 + order * 60L, 700, a -> {
                shown = (float) a.getAnimatedValue();
                invalidate();
            });
        }

        @Override
        protected void onDraw(Canvas c) {
            float h = getHeight(), r = h / 2;
            paint.setColor(look.line);
            c.drawRoundRect(0, 0, getWidth(), h, r, r, paint);
            paint.setColor(look.accent);
            if (shown > 0) c.drawRoundRect(0, 0, Math.max(h, getWidth() * part * shown), h, r, r, paint);
        }
    }

    /** Time played per day, month or year; a touched bar says its figure. */
    private final class Bars extends View {
        private final long[] values;
        private final String[] labels, tips;
        private final String caption;
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        private int touched = -1;
        private float shown;

        Bars(long[] values, String[] labels, String[] tips, String caption) {
            super(MusicActivity.this);
            // the bars grow up from the floor, left ones first
            grow(80, 900, a -> {
                shown = (float) a.getAnimatedValue();
                invalidate();
            });
            this.values = values;
            this.labels = labels;
            this.tips = tips;
            this.caption = caption;
            paint.setTextAlign(Paint.Align.CENTER);
        }

        private float slot() {
            return (getWidth() - look.dp(24)) / (float) Math.max(1, values.length);
        }

        @Override
        public boolean onTouchEvent(MotionEvent e) {
            if (e.getAction() == MotionEvent.ACTION_UP || e.getAction() == MotionEvent.ACTION_CANCEL) {
                touched = -1;
            } else {
                getParent().requestDisallowInterceptTouchEvent(true);
                int i = (int) ((e.getX() - look.dp(12)) / slot());
                touched = i >= 0 && i < values.length ? i : -1;
            }
            invalidate();
            return true;
        }

        @Override
        protected void onDraw(Canvas c) {
            long most = 1;
            for (long v : values) most = Math.max(most, v);
            float slot = slot();
            float bw = Math.max(look.dp(2), Math.min(slot * 0.62f, look.dp(22)));
            float top = look.dp(34), base = getHeight() - look.dp(26);
            paint.setTextSize(look.dp(10));
            for (int i = 0; i < values.length; i++) {
                float cx = look.dp(12) + slot * (i + 0.5f);
                float own = Math.max(0, Math.min(1, shown * 1.6f - 0.6f * i / Math.max(1, values.length)));
                float h = (base - top) * values[i] / most * own;
                paint.setColor(values[i] > 0 ? look.accent : look.line);
                paint.setAlpha(values[i] > 0 && touched >= 0 && touched != i ? 150 : 255);
                if (values[i] > 0) {
                    float r = Math.min(bw / 2, look.dp(5));
                    c.drawRoundRect(new RectF(cx - bw / 2, base - Math.max(h, look.dp(3)), cx + bw / 2, base), r, r, paint);
                } else {
                    c.drawRect(cx - bw / 2, base - look.dp(2), cx + bw / 2, base, paint);
                }
                paint.setColor(i == touched ? look.ink : look.dim);
                c.drawText(labels[i], cx, getHeight() - look.dp(9), paint);
            }
            paint.setTextSize(look.dp(12));
            if (touched >= 0) {
                paint.setColor(look.ink);
                paint.setTextAlign(Paint.Align.CENTER);
                float cx = Math.max(look.dp(80), Math.min(getWidth() - look.dp(80), look.dp(12) + slot * (touched + 0.5f)));
                c.drawText(tips[touched] + ": " + duration(values[touched]), cx, look.dp(22), paint);
            } else {
                paint.setColor(look.dim);
                paint.setTextAlign(Paint.Align.LEFT);
                c.drawText(caption, look.dp(14), look.dp(22), paint);
                paint.setTextAlign(Paint.Align.CENTER);
            }
        }
    }
}
