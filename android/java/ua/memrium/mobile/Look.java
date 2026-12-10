package ua.memrium.mobile;

import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.Configuration;
import android.graphics.Canvas;
import android.graphics.ColorFilter;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.PixelFormat;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.os.Build;
import android.text.TextUtils;
import android.view.Gravity;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/** The browser's colours and small parts: flat "mono" surfaces, pills, the system's accent, line icons drawn here. */
final class Look {
    final Context context;
    final boolean dark;
    final int page, bar, field, ink, dim, line, accent;
    private final float density;

    Look(Context c) {
        context = c;
        density = c.getResources().getDisplayMetrics().density;
        dark = (c.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
        page = dark ? 0xFF15161A : 0xFFFFFFFF;
        bar = dark ? 0xFF1F2126 : 0xFFF3F4F6;
        field = dark ? 0xFF2D3037 : 0xFFFFFFFF;
        ink = dark ? 0xFFF1F2F4 : 0xFF17181B;
        dim = dark ? 0x99F1F2F4 : 0x9917181B;
        line = dark ? 0x22FFFFFF : 0x1A000000;
        accent = Build.VERSION.SDK_INT >= 31
                ? c.getColor(dark ? android.R.color.system_accent1_300 : android.R.color.system_accent1_600)
                : (dark ? 0xFF8AB4F8 : 0xFF2563C9);
    }

    int dp(float v) {
        return Math.round(v * density);
    }

    GradientDrawable shape(int color, float radius) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(color);
        d.setCornerRadius(radius * density);
        return d;
    }

    /** A background that shows presses, over `under` (or nothing). */
    Drawable pressable(Drawable under, float radius) {
        return new RippleDrawable(ColorStateList.valueOf(dark ? 0x33FFFFFF : 0x22000000), under, shape(0xFFFFFFFF, radius));
    }

    TextView text(String s, float size, int color) {
        TextView t = new TextView(context);
        t.setText(s);
        t.setTextSize(size);
        t.setTextColor(color);
        return t;
    }

    TextView line(String s, float size, int color) {
        TextView t = text(s, size, color);
        t.setSingleLine(true);
        t.setEllipsize(TextUtils.TruncateAt.END);
        return t;
    }

    TextView bold(String s, float size) {
        TextView t = text(s, size, ink);
        t.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        return t;
    }

    ImageView button(String glyph, String says, View.OnClickListener on) {
        ImageView v = new ImageView(context);
        v.setImageDrawable(new Glyph(glyph, ink, dp(22)));
        v.setScaleType(ImageView.ScaleType.CENTER);
        v.setContentDescription(says);
        v.setBackground(pressable(null, 22));
        v.setOnClickListener(on);
        return v;
    }

    LinearLayout row() {
        LinearLayout r = new LinearLayout(context);
        r.setOrientation(LinearLayout.HORIZONTAL);
        r.setGravity(Gravity.CENTER_VERTICAL);
        return r;
    }

    LinearLayout column() {
        LinearLayout r = new LinearLayout(context);
        r.setOrientation(LinearLayout.VERTICAL);
        return r;
    }

    /** A line icon on a 24 by 24 grid. */
    static final class Glyph extends Drawable {
        private final String name;
        private final int size;
        private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);

        Glyph(String name, int color, int size) {
            this.name = name;
            this.size = size;
            paint.setColor(color);
            paint.setStrokeWidth(2f);
            paint.setStrokeCap(Paint.Cap.ROUND);
            paint.setStrokeJoin(Paint.Join.ROUND);
            paint.setStyle(Paint.Style.STROKE);
        }

        @Override
        public int getIntrinsicWidth() {
            return size;
        }

        @Override
        public int getIntrinsicHeight() {
            return size;
        }

        private static Path closed(float... v) {
            Path p = lines(v);
            p.close();
            return p;
        }

        private static Path lines(float... v) {
            Path p = new Path();
            p.moveTo(v[0], v[1]);
            for (int i = 2; i + 1 < v.length; i += 2) p.lineTo(v[i], v[i + 1]);
            return p;
        }

