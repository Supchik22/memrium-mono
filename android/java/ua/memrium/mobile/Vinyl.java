package ua.memrium.mobile;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapShader;
import android.graphics.Canvas;
import android.graphics.Matrix;
import android.graphics.Paint;
import android.graphics.RadialGradient;
import android.graphics.RectF;
import android.graphics.Shader;
import android.graphics.SweepGradient;
import android.os.SystemClock;
import android.view.View;

/**
 * A record that plays the song: black grooves, the album cover as its label, a light that stays where it is while the
 * record turns under it. It gathers speed when the song plays and runs down when it pauses. The big one has a tone arm
 * that swings onto the record and walks inwards with the song; the small one looks out from behind the player bar,
 * its lower half hidden (`peek`).
 */
final class Vinyl extends View {
    /** 33⅓ turns a minute, in degrees a second. */
    private static final float SPEED = 200f;

    private final Look look;
    private final boolean arm;
    /** Looking out from behind something under it: the centre sits below the bottom edge. */
    boolean peek;
    /** How far the peeking record has sunk out of sight: 0 up, 1 gone. */
    float drop;
    boolean playing;
    /** How much of the song has played, 0 to 1: where the arm is. */
    float progress;

    private Bitmap cover;
    private BitmapShader label;
    private final Matrix labelAt = new Matrix();
    /** The grooves and the light, which do not turn, drawn once for one radius. */
    private Bitmap disc;
    private int discRadius;
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.FILTER_BITMAP_FLAG);
    private final RectF box = new RectF();
    private float angle, spin, armAt;
    private long last;

    Vinyl(Context c, Look look, boolean arm) {
        super(c);
        this.look = look;
        this.arm = arm;
    }

    void setCover(Bitmap b) {
        if (b == cover) return;
        cover = b;
        label = b == null ? null : new BitmapShader(b, Shader.TileMode.CLAMP, Shader.TileMode.CLAMP);
        invalidate();
    }

    /** Shown at once in the state the song is in (no run-up). */
    void settle() {
        spin = playing ? 1 : 0;
        armAt = playing ? 1 : 0;
        invalidate();
    }

    /** The space the peeking record keeps below its centre for the shadow. */
    int pad() {
        return look.dp(10);
    }

    @Override
    protected void onDraw(Canvas c) {
        long now = SystemClock.uptimeMillis();
        float dt = last == 0 ? 0 : Math.min(0.05f, (now - last) / 1000f);
        last = now;
        float want = playing ? 1 : 0;
        // a turntable takes a moment to come up to speed, and longer to run down
        spin += (want - spin) * Math.min(1, dt * (playing ? 2.4f : 1.5f));
        if (spin < 0.002f && !playing) spin = 0;
        angle = (angle + dt * SPEED * spin) % 360f;
        armAt += (want - armAt) * Math.min(1, dt * 3.5f);
        if (Math.abs(want - armAt) < 0.002f) armAt = want;

        float w = getWidth(), h = getHeight();
        float r, cx, cy, side = Math.min(w, h);
        if (arm) {
            float ox = (w - side) / 2, oy = (h - side) / 2;
            r = side * 0.43f;
            cx = ox + side * 0.45f;
            cy = oy + side * 0.5f;
        } else if (peek) {
            int pad = pad();
            r = w / 2 - pad;
            float sink = look.dp(6);
            cx = w / 2;
            cy = h + sink + drop * (r + pad - sink);
        } else {
            r = side / 2 - pad();
            cx = w / 2;
            cy = h / 2;
        }
        if (r > 4) drawRecord(c, cx, cy, r);
        if (arm) drawArm(c, (w - side) / 2, (h - side) / 2, side);

        if (playing || spin > 0 || armAt != want) postInvalidateOnAnimation();
        else last = 0;
    }

    private void drawRecord(Canvas c, float cx, float cy, float r) {
        // the record lies a little above whatever is under it
        paint.setShader(null);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(0xFF111113);
        paint.setShadowLayer(r * 0.07f, 0, r * 0.035f, 0x77000000);
        c.drawCircle(cx, cy, r, paint);
        paint.clearShadowLayer();
        int ri = Math.round(r);
        if (disc == null || discRadius != ri) {
            disc = drawDisc(ri);
            discRadius = ri;
        }
        c.drawBitmap(disc, cx - ri, cy - ri, paint);

        // the label, turning with the record: the cover, or the icon's orange; the icon's three spokes and dot on it
        float lr = r * 92f / 232f;
        c.save();
        c.rotate(angle, cx, cy);
        if (label != null) {
            float s = 2 * lr / Math.min(cover.getWidth(), cover.getHeight());
            labelAt.setScale(s, s);
            labelAt.postTranslate(cx - cover.getWidth() * s / 2, cy - cover.getHeight() * s / 2);
            label.setLocalMatrix(labelAt);
            paint.setShader(label);
        } else {
            paint.setShader(new android.graphics.LinearGradient(cx - lr, cy - lr, cx + lr, cy + lr, 0xFFFFE49A, 0xFFFF9440,
                    Shader.TileMode.CLAMP));
        }
        c.drawCircle(cx, cy, lr, paint);
        paint.setShader(null);
        float sr = r * 84f / 232f;
        box.set(cx - sr, cy - sr, cx + sr, cy + sr);
        // on a cover the spokes are only a sheen, so the picture still shows
        paint.setColor(label != null ? 0x2EFFFFFF : 0x73FFFFFF);
        for (float a : new float[]{0, 120, 240}) c.drawArc(box, a - 10, 20, true, paint);
        paint.setColor(0xFFFFFFFF);
        paint.setShadowLayer(r * 0.01f, 0, r * 0.004f, 0x40000000);
        c.drawCircle(cx + r * 53f / 232f, cy, r * 11f / 232f, paint);
        paint.clearShadowLayer();
        c.restore();
        // the silver spindle
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(0xFFD6D9E0);
        c.drawCircle(cx, cy, Math.max(2, r * 9f / 232f), paint);
    }

    /**
     * The parts of the record that look the same however it is turned, as the app's icon draws them (examples/app_icons.rs,
     * player(): its 512 canvas has a record of radius 232): glossy black lit from the upper left, fine grooves, a shade
     * towards the rim, a bright rim, and two sharp wedges of light.
     */
    private Bitmap drawDisc(int r) {
        Bitmap b = Bitmap.createBitmap(2 * r, 2 * r, Bitmap.Config.ARGB_8888);
        Canvas c = new Canvas(b);
        Paint p = new Paint(Paint.ANTI_ALIAS_FLAG);
        float u = r / 232f;
        // the vinyl: lit from above the left shoulder
        p.setShader(new RadialGradient(r - 0.2f * r, r - 0.3f * r, 1.6f * r, 0xFF2A2A31, 0xFF0A0A0D, Shader.TileMode.CLAMP));
        c.drawCircle(r, r, r, p);
        p.setShader(null);
        // grooves: every third one brighter
        p.setStyle(Paint.Style.STROKE);
        p.setStrokeWidth(Math.max(1, 1.8f * u));
        int i = 0;
        for (float g = 112; g < 222; g += 7.5f, i++) {
            p.setColor(i % 3 == 0 ? 0x1FFFFFFF : 0x0FFFFFFF);
            c.drawCircle(r, r, g * u, p);
        }
        // the shade towards the rim, then the rim
        p.setStyle(Paint.Style.FILL);
        p.setShader(new RadialGradient(r, r, r, new int[]{0x00000000, 0x00000000, 0x61000000}, new float[]{0f, 0.5f, 1f},
                Shader.TileMode.CLAMP));
        c.drawCircle(r, r, r, p);
        p.setShader(null);
        p.setStyle(Paint.Style.STROKE);
        p.setStrokeWidth(Math.max(1, 4 * u));
        p.setColor(0x38FFFFFF);
        c.drawCircle(r, r, 228 * u, p);
        // two wedges of light, brightest across the middle of the grooves
        p.setStyle(Paint.Style.FILL);
        float lr = 228 * u;
        p.setShader(new RadialGradient(r, r, lr, new int[]{0x00FFFFFF, 0x00FFFFFF, 0x80FFFFFF, 0x2EFFFFFF, 0x00FFFFFF},
                new float[]{0f, 0.38f, 0.62f, 0.92f, 1f}, Shader.TileMode.CLAMP));
        RectF all = new RectF(r - lr, r - lr, r + lr, r + lr);
        c.drawArc(all, 16, 36, true, p);
        c.drawArc(all, 196, 36, true, p);
        return b;
    }

    /** The tone arm, pivoting from the top right corner of the square `side` at `ox`, `oy`. */
    private void drawArm(Canvas c, float ox, float oy, float side) {
        float px = ox + side * 0.92f, py = oy + side * 0.125f, len = side * 0.62f;
        // off the record when paused; on it, walking from the rim to the run-out as the song plays
        float on = 14f + 14f * Math.max(0, Math.min(1, progress));
        float turn = -3f + (on + 3f) * ease(armAt);
        paint.setShader(null);
        paint.setStyle(Paint.Style.FILL);
        // the base the arm turns on
        paint.setColor(0xFF2A2B30);
        paint.setShadowLayer(side * 0.02f, 0, side * 0.01f, 0x66000000);
        c.drawCircle(px, py, side * 0.06f, paint);
        paint.clearShadowLayer();

        c.save();
        c.rotate(turn, px, py);
        float tube = side * 0.017f;
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeCap(Paint.Cap.ROUND);
        paint.setStrokeWidth(tube);
        paint.setColor(0xFFCBCDD3);
        paint.setShadowLayer(side * 0.012f, side * 0.006f, side * 0.014f, 0x55000000);
        // the counterweight's stub, the tube, and the head bent in towards the record
        c.drawLine(px, py - side * 0.05f, px, py + len * 0.8f, paint);
        c.drawLine(px, py + len * 0.8f, px - side * 0.035f, py + len * 0.93f, paint);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(0xFF3A3B41);
        box.set(px - side * 0.07f, py - side * 0.11f, px + side * 0.03f, py - side * 0.055f);
        c.drawRoundRect(box, side * 0.012f, side * 0.012f, paint);
        // the cartridge
        c.rotate(18f, px - side * 0.035f, py + len * 0.93f);
        paint.setColor(0xFF26272C);
        box.set(px - side * 0.065f, py + len * 0.9f, px - side * 0.005f, py + len * 1.05f);
        c.drawRoundRect(box, side * 0.01f, side * 0.01f, paint);
        paint.clearShadowLayer();
        paint.setColor(0xFFFF9440);
        box.set(px - side * 0.055f, py + len * 0.96f, px - side * 0.015f, py + len * 0.99f);
        c.drawRoundRect(box, side * 0.005f, side * 0.005f, paint);
        c.restore();
        paint.setStrokeCap(Paint.Cap.BUTT);
        // the cap over the pivot
        paint.setColor(0xFF8E9098);
        c.drawCircle(px, py, side * 0.036f, paint);
        paint.setColor(0xFFB9BBC2);
        c.drawCircle(px, py, side * 0.014f, paint);
    }

    private static float ease(float t) {
        return t * t * (3 - 2 * t);
    }
}
