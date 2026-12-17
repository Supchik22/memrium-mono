package ua.memrium.mobile;

import android.content.Context;
import android.graphics.Rect;
import android.view.View;
import android.webkit.WebView;

/**
 * A page's WebView. With {@link #awake} set ("Always in front of the screen", per site) the page is told nothing of
 * the user going away: the browser left, the screen off, another tab, the keyboard in the address bar. The engine
 * learns these from the calls below, so there is no script for a page to notice.
 */
final class PageView extends WebView {
    private boolean awake;

    PageView(Context c) {
        super(c);
    }

    boolean awake() {
        return awake;
    }

    void awake(boolean on) {
        if (awake == on) return;
        awake = on;
        // what holds now is told again, the truth or not
        super.onWindowVisibilityChanged(on ? View.VISIBLE : getWindowVisibility());
        super.onWindowFocusChanged(on || hasWindowFocus());
        if (on) super.onResume();
    }

    @Override
    public void onPause() {
        if (!awake) super.onPause();
    }

    @Override
    protected void onWindowVisibilityChanged(int visibility) {
        super.onWindowVisibilityChanged(awake ? View.VISIBLE : visibility);
    }

    @Override
    public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(awake || focused);
    }

    @Override
    protected void onFocusChanged(boolean focused, int direction, Rect before) {
        if (awake && !focused) return;
        super.onFocusChanged(focused, direction, before);
    }
}