        @Override
        public void draw(Canvas c) {
            c.save();
            c.translate(getBounds().left, getBounds().top);
            c.scale(getBounds().width() / 24f, getBounds().height() / 24f);
            switch (name) {
                case "back":
                    c.drawPath(lines(15, 5, 8, 12, 15, 19), paint);
                    break;
                case "forward":
                    c.drawPath(lines(9, 5, 16, 12, 9, 19), paint);
                    break;
                case "up":
                    c.drawPath(lines(5, 15, 12, 8, 19, 15), paint);
                    break;
                case "down":
                    c.drawPath(lines(5, 9, 12, 16, 19, 9), paint);
                    break;
                case "reload":
                    c.drawArc(5, 5, 19, 19, -20, 300, false, paint);
                    c.drawPath(lines(19, 4, 18.5f, 9.5f, 13, 9), paint);
                    break;
                case "close":
                    c.drawLine(6, 6, 18, 18, paint);
                    c.drawLine(18, 6, 6, 18, paint);
                    break;
                case "plus":
                    c.drawLine(12, 5, 12, 19, paint);
                    c.drawLine(5, 12, 19, 12, paint);
                    break;
                case "tabs":
                    c.drawRoundRect(4, 4, 20, 20, 4.5f, 4.5f, paint);
                    break;
                case "menu":
                    paint.setStyle(Paint.Style.FILL);
                    for (int x = 5; x <= 19; x += 7) c.drawCircle(x, 12, 1.8f, paint);
                    paint.setStyle(Paint.Style.STROKE);
                    break;
                case "search":
                    c.drawCircle(10.5f, 10.5f, 6, paint);
                    c.drawLine(15, 15, 20, 20, paint);
                    break;
                case "star":
                case "star-full": {
                    Path p = new Path();
                    for (int i = 0; i < 10; i++) {
                        double a = -Math.PI / 2 + i * Math.PI / 5;
                        float r = i % 2 == 0 ? 9f : 4.2f;
                        float x = 12 + (float) Math.cos(a) * r, y = 12.5f + (float) Math.sin(a) * r;
                        if (i == 0) p.moveTo(x, y);
                        else p.lineTo(x, y);
                    }
                    p.close();
                    if (name.equals("star-full")) {
                        paint.setStyle(Paint.Style.FILL_AND_STROKE);
                    }
                    c.drawPath(p, paint);
                    paint.setStyle(Paint.Style.STROKE);
                    break;
                }
                case "shield":
                case "shield-off": {
                    Path p = new Path();
                    p.moveTo(12, 3);
                    p.lineTo(19, 6);
                    p.lineTo(19, 11);
                    p.cubicTo(19, 16, 16, 19.5f, 12, 21);
                    p.cubicTo(8, 19.5f, 5, 16, 5, 11);
                    p.lineTo(5, 6);
                    p.close();
                    c.drawPath(p, paint);
                    if (name.equals("shield")) c.drawPath(lines(9, 12, 11.2f, 14.2f, 15.2f, 9.8f), paint);
                    else c.drawLine(4, 4, 20, 20, paint);
                    break;
                }
                case "globe":
                    c.drawCircle(12, 12, 8.5f, paint);
                    c.drawOval(8, 3.5f, 16, 20.5f, paint);
                    c.drawLine(3.5f, 12, 20.5f, 12, paint);
                    break;
                // the music player's
                case "play": {
                    paint.setStyle(Paint.Style.FILL_AND_STROKE);
                    c.drawPath(closed(8, 5, 19, 12, 8, 19), paint);
                    paint.setStyle(Paint.Style.STROKE);
                    break;
                }
                case "pause":
                    paint.setStyle(Paint.Style.FILL_AND_STROKE);
                    c.drawRoundRect(6.5f, 5, 9.5f, 19, 1, 1, paint);
                    c.drawRoundRect(14.5f, 5, 17.5f, 19, 1, 1, paint);
                    paint.setStyle(Paint.Style.STROKE);
                    break;
                case "next":
                case "previous": {
                    if (name.equals("previous")) c.scale(-1, 1, 12, 12);
                    paint.setStyle(Paint.Style.FILL_AND_STROKE);
                    c.drawPath(closed(5, 6, 14, 12, 5, 18), paint);
                    c.drawRoundRect(16.5f, 6, 18.5f, 18, 1, 1, paint);
                    paint.setStyle(Paint.Style.STROKE);
                    break;
                }
                case "shuffle":
                    c.drawPath(lines(3, 7, 7, 7, 15, 17, 20, 17), paint);
                    c.drawPath(lines(3, 17, 7, 17, 15, 7, 20, 7), paint);
                    c.drawPath(lines(17, 4, 20, 7, 17, 10), paint);
                    c.drawPath(lines(17, 14, 20, 17, 17, 20), paint);
                    break;
                case "repeat":
                case "repeat-one":
                    c.drawPath(lines(17, 3, 20, 6, 17, 9), paint);
                    c.drawPath(lines(4, 11, 4, 9, 6, 6, 20, 6), paint);
                    c.drawPath(lines(7, 21, 4, 18, 7, 15), paint);
                    c.drawPath(lines(20, 13, 20, 15, 18, 18, 4, 18), paint);
                    if (name.equals("repeat-one")) c.drawLine(12, 10, 12, 14, paint);
                    break;
                case "tune": {
                    // three sliders, their knobs at different places
                    float[] at = {15, 8.5f, 13};
                    for (int i = 0; i < 3; i++) {
                        float y = 6.5f + i * 5.5f, k = at[i];
                        c.drawLine(4, y, k - 2.3f, y, paint);
                        c.drawLine(k + 2.3f, y, 20, y, paint);
                        c.drawCircle(k, y, 2.3f, paint);
                    }
                    break;
                }
                case "music":
                    c.drawPath(lines(9, 18, 9, 5, 20, 3, 20, 16), paint);
                    c.drawCircle(6.5f, 18, 2.5f, paint);
                    c.drawCircle(17.5f, 16, 2.5f, paint);
                    break;
                case "chart":
                    c.drawLine(5, 20, 5, 12, paint);
                    c.drawLine(10, 20, 10, 6, paint);
                    c.drawLine(15, 20, 15, 10, paint);
                    c.drawLine(20, 20, 20, 4, paint);
                    break;
                case "check":
                    c.drawCircle(12, 12, 8.5f, paint);
                    c.drawPath(lines(8, 12.2f, 11, 15, 16.2f, 9.4f), paint);
                    break;
                case "mic":
                    c.drawRoundRect(9, 3, 15, 14, 3, 3, paint);
                    c.drawArc(6, 6, 18, 17.5f, 0, 180, false, paint);
                    c.drawLine(12, 17.5f, 12, 21, paint);
                    break;
                case "stop":
                    paint.setStyle(Paint.Style.FILL);
                    c.drawRoundRect(6, 6, 18, 18, 3, 3, paint);
                    paint.setStyle(Paint.Style.STROKE);
                    break;
                case "trash":
                    c.drawLine(4, 7, 20, 7, paint);
                    c.drawPath(lines(9, 7, 9, 4, 15, 4, 15, 7), paint);
                    c.drawPath(lines(6, 7, 7, 20, 17, 20, 18, 7), paint);
                    break;
                case "share":
                    c.drawCircle(6, 12, 2.6f, paint);
                    c.drawCircle(17, 6, 2.6f, paint);
                    c.drawCircle(17, 18, 2.6f, paint);
                    c.drawLine(8.4f, 10.8f, 14.7f, 7.2f, paint);
                    c.drawLine(8.4f, 13.2f, 14.7f, 16.8f, paint);
                    break;
                case "image":
                    c.drawRoundRect(4, 5, 20, 19, 3, 3, paint);
                    c.drawCircle(9, 10, 1.5f, paint);
                    c.drawPath(lines(5, 18, 11, 13, 14, 15.5f, 16.5f, 13.5f, 20, 16.5f), paint);
                    break;
                case "bold": {
                    Path b = new Path();
                    b.moveTo(8, 5);
                    b.lineTo(13, 5);
                    b.cubicTo(17.5f, 5, 17.5f, 12, 13, 12);
                    b.lineTo(8, 12);
                    b.moveTo(13, 12);
                    b.cubicTo(18.5f, 12, 18.5f, 19, 13, 19);
                    b.lineTo(8, 19);
                    b.lineTo(8, 5);
                    c.drawPath(b, paint);
                    break;
                }
                case "pin":
                case "pin-full": {
                    Path pin = closed(9, 4, 15, 4, 14, 10, 17, 14, 7, 14, 10, 10);
                    if (name.equals("pin-full")) {
                        paint.setStyle(Paint.Style.FILL_AND_STROKE);
                        c.drawPath(pin, paint);
                        paint.setStyle(Paint.Style.STROKE);
                    } else {
                        c.drawPath(pin, paint);
                    }
                    c.drawLine(12, 14, 12, 21, paint);
                    break;
                }
                default:
                    break;
            }
            c.restore();
        }

        @Override
        public void setAlpha(int alpha) {
            paint.setAlpha(alpha);
        }

        @Override
        public void setColorFilter(ColorFilter filter) {
            paint.setColorFilter(filter);
        }

        @Override
        public int getOpacity() {
            return PixelFormat.TRANSLUCENT;
        }
    }
}
