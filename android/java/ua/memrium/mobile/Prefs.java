package ua.memrium.mobile;

import android.content.Context;
import android.content.SharedPreferences;
import java.util.HashSet;
import java.util.Set;

/** The browser's settings. */
final class Prefs {
    private final SharedPreferences kept;

    Prefs(Context c) {
        kept = c.getSharedPreferences("web", Context.MODE_PRIVATE);
    }

    String search() {
        return kept.getString("search", "duckduckgo");
    }

    void search(String id) {
        kept.edit().putString("search", id).apply();
    }

    /** Empty: the new-tab page. */
    String home() {
        return kept.getString("home", "");
    }

    void home(String url) {
        kept.edit().putString("home", url).apply();
    }

    boolean restore() {
        return kept.getBoolean("restore", true);
    }

    void restore(boolean on) {
        kept.edit().putBoolean("restore", on).apply();
    }

    /** The bottom panel of liquid glass, the page passing under it. */
    boolean glass() {
        return kept.getBoolean("glass", false);
    }

    void glass(boolean on) {
        kept.edit().putBoolean("glass", on).apply();
    }

    boolean block() {
        return kept.getBoolean("block", true);
    }

    void block(boolean on) {
        kept.edit().putBoolean("block", on).apply();
    }

    /** Sites that are not told when the user goes away from them. */
    boolean awake(String host) {
        return kept.getStringSet("awake", new HashSet<>()).contains(host);
    }

    void awake(String host, boolean on) {
        Set<String> all = new HashSet<>(kept.getStringSet("awake", new HashSet<>()));
        if (on) all.add(host);
        else all.remove(host);
        kept.edit().putStringSet("awake", all).apply();
    }

    Set<String> unblocked() {
        return new HashSet<>(kept.getStringSet("unblocked", new HashSet<>()));
    }

    void unblocked(String host, boolean leftAlone) {
        Set<String> all = unblocked();
        if (leftAlone) all.add(host);
        else all.remove(host);
        kept.edit().putStringSet("unblocked", all).apply();
    }
}
