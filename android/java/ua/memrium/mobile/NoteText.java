package ua.memrium.mobile;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Typeface;
import android.graphics.drawable.BitmapDrawable;
import android.text.Editable;
import android.text.InputType;
import android.text.Layout;
import android.text.Spanned;
import android.text.TextWatcher;
import android.text.style.BackgroundColorSpan;
import android.text.style.ForegroundColorSpan;
import android.text.style.ImageSpan;
import android.text.style.RelativeSizeSpan;
import android.text.style.ReplacementSpan;
import android.text.style.StrikethroughSpan;
import android.text.style.StyleSpan;
import android.view.Gravity;
import android.view.MotionEvent;
import android.widget.EditText;
import java.io.File;
import java.io.RandomAccessFile;
import java.util.HashMap;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * The editor of a note: the text is the Markdown itself, shown formatted. Marks are hidden except on the caret's line,
 * checklist boxes tick at a press, a recording is a small player and a reminder a bell, as on the computer.
 */
final class NoteText extends EditText {
    interface Events {
        void changed();
        void play(File recording);
    }

    private final Look look;
    private final int accent;
    Events events;
    /** the folder the note's links start from */
    File dir = NoteFiles.root();
    /** the recording playing now */
    private File playing;
    private boolean busy, ready;
    private int caretLine = -1;
    private int[] eaten;
    private final Map<String, float[]> waves = new HashMap<>();
    private final Map<String, BitmapDrawable> pictures = new HashMap<>();

