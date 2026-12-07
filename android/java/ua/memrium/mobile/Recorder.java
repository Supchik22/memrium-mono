package ua.memrium.mobile;

import android.content.ComponentName;
import android.content.Context;
import android.content.pm.PackageManager;
import android.media.MediaMetadata;
import android.media.session.MediaController;
import android.media.session.MediaSessionManager;
import android.media.session.PlaybackState;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import java.io.File;
import java.util.HashMap;
import java.util.List;
import java.util.TimeZone;

/**
 * The listening history: watches the media sessions of the players (Android allows that to a notification listener)
 * and passes what they say to music.rs. Off unless the switch in LinkActivity made the file `music/on`.
 * Everything here runs on the main thread.
 */
final class Recorder {
    static {
        System.loadLibrary("memrium_mobile");
    }

    private static native void nativeMedia(String dir, String player, String label, boolean playing, String title,
            String artist, String album, long length, long position, long now, int offsetMinutes);

    /** While something plays it is asked now and then, for a player that changes without saying so. */
    private static final long TICK = 15000;

    private static final Handler handler = new Handler(Looper.getMainLooper());
    private static final HashMap<String, MediaController> watched = new HashMap<>();
    private static final HashMap<String, MediaController.Callback> callbacks = new HashMap<>();
    private static Context listener;
    private static boolean listening;

    private static final MediaSessionManager.OnActiveSessionsChangedListener sessions = Recorder::watch;
    private static final Runnable tick = Recorder::reportAll;

    static File folder(Context c) {
        return new File(c.getFilesDir(), "music");
    }

    static File on(Context c) {
        return new File(folder(c), "on");
    }

    /** What the phone's own player plays (its media session is not watched: this is how it is written down). */
    static void own(Context c, boolean playing, String title, String artist, String album, long length, long position) {
        if (!on(c).exists()) return;
        long now = System.currentTimeMillis();
        nativeMedia(folder(c).getAbsolutePath(), "ua.memrium.mobile.music", "Memrium Endorphin", playing, title, artist, album,
                length, position, SystemClock.elapsedRealtime(), TimeZone.getDefault().getOffset(now) / 60000);
    }

    /** The notification listener came (or, with null, went). */
    static void attach(Context service) {
        stop();
        listener = service;
        refresh();
    }

    /** The switch or the list of players changed. */
    static void refresh() {
        if (listener == null || !on(listener).exists()) {
            stop();
        } else if (!listening) {
            MediaSessionManager manager = listener.getSystemService(MediaSessionManager.class);
            ComponentName who = new ComponentName(listener, NoticeService.class);
            try {
                manager.addOnActiveSessionsChangedListener(sessions, who, handler);
                listening = true;
                watch(manager.getActiveSessions(who));
            } catch (SecurityException e) {
                // notification access was taken back
                stop();
            }
        } else {
            reportAll();
        }
    }

    static void detach() {
        stop();
        listener = null;
    }

    private static void stop() {
        handler.removeCallbacks(tick);
        if (listening && listener != null) {
            listener.getSystemService(MediaSessionManager.class).removeOnActiveSessionsChangedListener(sessions);
        }
        listening = false;
        for (String player : watched.keySet().toArray(new String[0])) drop(player);
    }

    private static void watch(List<MediaController> now) {
        HashMap<String, MediaController> next = new HashMap<>();
        // the first of a program's sessions is the one in use
        if (now != null) for (MediaController c : now) next.putIfAbsent(c.getPackageName(), c);
        for (String player : watched.keySet().toArray(new String[0])) {
            MediaController c = next.get(player);
            if (c == null) {
                drop(player);
            } else if (!c.getSessionToken().equals(watched.get(player).getSessionToken())) {
                watched.remove(player).unregisterCallback(callbacks.remove(player));
            }
        }
        for (MediaController c : next.values()) {
            String player = c.getPackageName();
            if (watched.containsKey(player) || listener == null || player.equals(listener.getPackageName())) continue;
            MediaController.Callback callback = new MediaController.Callback() {
                @Override
                public void onPlaybackStateChanged(PlaybackState state) {
                    report(c);
                    schedule();
                }

                @Override
                public void onMetadataChanged(MediaMetadata metadata) {
                    report(c);
                }

                @Override
                public void onSessionDestroyed() {
                    drop(c.getPackageName());
                }
            };
            c.registerCallback(callback, handler);
            watched.put(player, c);
            callbacks.put(player, callback);
            report(c);
        }
        schedule();
    }

    private static void drop(String player) {
        MediaController c = watched.remove(player);
        if (c == null) return;
        c.unregisterCallback(callbacks.remove(player));
        send(player, false, null, -1);
    }

    private static void reportAll() {
        for (MediaController c : watched.values()) report(c);
        schedule();
    }

    private static void schedule() {
        handler.removeCallbacks(tick);
        for (MediaController c : watched.values()) {
            PlaybackState s = c.getPlaybackState();
            if (s != null && s.getState() == PlaybackState.STATE_PLAYING) {
                handler.postDelayed(tick, TICK);
                return;
            }
        }
    }

    private static void report(MediaController c) {
        PlaybackState s = c.getPlaybackState();
        boolean playing = s != null && s.getState() == PlaybackState.STATE_PLAYING;
        long position = s == null ? -1 : s.getPosition();
        if (playing && position >= 0 && s.getLastPositionUpdateTime() > 0) {
            position += (long) ((SystemClock.elapsedRealtime() - s.getLastPositionUpdateTime()) * s.getPlaybackSpeed());
        }
        send(c.getPackageName(), playing, c.getMetadata(), position);
    }

    private static String first(MediaMetadata m, String... keys) {
        for (String key : keys) {
            CharSequence value = m.getText(key);
            if (value != null && value.length() > 0) return value.length() > 300 ? value.subSequence(0, 300).toString() : value.toString();
        }
        return "";
    }

    private static void send(String player, boolean playing, MediaMetadata m, long position) {
        if (listener == null) return;
        String label = player;
        try {
            PackageManager pm = listener.getPackageManager();
            label = pm.getApplicationLabel(pm.getApplicationInfo(player, 0)).toString();
        } catch (PackageManager.NameNotFoundException e) {
            // the package name will do
        }
        String title = "", artist = "", album = "";
        long length = 0;
        if (m != null) {
            title = first(m, MediaMetadata.METADATA_KEY_TITLE, MediaMetadata.METADATA_KEY_DISPLAY_TITLE);
            artist = first(m, MediaMetadata.METADATA_KEY_ARTIST, MediaMetadata.METADATA_KEY_ALBUM_ARTIST,
                    MediaMetadata.METADATA_KEY_DISPLAY_SUBTITLE);
            album = first(m, MediaMetadata.METADATA_KEY_ALBUM);
            length = m.getLong(MediaMetadata.METADATA_KEY_DURATION);
        }
        long now = System.currentTimeMillis();
        nativeMedia(folder(listener).getAbsolutePath(), player, label, playing, title, artist, album, length, position,
                SystemClock.elapsedRealtime(), TimeZone.getDefault().getOffset(now) / 60000);
    }
}
