package ua.memrium.mobile;

import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Build;
import android.os.Environment;
import java.util.HashSet;
import java.util.Set;

/**
 * Tells of the reminders written in notes. An exact alarm wakes it for the next one; a looser one every quarter of an
 * hour picks up what the computer synced meanwhile, and all are set again after a restart of the phone.
 */
public final class Reminders extends BroadcastReceiver {
    static {
        System.loadLibrary("memrium_mobile");
    }

    static native String nativeRewrite(String line);
    static native String nativeLabel(String mark);
    private static native String nativeList(String dir);
    private static native void nativeTick(String path, long due, String words);

    private static final String DONE = "ua.memrium.mobile.REMINDER_DONE";
    private static final long LATE = 36 * 3600;
    private static final String CHANNEL = "reminders";

    @Override
    public void onReceive(Context c, Intent i) {
        if (DONE.equals(i.getAction())) {
            nativeTick(i.getStringExtra("path"), i.getLongExtra("due", 0), i.getStringExtra("words"));
            c.getSystemService(NotificationManager.class).cancel(i.getIntExtra("id", 0));
        }
        check(c);
    }

    /** Tells of what is due and sets the alarm for what comes next. */
    static void check(Context c) {
        if (!Environment.isExternalStorageManager()) return;
        SharedPreferences prefs = c.getSharedPreferences("reminders", Context.MODE_PRIVATE);
        Set<String> told = new HashSet<>(prefs.getStringSet("told", new HashSet<>()));
        long now = System.currentTimeMillis() / 1000, next = Long.MAX_VALUE;
        boolean any = false;
        for (String line : nativeList(NoteFiles.root().getAbsolutePath()).split("\n")) {
            String[] p = line.split("\t", 3);
            if (p.length < 3) continue;
            long due = Long.parseLong(p[0]);
            if (due > now) {
                any = true;
                next = Math.min(next, due);
            } else if (due > now - LATE && told.add(p[0] + "\t" + p[1])) {
                tell(c, due, p[1], p[2]);
            }
        }
        told.removeIf(k -> Long.parseLong(k.substring(0, k.indexOf('\t'))) <= now - LATE);
        prefs.edit().putStringSet("told", told).apply();

        AlarmManager alarms = c.getSystemService(AlarmManager.class);
        PendingIntent exact = PendingIntent.getBroadcast(c, 1, new Intent(c, Reminders.class), PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        PendingIntent loose = PendingIntent.getBroadcast(c, 2, new Intent(c, Reminders.class), PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        alarms.setInexactRepeating(AlarmManager.RTC_WAKEUP, (now + 900) * 1000, AlarmManager.INTERVAL_FIFTEEN_MINUTES, loose);
        if (any) {
            if (Build.VERSION.SDK_INT < 31 || alarms.canScheduleExactAlarms()) alarms.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next * 1000, exact);
            else alarms.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, next * 1000, exact);
        }
    }

    private static void tell(Context c, long due, String words, String path) {
        NotificationManager nm = c.getSystemService(NotificationManager.class);
        nm.createNotificationChannel(new NotificationChannel(CHANNEL, "Reminders", NotificationManager.IMPORTANCE_HIGH));
        int id = (due + words).hashCode();
        Intent open = new Intent(c, NotesActivity.class).putExtra("path", path).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        Intent done = new Intent(c, Reminders.class).setAction(DONE).putExtra("path", path).putExtra("due", due).putExtra("words", words).putExtra("id", id);
        PendingIntent finish = PendingIntent.getBroadcast(c, id, done, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
        String note = new java.io.File(path).getName().replaceAll("\\.[^.]*$", "");
        nm.notify(id, new Notification.Builder(c, CHANNEL)
                .setSmallIcon(android.R.drawable.ic_popup_reminder)
                .setContentTitle(words.isEmpty() ? "Reminder" : words)
                .setContentText(note)
                .setContentIntent(PendingIntent.getActivity(c, id, open, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT))
                .addAction(new Notification.Action.Builder(null, "Done", finish).build())
                .setAutoCancel(true)
                .build());
    }
}