    NoteText(Context c, Look look) {
        super(c);
        this.look = look;
        accent = look.accent;
        setBackground(null);
        setTextColor(look.ink);
        setHintTextColor(look.dim);
        setHint("Write something");
        setTextSize(17);
        setLineSpacing(0, 1.15f);
        setGravity(Gravity.TOP | Gravity.START);
        setPadding(look.dp(20), look.dp(8), look.dp(20), look.dp(120));
        setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES | InputType.TYPE_TEXT_FLAG_AUTO_CORRECT);
        addTextChangedListener(new TextWatcher() {
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {
                eaten = null;
                if (busy || count != 1 || after != 0) return;
                // a box or a player is rubbed out whole
                Spanned text = (Spanned) s;
                for (Whole w : text.getSpans(start, start + 1, Whole.class)) {
                    int a = text.getSpanStart(w), b = text.getSpanEnd(w);
                    if (a <= start && start < b) eaten = new int[] {a, b - 1};
                }
            }

            public void onTextChanged(CharSequence s, int start, int before, int count) {
                if (busy) return;
                // (a keyboard may give the new line together with the word it was composing)
                if (count == before + 1 && start + count <= s.length() && count > 0 && s.charAt(start + count - 1) == '\n') newline = start + count - 1;
            }

            public void afterTextChanged(Editable e) {
                if (busy) return;
                busy = true;
                if (eaten != null && eaten[1] > eaten[0] && eaten[1] <= e.length()) e.delete(eaten[0], eaten[1]);
                if (newline >= 0) entered(e, newline);
                newline = -1;
                busy = false;
                restyle();
                if (events != null) events.changed();
            }
        });
        ready = true;
    }

    private int newline = -1;

    private static final Pattern LIST = Pattern.compile("^(\\s*)([-*+] \\[[ xX]\\] |[-*+] |> )");
    private static final Pattern CHECK = Pattern.compile("^(\\s*)[-*+] \\[([ xX])\\] ");

    /** Enter was pressed at `at`: lists go on, an empty item ends its list, and a time written becomes a reminder. */
    private void entered(Editable e, int at) {
        int from = lineStart(e, at);
        String line = e.subSequence(from, at).toString();
        Matcher m = LIST.matcher(line);
        if (!m.find()) return;
        if (m.end() == line.length()) {
            e.delete(from, at + 1);
            return;
        }
        at += settle(e, from, at);
        String prefix = m.group(2).contains("[") ? "- [ ] " : m.group(2);
        e.insert(at + 1, m.group(1) + prefix);
    }

    private static int lineStart(CharSequence s, int at) {
        while (at > 0 && s.charAt(at - 1) != '\n') at--;
        return at;
    }

    /** Makes the time in an unticked item a reminder; gives how much longer the line got. */
    private int settle(Editable e, int from, int to) {
        String line = e.subSequence(from, to).toString();
        Matcher m = CHECK.matcher(line);
        if (!m.find() || !m.group(2).equals(" ")) return 0;
        String words = Reminders.nativeRewrite(line.substring(m.end()));
        if (words == null) return 0;
        e.replace(from + m.end(), to, words);
        return m.end() + words.length() - line.length();
    }

    /** The line being written is done with (the note is left). */
    void settle() {
        Editable e = getText();
        int at = Math.max(0, getSelectionStart());
        int from = lineStart(e, at), to = at;
        while (to < e.length() && e.charAt(to) != '\n') to++;
        busy = true;
        int grew = settle(e, from, to);
        busy = false;
        if (grew != 0) {
            restyle();
            if (events != null) events.changed();
        }
    }

    void load(String text) {
        busy = true;
        setText(text);
        busy = false;
        caretLine = -1;
        restyle();
    }

    /** Puts a checklist box on the caret's line (in place of a heading's or a list's mark), or takes it off. */
    void toggleList() {
        Editable e = getText();
        int from = lineStart(e, Math.max(0, getSelectionStart()));
        CharSequence rest = e.subSequence(from, e.length());
        Matcher m = CHECK.matcher(rest);
        if (m.find()) {
            e.delete(from, from + m.end());
        } else if ((m = OTHER.matcher(rest)).find()) {
            e.replace(from + m.group(1).length(), from + m.end(), "- [ ] ");
        } else {
            e.insert(from, "- [ ] ");
        }
    }

    private static final Pattern OTHER = Pattern.compile("^([ \\t]*)(#{1,6} |[-*+] |> )");

    /** Makes the selection (or what is typed next) bold; a second press takes it back. */
    void bold() {
        int a = Math.min(getSelectionStart(), getSelectionEnd()), b = Math.max(getSelectionStart(), getSelectionEnd());
        Editable e = getText();
        boolean has = a >= 2 && b + 2 <= e.length() && e.subSequence(a - 2, a).toString().equals("**") && e.subSequence(b, b + 2).toString().equals("**");
        if (has) {
            e.delete(b, b + 2);
            e.delete(a - 2, a);
            return;
        }
        e.insert(b, "**");
        e.insert(a, "**");
        setSelection(a + 2, b + 2);
    }

    /** Puts a link (a recording, a picture) where the caret is. */
    void put(String link, boolean ownLine) {
        int at = Math.max(0, getSelectionStart());
        Editable e = getText();
        String before = at > 0 && !Character.isWhitespace(e.charAt(at - 1)) ? (ownLine ? "\n" : " ") : "";
        e.insert(at, before + link + (ownLine ? "\n" : " "));
    }

    void playing(File f) {
        playing = f;
        invalidate();
    }

    @Override
    protected void onSelectionChanged(int start, int end) {
        super.onSelectionChanged(start, end);
        if (ready && !busy && lineStart(getText(), Math.max(0, start)) != caretLine) post(this::restyle);
    }

    // ---- how it looks

    /** Spans of this class's own, taken off and put on anew. */
    private interface Mine {
    }

    /** A thing rubbed out whole. */
    private interface Whole {
    }

    private static final class Hide extends ReplacementSpan implements Mine {
        @Override
        public int getSize(Paint p, CharSequence t, int a, int b, Paint.FontMetricsInt fm) {
            if (fm != null) p.getFontMetricsInt(fm);
            return 0;
        }

        @Override
        public void draw(Canvas c, CharSequence t, int a, int b, float x, int top, int y, int bottom, Paint p) {
        }
    }

    private static final class Size extends RelativeSizeSpan implements Mine {
        Size(float s) {
            super(s);
        }
    }

    private static final class Face extends StyleSpan implements Mine {
        Face(int s) {
            super(s);
        }
    }

    private static final class Ink extends ForegroundColorSpan implements Mine {
        Ink(int c) {
            super(c);
        }
    }

    private static final class Marker extends BackgroundColorSpan implements Mine {
        Marker() {
            super(0x66FFC400);
        }
    }

    private static final class Struck extends StrikethroughSpan implements Mine {
    }

    private static final class Picture extends ImageSpan implements Mine, Whole {
        Picture(BitmapDrawable d) {
            super(d);
        }
    }

    /** The box of a checklist item, or the dot of a list's. */
    private final class Box extends ReplacementSpan implements Mine, Whole {
        final boolean check, done;

        Box(boolean check, boolean done) {
            this.check = check;
            this.done = done;
        }

        @Override
        public int getSize(Paint p, CharSequence t, int a, int b, Paint.FontMetricsInt fm) {
            if (fm != null) p.getFontMetricsInt(fm);
            return look.dp(check ? 34 : 20);
        }

        @Override
        public void draw(Canvas c, CharSequence t, int a, int b, float x, int top, int y, int bottom, Paint p) {
            float cy = y + (p.ascent() + p.descent()) / 2;
            Paint q = new Paint(Paint.ANTI_ALIAS_FLAG);
            if (!check) {
                q.setColor(look.ink);
                c.drawCircle(x + look.dp(6), cy, look.dp(3), q);
                return;
            }
            float r = look.dp(10), cx = x + r + 1;
            q.setStrokeWidth(look.dp(1.8f));
            q.setStrokeCap(Paint.Cap.ROUND);
            if (done) {
                q.setColor(accent);
                c.drawCircle(cx, cy, r, q);
                q.setColor(look.page);
                c.drawLine(cx - r * 0.45f, cy, cx - r * 0.1f, cy + r * 0.38f, q);
                c.drawLine(cx - r * 0.1f, cy + r * 0.38f, cx + r * 0.48f, cy - r * 0.32f, q);
            } else {
                q.setStyle(Paint.Style.STROKE);
                q.setColor(look.dim);
                c.drawCircle(cx, cy, r, q);
            }
        }
    }

    /** A recording's player (`file`) or a reminder's bell (`label`). */
    private final class Pill extends ReplacementSpan implements Mine, Whole {
        final File file;
        final String label;

        Pill(File file, String label) {
            this.file = file;
            this.label = label;
        }

        int width(Paint p) {
            if (file != null) return look.dp(180);
            Paint small = new Paint(p);
            small.setTextSize(p.getTextSize() * 0.82f);
            return (int) small.measureText("🔔 " + label) + look.dp(22);
        }

        @Override
        public int getSize(Paint p, CharSequence t, int a, int b, Paint.FontMetricsInt fm) {
            if (fm != null) p.getFontMetricsInt(fm);
            return width(p);
        }

        @Override
        public void draw(Canvas c, CharSequence t, int a, int b, float x, int top, int y, int bottom, Paint p) {
            float cy = y + (p.ascent() + p.descent()) / 2, h = p.getTextSize() * 0.8f;
            float w = width(p) - look.dp(4);
            Paint q = new Paint(Paint.ANTI_ALIAS_FLAG);
            q.setColor(accent);
            q.setAlpha(40);
            c.drawRoundRect(x, cy - h, x + w, cy + h, h, h, q);
            q.setAlpha(255);
            q.setTextSize(p.getTextSize() * 0.72f);
            float base = cy - (q.ascent() + q.descent()) / 2;
            if (file == null) {
                q.setTextSize(p.getTextSize() * 0.82f);
                c.drawText("🔔 " + label, x + look.dp(9), cy - (q.ascent() + q.descent()) / 2, q);
                return;
            }
            float s = look.dp(6), px = x + look.dp(13);
            if (file.equals(playing)) {
                c.drawRect(px - s * 0.7f, cy - s * 0.7f, px + s * 0.7f, cy + s * 0.7f, q);
            } else {
                Path tri = new Path();
                tri.moveTo(px - s * 0.6f, cy - s);
                tri.lineTo(px + s, cy);
                tri.lineTo(px - s * 0.6f, cy + s);
                tri.close();
                c.drawPath(tri, q);
            }
            float[] wave = wave(file);
            float left = x + look.dp(26), step = (w - look.dp(70)) / wave.length;
            for (int i = 0; i < wave.length; i++) {
                float bar = look.dp(1.5f) + wave[i] * (h * 1.3f);
                c.drawRoundRect(left + i * step, cy - bar / 2, left + i * step + step * 0.55f, cy + bar / 2, step, step, q);
            }
            long secs = Math.max(0, file.length() - 44) / 32000;
            q.setTextAlign(Paint.Align.RIGHT);
            c.drawText(String.format(java.util.Locale.ROOT, "%d:%02d", secs / 60, secs % 60), x + w - look.dp(9), base, q);
        }
    }

    /** How loud a recording (16 kHz, one channel) is along its length, 0 to 1, the quiet parts lifted. */
    private float[] wave(File f) {
        float[] had = waves.get(f.getPath() + f.length());
        if (had != null) return had;
        float[] out = new float[24];
        float most = 1;
        try (RandomAccessFile in = new RandomAccessFile(f, "r")) {
            long part = Math.max(0, in.length() - 44) / out.length / 2 * 2;
            byte[] data = new byte[(int) Math.min(part, 4096)];
            for (int i = 0; i < out.length && data.length > 1; i++) {
                in.seek(44 + i * part);
                int n = in.read(data);
                for (int k = 0; k + 1 < n; k += 2) out[i] = Math.max(out[i], Math.abs((short) (data[k] & 0xff | data[k + 1] << 8)));
                most = Math.max(most, out[i]);
            }
        } catch (java.io.IOException e) {
            // a recording not synced yet is a flat line
        }
        for (int i = 0; i < out.length; i++) out[i] = (float) Math.sqrt(out[i] / most);
        waves.put(f.getPath() + f.length(), out);
        return out;
    }

    private BitmapDrawable picture(File f) {
        String key = f.getPath() + f.lastModified();
        if (pictures.containsKey(key)) return pictures.get(key);
        int wide = getResources().getDisplayMetrics().widthPixels - look.dp(40);
        BitmapFactory.Options o = new BitmapFactory.Options();
        o.inJustDecodeBounds = true;
        BitmapFactory.decodeFile(f.getPath(), o);
        BitmapDrawable d = null;
        if (o.outWidth > 0) {
            o.inSampleSize = Math.max(1, o.outWidth / wide);
            o.inJustDecodeBounds = false;
            Bitmap b = BitmapFactory.decodeFile(f.getPath(), o);
            if (b != null) {
                d = new BitmapDrawable(getResources(), b);
                int w = Math.min(wide, b.getWidth() * 2), h = (int) ((long) w * b.getHeight() / b.getWidth());
                d.setBounds(0, 0, w, h);
            }
        }
        pictures.put(key, d);
        return d;
    }

    private static final Pattern HEAD = Pattern.compile("^(#{1,6}) ");
    private static final Pattern BULLET = Pattern.compile("^\\s*[-*+] ");
    private static final Pattern QUOTE = Pattern.compile("^> ?");
    private static final Pattern IMAGE = Pattern.compile("^!\\[[^\\]]*\\]\\(([^)]+)\\)\\s*$");
    private static final Pattern LINK = Pattern.compile("(?<!!)\\[([^\\]]*)\\]\\(([^)]+)\\)");
    private static final Pattern WHEN = Pattern.compile("@\\d{4}-\\d\\d-\\d\\d \\d\\d:\\d\\d");
    private static final Pattern PAIR = Pattern.compile("(\\*\\*|==|~~)(.+?)\\1");
    private static final Pattern TAG = Pattern.compile("(?<![\\w#])#[\\p{L}\\d_/-]*\\p{L}[\\p{L}\\d_/-]*");

    private void restyle() {
        Editable e = getText();
        for (Object s : e.getSpans(0, e.length(), Mine.class)) e.removeSpan(s);
        caretLine = lineStart(e, Math.max(0, getSelectionStart()));
        String text = e.toString();
        int from = 0;
        while (from <= text.length()) {
            int to = text.indexOf('\n', from);
            if (to < 0) to = text.length();
            style(e, text.substring(from, to), from, hasFocus() && from == caretLine);
            from = to + 1;
        }
    }

    private static void span(Editable e, Object what, int a, int b) {
        if (b > a) e.setSpan(what, a, b, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
    }

    private void mark(Editable e, int a, int b, boolean caret) {
        span(e, caret ? new Ink(look.dim) : new Hide(), a, b);
    }

    private void style(Editable e, String line, int at, boolean caret) {
        int end = at + line.length();
        Matcher m = IMAGE.matcher(line);
        if (m.find() && !caret) {
            BitmapDrawable d = picture(new File(dir, NoteFiles.decode(m.group(1))));
            if (d != null) {
                span(e, new Picture(d), at, end);
                return;
            }
        }
        if ((m = HEAD.matcher(line)).find()) {
            int n = m.group(1).length();
            span(e, new Size(n == 1 ? 1.55f : n == 2 ? 1.3f : 1.12f), at, end);
            span(e, new Face(Typeface.BOLD), at, end);
            mark(e, at, at + m.end(), caret);
        } else if ((m = CHECK.matcher(line)).find()) {
            boolean done = !m.group(2).equals(" ");
            span(e, new Box(true, done), at + m.group(1).length(), at + m.end());
            if (done) span(e, new Ink(look.dim), at + m.end(), end);
        } else if ((m = BULLET.matcher(line)).find()) {
            span(e, new Box(false, false), at + m.end() - 2, at + m.end());
        } else if ((m = QUOTE.matcher(line)).find()) {
            span(e, caret ? new Ink(look.dim) : new Ink(accent), at, at + m.end());
            span(e, new Face(Typeface.ITALIC), at, end);
        }
        m = PAIR.matcher(line);
        while (m.find()) {
            int a = at + m.start(2), b = at + m.end(2);
            span(e, m.group(1).equals("**") ? new Face(Typeface.BOLD) : m.group(1).equals("==") ? new Marker() : new Struck(), a, b);
            mark(e, at + m.start(), a, caret);
            mark(e, b, at + m.end(), caret);
        }
        m = TAG.matcher(line);
        while (m.find()) span(e, new Ink(accent), at + m.start(), at + m.end());
        m = LINK.matcher(line);
        while (m.find()) {
            String path = m.group(2);
            if (m.group(1).startsWith("Voice ") && path.endsWith(".wav")) {
                span(e, new Pill(new File(dir, NoteFiles.decode(path)), null), at + m.start(), at + m.end());
            } else {
                mark(e, at + m.start(), at + m.start(1), caret);
                span(e, new Ink(accent), at + m.start(1), at + m.end(1));
                mark(e, at + m.end(1), at + m.end(), caret);
            }
        }
        m = WHEN.matcher(line);
        while (m.find()) span(e, new Pill(null, Reminders.nativeLabel(m.group())), at + m.start(), at + m.end());
    }

    // ---- presses

    private Object target;
    private float downX, downY;

    /** The box or player under a point. */
    private Object under(float x, float y) {
        Layout l = getLayout();
        if (l == null) return null;
        x += getScrollX() - getTotalPaddingLeft();
        y += getScrollY() - getTotalPaddingTop();
        int row = l.getLineForVertical((int) y);
        Editable e = getText();
        for (Object s : e.getSpans(l.getLineStart(row), l.getLineEnd(row), Whole.class)) {
            int a = e.getSpanStart(s);
            if (l.getLineForOffset(a) != row) continue;
            float left = l.getPrimaryHorizontal(a);
            if (s instanceof Box && ((Box) s).check && x >= left - look.dp(14) && x < left + look.dp(34)) return s;
            if (s instanceof Pill && ((Pill) s).file != null && x >= left && x < left + look.dp(180)) return s;
        }
        return null;
    }

    @Override
    public boolean onTouchEvent(MotionEvent ev) {
        if (ev.getActionMasked() == MotionEvent.ACTION_DOWN) {
            target = under(ev.getX(), ev.getY());
            downX = ev.getX();
            downY = ev.getY();
            if (target != null) return true;
        } else if (target != null) {
            boolean moved = Math.hypot(ev.getX() - downX, ev.getY() - downY) > look.dp(12);
            if (ev.getActionMasked() == MotionEvent.ACTION_UP && !moved) press(target);
            if (ev.getActionMasked() != MotionEvent.ACTION_MOVE) target = null;
            return true;
        }
        return super.onTouchEvent(ev);
    }

    private void press(Object s) {
        if (s instanceof Pill) {
            if (events != null) events.play(((Pill) s).file);
            return;
        }
        Editable e = getText();
        int a = e.getSpanStart(s), open = e.toString().indexOf('[', a);
        if (a >= 0 && open >= 0) e.replace(open + 1, open + 2, ((Box) s).done ? " " : "x");
    }
}
