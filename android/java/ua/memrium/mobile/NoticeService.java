package ua.memrium.mobile;

import android.app.ActivityOptions;
import android.app.Notification;
import android.app.PendingIntent;
import android.content.pm.PackageManager;
import android.os.Build;
import android.os.Bundle;
import android.service.notification.NotificationListenerService;
import android.service.notification.StatusBarNotification;
import java.nio.charset.StandardCharsets;
import java.util.ArrayDeque;
import java.util.HashMap;

/**
 * Calls and messages for the computer, read from the notifications. Android gives them only after the owner turns this
 * on in Settings. They are kept in memory only, the last few, until the connection takes them.
 */
public class NoticeService extends NotificationListenerService {
    private static final int KEPT = 64;
    private static final Object lock = new Object();
    private static final ArrayDeque<String> log = new ArrayDeque<>();
    private static final HashMap<String, String> shown = new HashMap<>();
    private static long last = 0;
    private static volatile NoticeService live;

    @Override
    public void onListenerConnected() {
        live = this;
        Recorder.attach(this);
    }

    @Override
    public void onListenerDisconnected() {
        live = null;
        Recorder.detach();
    }

    private static String clean(CharSequence text, int most) {
        if (text == null) return "";
        String s = text.toString().replace('\u0000', ' ');
        return s.length() > most ? s.substring(0, most) : s;
    }

    @Override
    public void onNotificationPosted(StatusBarNotification sbn) {
        if (sbn.getPackageName().equals(getPackageName())) return;
        Notification n = sbn.getNotification();
        if ((n.flags & Notification.FLAG_GROUP_SUMMARY) != 0) return;
        boolean call = Notification.CATEGORY_CALL.equals(n.category);
        // players, downloads and the like stay on the phone
        if (!call && sbn.isOngoing()) return;
        Bundle extras = n.extras;
        String title = clean(extras.getCharSequence(Notification.EXTRA_TITLE), 200);
        CharSequence big = extras.getCharSequence(Notification.EXTRA_TEXT);
        String text = clean(big, 600);
        if (title.isEmpty() && text.isEmpty()) return;
        String app = sbn.getPackageName();
        try {
            PackageManager pm = getPackageManager();
            app = pm.getApplicationLabel(pm.getApplicationInfo(app, 0)).toString();
        } catch (PackageManager.NameNotFoundException e) {
            // the package name will do
        }
        StringBuilder e = new StringBuilder("P");
        for (String field : new String[] {sbn.getKey(), sbn.getPackageName(), clean(app, 80), title, text, call ? "1" : "0"}) {
            e.append('\u0000').append(field);
        }
        // buttons that would need typing are left out
        if (n.actions != null) {
            for (int i = 0; i < n.actions.length; i++) {
                if (n.actions[i].getRemoteInputs() != null || n.actions[i].actionIntent == null) continue;
                e.append('\u0000').append(i).append(':').append(clean(n.actions[i].title, 40));
            }
        }
        String event = e.toString();
        synchronized (lock) {
            // a call's timer posts the same thing every second
            if (event.equals(shown.put(sbn.getKey(), event))) return;
            add(event);
        }
    }

    @Override
    public void onNotificationRemoved(StatusBarNotification sbn) {
        synchronized (lock) {
            if (shown.remove(sbn.getKey()) != null) add("R\u0000" + sbn.getKey());
        }
    }

    private static void add(String event) {
        log.addLast(++last + "\u0000" + event);
        if (log.size() > KEPT) log.removeFirst();
        lock.notifyAll();
    }

    /** The first event after number `after`, as "number NUL event", waiting up to `ms`; with -1, just the newest number. */
    static byte[] after(long after, int ms) {
        synchronized (lock) {
            if (after < 0) return Long.toString(last).getBytes(StandardCharsets.UTF_8);
            long until = System.currentTimeMillis() + ms;
            while (true) {
                for (String entry : log) {
                    if (Long.parseLong(entry.substring(0, entry.indexOf('\u0000'))) > after) {
                        return entry.getBytes(StandardCharsets.UTF_8);
                    }
                }
                long left = until - System.currentTimeMillis();
                if (left <= 0) return null;
                try {
                    lock.wait(left);
                } catch (InterruptedException e) {
                    return null;
                }
            }
        }
    }

    static boolean press(String key, int index) {
        NoticeService service = live;
        if (service == null) return false;
        try {
            StatusBarNotification[] found = service.getActiveNotifications(new String[] {key});
            if (found == null || found.length == 0) return false;
            Notification.Action[] actions = found[0].getNotification().actions;
            if (actions == null || index < 0 || index >= actions.length) return false;
            PendingIntent intent = actions[index].actionIntent;
            if (Build.VERSION.SDK_INT >= 34) {
                // answering opens the call's screen, which Android otherwise forbids from the background
                ActivityOptions options = ActivityOptions.makeBasic();
                options.setPendingIntentBackgroundActivityStartMode(ActivityOptions.MODE_BACKGROUND_ACTIVITY_START_ALLOWED);
                intent.send(service, 0, null, null, null, null, options.toBundle());
            } else {
                intent.send();
            }
            return true;
        } catch (PendingIntent.CanceledException | SecurityException e) {
            return false;
        }
    }
}
