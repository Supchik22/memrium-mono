package ua.memrium.mobile;

import android.annotation.TargetApi;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.RecordingCanvas;
import android.graphics.RenderEffect;
import android.graphics.RenderNode;
import android.graphics.RuntimeShader;
import android.graphics.Shader;
import android.os.Build;
import android.view.View;
import android.view.ViewTreeObserver;
import android.widget.FrameLayout;

/**
 * Liquid glass for the browser's bottom panel (Android 12 and later). The page is recorded once into a render node
 * ({@link Source}) that renders into a layer; the pane under the panel draws that layer a second time, blurred, and
 * from Android 13 bent at the rim of a rounded slab by a shader. Nothing is read back: it all stays on the graphics card.
 */
final class Glass {
    static boolean possible() {
        return Build.VERSION.SDK_INT >= 31;
    }

    /** What lies under the glass: its children are drawn through a node the pane can draw too. */
    @TargetApi(31)
    static final class Source extends FrameLayout {
        final RenderNode node = new RenderNode("page");

        Source(Context c) {
            super(c);
            // the page is drawn once a frame, into a layer of its own, and both the window and the glass show that
            // layer: a WebView draws through a functor of Chromium's, which cannot be drawn twice in one frame (the
            // second copy lagged or went blank: the page flickered while it scrolled)
            node.setUseCompositingLayer(true, null);
        }

        @Override
        protected void dispatchDraw(Canvas canvas) {
            if (!canvas.isHardwareAccelerated() || getWidth() == 0) {
                super.dispatchDraw(canvas);
                return;
            }
            node.setPosition(0, 0, getWidth(), getHeight());
            RecordingCanvas into = node.beginRecording();
            try {
                super.dispatchDraw(into);
            } finally {
                node.endRecording();
            }
            canvas.drawRenderNode(node);
        }
    }

    /** The glass itself: a slab inset from the view's edges by `side` and `foot`, over what `source` shows there. */
    @TargetApi(31)
    static final class Pane extends View {
        private final Source source;
        private final Look look;
        private final RenderNode glass = new RenderNode("glass");
        private final int[] mine = new int[2], theirs = new int[2];
        private final int side, foot, radius;
        private int shapedWide, shapedTall;
        private final ViewTreeObserver.OnPreDrawListener follow = () -> {
            record();
            return true;
        };

        Pane(Look look, Source source, int side, int foot, int radius) {
            super(look.context);
            this.look = look;
            this.source = source;
            this.side = side;
            this.foot = foot;
            this.radius = radius;
        }

        /** It takes the size it is given and asks for none. */
        @Override
        protected void onMeasure(int wide, int tall) {
            setMeasuredDimension(MeasureSpec.getSize(wide), MeasureSpec.getMode(tall) == MeasureSpec.EXACTLY ? MeasureSpec.getSize(tall) : 0);
        }

        @Override
        protected void onAttachedToWindow() {
            super.onAttachedToWindow();
            getViewTreeObserver().addOnPreDrawListener(follow);
        }

        @Override
        protected void onDetachedFromWindow() {
            getViewTreeObserver().removeOnPreDrawListener(follow);
            super.onDetachedFromWindow();
        }

        /** Recorded anew before every frame the window draws; it asks for no frames of its own. */
        private void record() {
            int w = getWidth(), h = getHeight();
            if (w == 0 || h == 0) return;
            if (w != shapedWide || h != shapedTall) {
                shapedWide = w;
                shapedTall = h;
                glass.setPosition(0, 0, w, h);
                glass.setRenderEffect(effect(w, h));
                invalidate();
            }
            getLocationInWindow(mine);
            source.getLocationInWindow(theirs);
            RecordingCanvas into = glass.beginRecording();
            try {
                into.drawColor(look.page);
                into.translate(theirs[0] - mine[0], theirs[1] - mine[1]);
                into.drawRenderNode(source.node);
            } finally {
                glass.endRecording();
            }
        }

