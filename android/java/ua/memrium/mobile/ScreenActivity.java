package ua.memrium.mobile;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.os.Bundle;
import android.util.Log;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewConfiguration;
import android.view.WindowInsets;
import android.view.WindowInsetsController;
import android.view.WindowManager;

import java.io.BufferedInputStream;
import java.io.DataInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.net.Socket;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.RejectedExecutionException;

/**
 * The phone as a second screen of the computer: shows the monitor the Memrium desktop made for it and sends the
 * touches back. A tap clicks, a finger that moves drags, a long press is the right button, two fingers scroll.
 *
 * The computer starts it over adb with a port (its own, reached at 127.0.0.1 through `adb reverse`) and a word that
 * proves it is us; the manifest asks for android.permission.DUMP, so that no ordinary program can start it. The
 * messages are those of the compositor's vmon.rs: a byte of kind, a little-endian length, the bytes.
 */
public class ScreenActivity extends Activity {
    private static final String TAG = "memrium-screen";
    private Screen screen;
    private Session session;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        WindowManager.LayoutParams p = getWindow().getAttributes();
        p.layoutInDisplayCutoutMode = WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_ALWAYS;
        getWindow().setAttributes(p);
        getWindow().setDecorFitsSystemWindows(false);
        open(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        open(intent);
    }

    private void open(Intent intent) {
        end();
        int port = intent.getIntExtra("port", 0);
        String word = intent.getStringExtra("word");
        if (port <= 0 || word == null) {
            finish();
            return;
        }
        screen = new Screen(this);
        session = new Session(port, word, screen);
        screen.session = session;
        setContentView(screen);
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        WindowInsetsController c = getWindow().getInsetsController();
        if (focused && c != null) {
            c.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
            c.hide(WindowInsets.Type.systemBars());
        }
    }

    /** Leaving the screen switches the monitor off on the computer. */
    @Override
    protected void onStop() {
        super.onStop();
        end();
        finish();
    }

    private void end() {
        if (session != null) session.close();
        session = null;
    }

    /** One connection to the computer. */
    private final class Session {
        private final int port;
        private final String word;
        private final Screen view;
        private final ExecutorService writer = Executors.newSingleThreadExecutor();
        private volatile Socket socket;
        private volatile boolean closed;
        private boolean started;

        Session(int port, String word, Screen view) {
            this.port = port;
            this.word = word;
            this.view = view;
        }

        void start(int width, int height) {
            if (started || closed) return;
            started = true;
            new Thread(() -> run(width, height), "second screen").start();
        }

        private void run(int width, int height) {
            try (Socket s = new Socket("127.0.0.1", port)) {
                socket = s;
                if (closed) return;
                s.setTcpNoDelay(true);
                s.getOutputStream().write((word + "\n").getBytes(StandardCharsets.US_ASCII));
                send('H', words(width, height));
                DataInputStream in = new DataInputStream(new BufferedInputStream(s.getInputStream(), 1 << 16));
                while (!closed) {
                    int kind = in.readUnsignedByte();
                    int length = Integer.reverseBytes(in.readInt());
                    if (length < 0 || length > 32 << 20) throw new IOException("a message of " + length + " bytes");
                    byte[] body = new byte[length];
                    in.readFully(body);
                    view.take(kind, ByteBuffer.wrap(body).order(ByteOrder.LITTLE_ENDIAN));
                    if (kind == 'F') send('A', new byte[0]);
                }
            } catch (IOException | RuntimeException e) {
                if (!closed) Log.w(TAG, "ended: " + e);
            }
            runOnUiThread(() -> {
                if (session == this) finish();
            });
        }

        /** From any thread. */
        void send(char kind, byte[] body) {
            try {
                writer.execute(() -> {
                    Socket s = socket;
                    if (s == null) return;
                    try {
                        OutputStream out = s.getOutputStream();
                        out.write(ByteBuffer.allocate(5 + body.length).order(ByteOrder.LITTLE_ENDIAN).put((byte) kind).putInt(body.length).put(body).array());
                    } catch (IOException e) {
                        close();
                    }
                });
            } catch (RejectedExecutionException ignored) {
                // closed meanwhile
            }
        }

        void close() {
            closed = true;
            writer.shutdown();
            Socket s = socket;
            if (s != null) {
                try {
                    s.close();
                } catch (IOException ignored) {
                }
            }
        }
    }

    private static byte[] words(int... values) {
        ByteBuffer b = ByteBuffer.allocate(values.length * 4).order(ByteOrder.LITTLE_ENDIAN);
        for (int v : values) b.putInt(v);
        return b.array();
    }

    /** The monitor's picture with the pointer on it. */
    private static final class Screen extends View {
        private static final int NOTHING = 0, PENDING = 1, DRAG = 2, SCROLL = 3, DONE = 4;
        Session session;
        private final Paint smooth = new Paint(Paint.FILTER_BITMAP_FLAG);
        private final int slop;
        // guarded by this
        private Bitmap picture, pointer;
        private Canvas onto;
        private int hotX, hotY, atX, atY;
        private boolean shown;
        // the monitor on the view
        private float zoom = 1, left, top;
        // the touch in progress
        private int state = NOTHING;
        private float startX, startY, lastX, lastY;
        private final Runnable longPress = () -> {
            if (state != PENDING) return;
            state = DONE;
            performHapticFeedback(HapticFeedbackConstants.LONG_PRESS);
            session.send('R', place(startX, startY));
        };

