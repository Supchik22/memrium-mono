package ua.memrium.mobile;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.NotificationManager;
import android.content.ComponentName;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.view.Gravity;
import android.widget.Button;
import android.widget.Switch;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.List;

/** The one screen of Memrium Link: the file permission, the pairing question and the state of the connection. */
public class LinkActivity extends Activity {
    private final Handler handler = new Handler(Looper.getMainLooper());
    private TextView state;
    private Button allow;
    private Button forget;
    private Button notices;
    private Switch write;
    private Switch history;
    private Switch where;
    private Button players;
    private final Runnable tick = new Runnable() {
        @Override
        public void run() {
            refresh();
            handler.postDelayed(this, 1000);
        }
    };

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setGravity(Gravity.CENTER);
        box.setPadding(64, 64, 64, 64);
        state = new TextView(this);
        state.setTextSize(18);
        state.setGravity(Gravity.CENTER);
        allow = new Button(this);
        allow.setText("Allow access to all files");
        allow.setOnClickListener(v -> startActivity(new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                Uri.parse("package:" + getPackageName()))));
        forget = new Button(this);
        forget.setText("Forget the computer");
        // one stray tap must not undo the pairing
        forget.setOnClickListener(v -> new AlertDialog.Builder(this)
                .setTitle("Forget the computer?")
                .setMessage("To connect again you will have to pair with a new code.")
                .setPositiveButton("Forget", (d, w) -> {
                    stopService(new Intent(this, LinkService.class));
                    new File(getFilesDir(), "link/desktop").delete();
                    new File(getFilesDir(), "link/trusted").delete();
                    writable().delete();
                    // the browser's sync was with this computer
                    Web.tell(this, "set_sync", "on", false);
                    refresh();
                })
                .setNegativeButton("Cancel", null)
                .show());
        notices = new Button(this);
        notices.setText("Show calls and messages on the computer");
        notices.setOnClickListener(v -> new AlertDialog.Builder(this)
                .setTitle("Calls and messages")
                .setMessage("On the next screen turn on Memrium Link. The paired computer will then see your "
                        + "notifications: who calls, and what messages say. You can turn it off there at any time.")
                .setPositiveButton("Open settings", (d, w) -> startActivity(new Intent(Settings.ACTION_NOTIFICATION_LISTENER_SETTINGS)))
                .setNegativeButton("Cancel", null)
                .show());
        write = new Switch(this);
        write.setText("Let the computer change files  ");
        write.setOnClickListener(v -> {
            if (!write.isChecked()) {
                writable().delete();
                return;
            }
            // off until the yes below
            write.setChecked(false);
            new AlertDialog.Builder(this)
                    .setTitle("Allow changes?")
                    .setMessage("The paired computer will be able to add, rename, overwrite and permanently delete "
                            + "files in this phone's internal storage.")
                    .setPositiveButton("Allow", (d, w) -> {
                        try {
                            writable().getParentFile().mkdirs();
                            writable().createNewFile();
                        } catch (IOException e) {
                            // the switch stays off, which is the truth
                        }
                        refresh();
                    })
                    .setNegativeButton("Cancel", null)
                    .show();
        });
        history = new Switch(this);
        history.setText("Keep a listening history  ");
        history.setOnClickListener(v -> {
            if (!history.isChecked()) {
                Recorder.on(this).delete();
                Recorder.refresh();
                return;
            }
            history.setChecked(false);
            new AlertDialog.Builder(this)
                    .setTitle("Listening history?")
                    .setMessage("What music players play (title, artist, when and how long) will be written down on this "
                            + "phone, and the paired computer will be able to read it. Needs notification access.")
                    .setPositiveButton("Turn on", (d, w) -> {
                        try {
                            Recorder.folder(this).mkdirs();
                            new File(Recorder.folder(this), "journal").mkdirs();
                            Recorder.on(this).createNewFile();
                        } catch (IOException e) {
                            // the switch stays off, which is the truth
                        }
                        Recorder.refresh();
                        refresh();
                        // the computer sees the history's folder from the next connection on
                        if (LinkService.isPaired(this)) {
                            stopService(new Intent(this, LinkService.class));
                            handler.postDelayed(() -> LinkService.start(this, null), 1000);
                        }
                    })
                    .setNegativeButton("Cancel", null)
                    .show();
        });
        where = new Switch(this);
        where.setText("Share my location with the computer  ");
        where.setOnClickListener(v -> {
            if (!where.isChecked()) {
                Place.wanted(this, false);
                restartLink();
                return;
            }
            where.setChecked(false);
            new AlertDialog.Builder(this)
                    .setTitle("Share your location?")
                    .setMessage("The paired computer's Maps will show where you are, using this phone's GPS. The position "
                            + "is sent only over the encrypted link, is not stored, and sharing stops when you turn this off.")
                    .setPositiveButton("Share", (d, w) -> {
                        Place.wanted(this, true);
                        if (Place.allowed(this)) {
                            restartLink();
                        } else {
                            requestPermissions(new String[] {"android.permission.ACCESS_FINE_LOCATION"}, 2);
                        }
                        refresh();
                    })
                    .setNegativeButton("Cancel", null)
                    .show();
        });
        players = new Button(this);
        players.setText("Players in the history");
        players.setOnClickListener(v -> choosePlayers());
        box.addView(state);
        box.addView(allow);
        box.addView(write);
        box.addView(notices);
        box.addView(history);
        box.addView(where);
        box.addView(players);
        box.addView(forget);
        setContentView(box);
        if (Build.VERSION.SDK_INT >= 33
                && checkSelfPermission("android.permission.POST_NOTIFICATIONS") != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {"android.permission.POST_NOTIFICATIONS"}, 1);
        }
        if (saved == null) handle(getIntent());
    }

    /** The list music-core keeps: "id TAB on|off TAB name" for every player seen. */
    private void choosePlayers() {
        File file = new File(Recorder.folder(this), "players");
        List<String[]> all = new ArrayList<>();
        try {
            for (String line : Files.readAllLines(file.toPath())) {
                String[] f = line.split("\t", 3);
                if (f.length == 3) all.add(f);
            }
        } catch (IOException e) {
            // none seen yet
        }
        if (all.isEmpty()) {
            new AlertDialog.Builder(this).setMessage("No player was seen yet. Play something first.").setPositiveButton("OK", null).show();
            return;
        }
        String[] names = new String[all.size()];
        boolean[] on = new boolean[all.size()];
        for (int i = 0; i < names.length; i++) {
            names[i] = all.get(i)[2];
            on[i] = all.get(i)[1].equals("on");
        }
        new AlertDialog.Builder(this)
                .setTitle("Players in the history")
                .setMultiChoiceItems(names, on, (d, i, checked) -> all.get(i)[1] = checked ? "on" : "off")
                .setPositiveButton("Save", (d, w) -> {
                    List<String> lines = new ArrayList<>();
                    for (String[] f : all) lines.add(String.join("\t", f));
                    try {
                        Files.write(file.toPath(), lines);
                    } catch (IOException e) {
                        // the old choice stays
                    }
                    Recorder.refresh();
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    /** link.rs looks for this file before every change. */
    private File writable() {
        return new File(getFilesDir(), "link/writable");
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        handle(intent);
    }

    /** A scanned or opened invite. Anything on the phone can send one, so nothing happens without a yes. */
    private void handle(Intent intent) {
        Uri uri = intent.getData();
        if (uri == null || !"memrium-link".equals(uri.getScheme())) return;
        String invite = uri.toString();
        String name = uri.getQueryParameter("n");
        // the URI is opaque ("memrium-link://pair?..."), so the query is there for Uri to read
        new AlertDialog.Builder(this)
                .setTitle("Pair with " + (name == null ? "a computer" : name) + "?")
                .setMessage("It will be able to read every file in this phone's internal storage. "
                        + "Say yes only if you are showing this code on your own computer right now.")
                .setPositiveButton("Pair", (d, w) -> {
                    writable().delete();
                    // another computer has to be allowed the browser's data anew
                    Web.tell(this, "set_sync", "on", false);
                    LinkService.start(this, invite);
                })
                .setNegativeButton("Cancel", null)
                .show();
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (LinkService.isPaired(this)) LinkService.start(this, null);
        handler.post(tick);
    }

    @Override
    protected void onPause() {
        super.onPause();
        handler.removeCallbacks(tick);
    }

    /** The foreground service's type is chosen when it starts, so a change of the location switch restarts it. */
    private void restartLink() {
        if (LinkService.isPaired(this)) {
            stopService(new Intent(this, LinkService.class));
            handler.postDelayed(() -> LinkService.start(this, null), 1000);
        }
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(code, permissions, results);
        if (code == 2) {
            if (Place.allowed(this)) restartLink(); else Place.wanted(this, false);
            refresh();
        }
    }

    private void refresh() {
        boolean files = Environment.isExternalStorageManager();
        boolean paired = LinkService.isPaired(this);
        boolean listening = getSystemService(NotificationManager.class)
                .isNotificationListenerAccessGranted(new ComponentName(this, NoticeService.class));
        allow.setVisibility(files ? Button.GONE : Button.VISIBLE);
        notices.setVisibility(listening ? Button.GONE : Button.VISIBLE);
        forget.setVisibility(paired ? Button.VISIBLE : Button.GONE);
        write.setVisibility(paired ? Button.VISIBLE : Button.GONE);
        write.setChecked(writable().exists());
        where.setVisibility(paired ? Switch.VISIBLE : Switch.GONE);
        where.setChecked(Place.active(this));
        history.setVisibility(listening ? Switch.VISIBLE : Switch.GONE);
        history.setChecked(Recorder.on(this).exists());
        players.setVisibility(listening && Recorder.on(this).exists() ? Button.VISIBLE : Button.GONE);
        String text = LinkService.nativeStatus();
        if (text.isEmpty()) text = paired ? "Paired" : "Not paired.\nRun \"memrium_link pair\" on the computer and scan the code.";
        if (!files) text += "\n\nWithout the files permission the computer sees empty folders.";
        state.setText(text);
    }
}
