package ua.memrium.mobile;

import android.graphics.Bitmap;
import android.os.Bundle;
import android.webkit.WebView;

/** One tab. Its WebView exists only once it has been shown, and is let go when many tabs are open. */
final class BrowserTab {
    static final String NEW = "memrium://new-tab";

    String url = NEW;
    String title = "";
    WebView web;
    /** what a WebView that was let go had, its history among it */
    Bundle state;
    Bitmap icon;
    boolean loading;
    int progress;
    /** the address last written into the history */
    String visited;
    /** opened by a page or from outside: "back" at its first page closes it */
    boolean child;
    boolean desktop;
    long used;
    /** the page's address as WebView's request threads may read it */
    volatile String page;

    boolean isNew() {
        return NEW.equals(url);
    }

    String name() {
        if (isNew()) return "New Tab";
        return title.isEmpty() ? url : title;
    }
}
