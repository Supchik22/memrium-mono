package ua.memrium.mobile;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.drawable.Drawable;
import android.graphics.ImageDecoder;
import android.media.MediaMetadataRetriever;
import android.os.Build;
import android.os.IBinder;
import android.provider.Settings;
import android.webkit.MimeTypeMap;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.net.URLConnection;
import java.nio.charset.StandardCharsets;
import java.util.Locale;
import java.util.Map;
import java.util.TreeMap;

/** Keeps the process alive while this phone is paired with a computer; the work is in the native library (link.rs). */
public class LinkService extends Service {
    static {
        System.loadLibrary("memrium_mobile");
    }

    static native void nativeStart(String dir, String deviceName, String invite);
    static native void nativeStop();
    static native String nativeStatus();

    private static volatile Context app;

    /** For link.rs, which finds only this class. */
    static byte[] noticeAfter(long after, int ms) {
        return NoticeService.after(after, ms);
    }

    /** The phone's position for link.rs (see Place.line). */
    static byte[] place() {
        return app == null ? null : Place.line(app);
    }

    static byte[] pressNotice(String key, int index) {
        return NoticeService.press(key, index) ? new byte[] {1} : null;
    }

    /** The computer sent a page (called from link.rs). The browser opens it; unless it is on the screen, say so. */
    static byte[] tabArrived(String from, String title, String url) {
        if (app == null || BrowserActivity.visible) return null;
        NotificationManager nm = app.getSystemService(NotificationManager.class);
        nm.createNotificationChannel(new NotificationChannel("web", "Tabs from the computer", NotificationManager.IMPORTANCE_DEFAULT));
        PendingIntent open = PendingIntent.getActivity(app, 1, new Intent(app, BrowserActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK),
                PendingIntent.FLAG_IMMUTABLE);
        nm.notify(url.hashCode(), new Notification.Builder(app, "web")
                .setSmallIcon(android.R.drawable.stat_sys_download_done)
                .setContentTitle("Tab from " + from)
                .setContentText(title.isEmpty() ? url : title)
                .setContentIntent(open)
                .setAutoCancel(true)
                .build());
        return null;
    }

    /** The programs that can be started, a "package TAB label" line each (called from link.rs). */
    static byte[] apps() {
        if (app == null) return null;
        PackageManager pm = app.getPackageManager();
        Intent main = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_LAUNCHER);
        TreeMap<String, String> found = new TreeMap<>();
        for (ResolveInfo r : pm.queryIntentActivities(main, 0)) {
            String name = r.activityInfo.packageName;
            if (!name.equals(app.getPackageName())) {
                found.put(name, r.loadLabel(pm).toString().replace('\t', ' ').replace('\n', ' '));
            }
        }
        StringBuilder out = new StringBuilder();
        for (Map.Entry<String, String> e : found.entrySet()) out.append(e.getKey()).append('\t').append(e.getValue()).append('\n');
        return out.toString().getBytes(StandardCharsets.UTF_8);
    }

    /** A program's icon as PNG, with a small phone in its corner so it is told apart from the computer's own. */
    static byte[] appIcon(String name) {
        if (app == null) return null;
        try {
            Drawable icon = app.getPackageManager().getApplicationIcon(name);
            int s = 192;
            Bitmap picture = Bitmap.createBitmap(s, s, Bitmap.Config.ARGB_8888);
            Canvas canvas = new Canvas(picture);
            icon.setBounds(0, 0, s, s);
            icon.draw(canvas);
            Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
            paint.setColor(0x40000000);
            canvas.drawCircle(150, 152, 41, paint);
            paint.setColor(0xFFFFFFFF);
            canvas.drawCircle(150, 150, 39, paint);
            paint.setColor(0xFF2B2E36);
            canvas.drawRoundRect(135, 125, 165, 175, 8, 8, paint);
            paint.setColor(0xFFFFFFFF);
            canvas.drawRoundRect(140, 132, 160, 165, 2, 2, paint);
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            picture.compress(Bitmap.CompressFormat.PNG, 100, out);
            picture.recycle();
            return out.toByteArray();
        } catch (Exception | OutOfMemoryError e) {
            return null;
        }
    }

    /** A small JPEG of a photo or video for the computer (called from link.rs); null for anything else. */
    static byte[] thumbnail(String path, int size) {
        try {
            String type = URLConnection.guessContentTypeFromName(path.toLowerCase(Locale.ROOT));
            String ext = path.substring(path.lastIndexOf('.') + 1).toLowerCase(Locale.ROOT);
            if (type == null) type = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext);
            if (type == null) return null;
            Bitmap picture;
            if (type.startsWith("image/")) {
                // not ThumbnailUtils: it hands out the camera's embedded 160 px picture. ImageDecoder turns the photo upright.
                picture = ImageDecoder.decodeBitmap(ImageDecoder.createSource(new File(path)), (decoder, info, source) -> {
                    int w = info.getSize().getWidth(), h = info.getSize().getHeight();
                    float k = Math.min(1f, (float) size / Math.max(w, h));
                    decoder.setTargetSize(Math.max(1, Math.round(w * k)), Math.max(1, Math.round(h * k)));
                    decoder.setAllocator(ImageDecoder.ALLOCATOR_SOFTWARE);
                });
            } else if (type.startsWith("video/")) {
                try (MediaMetadataRetriever video = new MediaMetadataRetriever()) {
                    video.setDataSource(path);
                    picture = video.getScaledFrameAtTime(-1, MediaMetadataRetriever.OPTION_CLOSEST_SYNC, size, size);
                }
                if (picture == null) return null;
            } else {
                return null;
            }
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            picture.compress(Bitmap.CompressFormat.JPEG, 82, out);
            picture.recycle();
            return out.toByteArray();
        } catch (Exception | OutOfMemoryError e) {
            return null;
        }
    }

    static boolean isPaired(Context c) {
        return new java.io.File(c.getFilesDir(), "link/desktop").exists();
    }

    static void start(Context c, String invite) {
        Intent i = new Intent(c, LinkService.class);
        if (invite != null) i.putExtra("invite", invite);
        c.startForegroundService(i);
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        app = getApplicationContext();
        NotificationManager nm = getSystemService(NotificationManager.class);
        nm.createNotificationChannel(new NotificationChannel("link", "Memrium Link", NotificationManager.IMPORTANCE_MIN));
        PendingIntent open = PendingIntent.getActivity(this, 0, new Intent(this, LinkActivity.class), PendingIntent.FLAG_IMMUTABLE);
        Notification n = new Notification.Builder(this, "link")
                .setSmallIcon(android.R.drawable.stat_sys_data_bluetooth)
                .setContentTitle("Memrium Link")
                .setContentText("Your computer can reach this phone's files")
                .setContentIntent(open)
                .setOngoing(true)
                .build();
        if (Build.VERSION.SDK_INT >= 34) {
            int type = ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE;
            // the location type is allowed only with the permission, and only while the owner shares the position
            if (Place.active(this)) type |= ServiceInfo.FOREGROUND_SERVICE_TYPE_LOCATION;
            startForeground(1, n, type);
        } else {
            startForeground(1, n);
        }
        String name = Settings.Global.getString(getContentResolver(), "device_name");
        if (name == null || name.isEmpty()) name = Build.MODEL;
        nativeStart(getFilesDir().getAbsolutePath(), name, intent == null ? null : intent.getStringExtra("invite"));
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        nativeStop();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
