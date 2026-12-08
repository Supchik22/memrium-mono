package ua.memrium.mobile;

import android.content.Context;
import android.view.MotionEvent;
import android.view.ViewConfiguration;
import android.widget.LinearLayout;

/**
 * Tells an up-or-down drag from a tap. The drag goes to a {@link Pull} as the distance from where the finger came down,
 * in screen pixels (the view may move under the finger), and at the end with the speed it left at.
 */
final class Swipe {
    interface Pull {
        /** Whether a drag that has started this way (`dy` above zero: down) is for this pull. */
        boolean wants(float dy);

        void moved(float dy);

        /** The finger is up: `speed` in pixels a millisecond, above zero down. A cancelled drag ends with 0, 0. */
        void ended(float dy, float speed);
    }

    private final Pull pull;
    private final Runnable tap;
    private final int slop;
    private float x0, y0, lastY, speed;
    private long lastT;
    private boolean moved;
    boolean dragging;

    Swipe(Context c, Pull pull, Runnable tap) {
        this.pull = pull;
        this.tap = tap;
        slop = ViewConfiguration.get(c).getScaledTouchSlop();
    }

    /** Takes one event; true while the touch is a drag. A tap is reported only when `mayTap` (no child took it). */
    boolean feed(MotionEvent e, boolean mayTap) {
        float x = e.getRawX(), y = e.getRawY();
        long t = e.getEventTime();
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                x0 = x;
                y0 = y;
                lastY = y;
                lastT = t;
                speed = 0;
                moved = false;
                dragging = false;
                break;
            case MotionEvent.ACTION_MOVE: {
                if (t > lastT) {
                    float v = (y - lastY) / (t - lastT);
                    speed = speed * 0.35f + v * 0.65f;
                    lastY = y;
                    lastT = t;
                }
                float dx = x - x0, dy = y - y0;
                if (!moved && Math.hypot(dx, dy) > slop) {
                    moved = true;
                    dragging = Math.abs(dy) > Math.abs(dx) && pull.wants(dy);
                }
                if (dragging) pull.moved(dy);
                break;
            }
            case MotionEvent.ACTION_UP:
                if (dragging) {
                    pull.ended(y - y0, t - lastT > 90 ? 0 : speed);
                } else if (!moved && mayTap && tap != null) {
                    tap.run();
                }
                dragging = false;
                return false;
            case MotionEvent.ACTION_CANCEL:
                if (dragging) pull.ended(0, 0);
                dragging = false;
                return false;
            default:
                break;
        }
        return dragging;
    }

    /** A row or column that can be pulled up or down from anywhere on it, its buttons included. */
    static final class Layout extends LinearLayout {
        Swipe swipe;

        Layout(Context c, int orientation) {
            super(c);
            setOrientation(orientation);
        }

        @Override
        public boolean onInterceptTouchEvent(MotionEvent e) {
            return swipe != null && swipe.feed(e, false);
        }

        @Override
        public boolean onTouchEvent(MotionEvent e) {
            if (swipe == null) return super.onTouchEvent(e);
            boolean was = swipe.dragging;
            boolean now = swipe.feed(e, false);
            if (!was && now) {
                // the press under the finger is not a click any more
                MotionEvent cancel = MotionEvent.obtain(e);
                cancel.setAction(MotionEvent.ACTION_CANCEL);
                super.onTouchEvent(cancel);
                cancel.recycle();
            }
            if (!was && !now) super.onTouchEvent(e);
            return true;
        }
    }
}