        Screen(Context context) {
            super(context);
            slop = ViewConfiguration.get(context).getScaledTouchSlop();
        }

        @Override
        protected void onSizeChanged(int w, int h, int oldW, int oldH) {
            if (w > 0 && h > 0) session.start(w, h);
        }

        void take(int kind, ByteBuffer b) {
            synchronized (this) {
                if (kind == 'M') {
                    picture = Bitmap.createBitmap(b.getInt(), b.getInt(), Bitmap.Config.ARGB_8888);
                    onto = new Canvas(picture);
                } else if (kind == 'C') {
                    int side = b.getInt();
                    hotX = b.getInt();
                    hotY = b.getInt();
                    int[] colours = new int[side * side];
                    b.asIntBuffer().get(colours);
                    pointer = Bitmap.createBitmap(colours, side, side, Bitmap.Config.ARGB_8888);
                } else if (kind == 'P') {
                    atX = b.getInt();
                    atY = b.getInt();
                    shown = b.getInt() != 0;
                }
            }
            if (kind == 'F') {
                int x = b.getInt(), y = b.getInt();
                b.getInt();
                b.getInt();
                Bitmap part = BitmapFactory.decodeByteArray(b.array(), 16, b.array().length - 16);
                synchronized (this) {
                    if (part != null && onto != null) onto.drawBitmap(part, x, y, null);
                }
            }
            postInvalidate();
        }

        @Override
        protected synchronized void onDraw(Canvas canvas) {
            canvas.drawColor(Color.BLACK);
            if (picture == null) return;
            zoom = Math.min(getWidth() / (float) picture.getWidth(), getHeight() / (float) picture.getHeight());
            left = (getWidth() - picture.getWidth() * zoom) / 2;
            top = (getHeight() - picture.getHeight() * zoom) / 2;
            canvas.translate(left, top);
            canvas.scale(zoom, zoom);
            canvas.drawBitmap(picture, 0, 0, smooth);
            if (shown && pointer != null) canvas.drawBitmap(pointer, atX - hotX, atY - hotY, smooth);
        }

        /** A point of the view as the monitor's, with room for more numbers after it. */
        private byte[] place(float x, float y, float... more) {
            ByteBuffer b = ByteBuffer.allocate(8 + more.length * 4).order(ByteOrder.LITTLE_ENDIAN);
            b.putFloat((x - left) / zoom).putFloat((y - top) / zoom);
            for (float v : more) b.putFloat(v);
            return b.array();
        }

        private void touch(int action, float x, float y) {
            byte[] at = place(x, y);
            session.send('T', ByteBuffer.allocate(12).order(ByteOrder.LITTLE_ENDIAN).putInt(action).put(at).array());
        }

        private static float middle(MotionEvent e, boolean across) {
            float sum = 0;
            for (int i = 0; i < e.getPointerCount(); i++) sum += across ? e.getX(i) : e.getY(i);
            return sum / e.getPointerCount();
        }

        @Override
        public boolean onTouchEvent(MotionEvent e) {
            switch (e.getActionMasked()) {
                case MotionEvent.ACTION_DOWN:
                    state = PENDING;
                    startX = lastX = e.getX();
                    startY = lastY = e.getY();
                    postDelayed(longPress, ViewConfiguration.getLongPressTimeout());
                    break;
                case MotionEvent.ACTION_POINTER_DOWN:
                    removeCallbacks(longPress);
                    if (state == DRAG) touch(3, lastX, lastY);
                    state = SCROLL;
                    lastX = middle(e, true);
                    lastY = middle(e, false);
                    break;
                case MotionEvent.ACTION_POINTER_UP:
                    // the fingers that stay do nothing until all are lifted
                    if (state == SCROLL && e.getPointerCount() <= 2) state = DONE;
                    break;
                case MotionEvent.ACTION_MOVE:
                    if (state == PENDING && Math.hypot(e.getX() - startX, e.getY() - startY) > slop) {
                        removeCallbacks(longPress);
                        state = DRAG;
                        touch(0, startX, startY);
                    }
                    if (state == DRAG) {
                        lastX = e.getX();
                        lastY = e.getY();
                        touch(1, lastX, lastY);
                    } else if (state == SCROLL) {
                        float x = middle(e, true), y = middle(e, false);
                        // the content follows the fingers
                        session.send('S', place(x, y, (lastX - x) / zoom, (lastY - y) / zoom));
                        lastX = x;
                        lastY = y;
                    }
                    break;
                case MotionEvent.ACTION_UP:
                case MotionEvent.ACTION_CANCEL:
                    removeCallbacks(longPress);
                    boolean cancelled = e.getActionMasked() == MotionEvent.ACTION_CANCEL;
                    if (state == PENDING && !cancelled) {
                        touch(0, startX, startY);
                        touch(2, startX, startY);
                    } else if (state == DRAG) {
                        touch(cancelled ? 3 : 2, e.getX(), e.getY());
                    }
                    state = NOTHING;
                    break;
                default:
                    break;
            }
            return true;
        }
    }
}