        private RenderEffect effect(int w, int h) {
            float blur = look.dp(Build.VERSION.SDK_INT >= 33 ? 9 : 18);
            RenderEffect soft = RenderEffect.createBlurEffect(blur, blur, Shader.TileMode.CLAMP);
            if (Build.VERSION.SDK_INT < 33) return soft;
            return Bend.over(soft, look, w / 2f, (h - foot) / 2f, w / 2f - side, (h - foot) / 2f, radius);
        }

        @Override
        protected void onDraw(Canvas canvas) {
            if (!canvas.isHardwareAccelerated() || !glass.hasDisplayList()) {
                canvas.drawColor(look.bar);
                return;
            }
            // before Android 13 there is no shader to cut the slab: the blur is clipped to it instead
            if (Build.VERSION.SDK_INT < 33) canvas.clipRect(side, 0, getWidth() - side, getHeight() - foot);
            canvas.drawRenderNode(glass);
        }
    }

    @TargetApi(33)
    private static final class Bend {
        private static final String CODE =
                "uniform shader img;\n"
                + "uniform float2 centre;\n"
                + "uniform float2 halfSize;\n"
                + "uniform float radius;\n"
                + "uniform float bezel;\n"
                + "uniform float bend;\n"
                + "uniform float4 tint;\n"
                + "uniform float px;\n"
                + "float box(float2 p) {\n"
                + "  float2 q = abs(p) - halfSize + radius;\n"
                + "  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - radius;\n"
                + "}\n"
                + "half4 main(float2 at) {\n"
                + "  float2 p = at - centre;\n"
                + "  float d = box(p);\n"
                // outside the slab: a soft shadow, the page itself shows through the rest
                + "  if (d > 0.5) {\n"
                + "    float s = clamp(1.0 - d / (10.0 * px), 0.0, 1.0);\n"
                + "    return half4(0.0, 0.0, 0.0, 0.22 * s * s);\n"
                + "  }\n"
                + "  float2 n = normalize(float2(box(p + float2(1.0, 0.0)) - box(p - float2(1.0, 0.0)),\n"
                + "                             box(p + float2(0.0, 1.0)) - box(p - float2(0.0, 1.0))) + 0.00001);\n"
                + "  float t = clamp(1.0 + d / bezel, 0.0, 1.0);\n"
                + "  float2 push = -n * t * t * bend;\n"
                + "  half3 c = half3(img.eval(at + push * 1.06).r, img.eval(at + push).g, img.eval(at + push * 0.94).b);\n"
                + "  half lum = dot(c, half3(0.299, 0.587, 0.114));\n"
                + "  c = mix(half3(lum), c, 1.35);\n"
                + "  c = mix(c, half3(tint.rgb), half(tint.a));\n"
                // light from above and to the left along the rim, a fainter answer opposite
                + "  float rim = clamp(1.0 + d / (1.6 * px), 0.0, 1.0);\n"
                + "  float lit = abs(dot(n, normalize(float2(-0.45, -0.9))));\n"
                + "  c += half3(rim * (0.10 + 0.55 * lit * lit));\n"
                + "  c += half3(0.07 * t * t * t);\n"
                + "  float a = clamp(0.5 - d, 0.0, 1.0);\n"
                + "  return half4(c * half(a), half(a));\n"
                + "}\n";

        static RenderEffect over(RenderEffect soft, Look look, float cx, float cy, float hw, float hh, float radius) {
            RuntimeShader s = new RuntimeShader(CODE);
            s.setFloatUniform("centre", cx, cy);
            s.setFloatUniform("halfSize", hw, hh);
            s.setFloatUniform("radius", Math.min(radius, Math.min(hw, hh)));
            s.setFloatUniform("bezel", look.dp(20));
            s.setFloatUniform("bend", look.dp(18));
            s.setFloatUniform("px", look.dp(100) / 100f);
            if (look.dark) s.setFloatUniform("tint", 0.08f, 0.085f, 0.10f, 0.52f);
            else s.setFloatUniform("tint", 1f, 1f, 1f, 0.50f);
            return RenderEffect.createChainEffect(RenderEffect.createRuntimeShaderEffect(s, "img"), soft);
        }
    }
}
