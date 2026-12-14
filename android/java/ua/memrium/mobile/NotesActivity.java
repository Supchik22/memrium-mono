package ua.memrium.mobile;

import android.Manifest;
import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaPlayer;
import android.media.MediaRecorder;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.text.format.DateFormat;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowInsetsController;
import android.view.inputmethod.InputMethodManager;
import android.widget.BaseAdapter;
import android.widget.EditText;
import android.widget.HorizontalScrollView;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.io.RandomAccessFile;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;

/** Memrium Myelin on the phone: the list of notes and the editor of one. */
public final class NotesActivity extends Activity {
    private static final int PICK = 1, ASK_MIC = 2;

    private Look look;
    private final Handler later = new Handler(Looper.getMainLooper());

    // the list
    private final List<NoteFiles.Note> all = new ArrayList<>(), shown = new ArrayList<>();
    private String folder, query = "";
    private LinearLayout chips;
    private BaseAdapter adapter;

    // the open note
    private File open;
    private NoteText text;
    private String saved = "";
    private ImageView pin, mic;
    private TextView recordingTime;
    private MediaPlayer player;
    private volatile boolean recording;
    private Thread recorder;
    private File recordingFile;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        look = new Look(this);
        Window w = getWindow();
        w.setStatusBarColor(look.page);
        w.setNavigationBarColor(look.page);
        WindowInsetsController sys = w.getDecorView().getWindowInsetsController();
        if (sys != null) {
            int light = WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS | WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS;
            sys.setSystemBarsAppearance(look.dark ? 0 : light, light);
        }
        if (Build.VERSION.SDK_INT >= 33) requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 0);
        if (Environment.isExternalStorageManager()) arrive(getIntent());
        else askForFiles();
    }

    @Override
    protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        leaveNote();
        arrive(i);
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (!Environment.isExternalStorageManager()) return;
        if (open == null) {
            if (adapter == null) showList();
            else refresh();
        } else if (text.getText().toString().equals(saved)) {
            // the computer may have written it meanwhile
            if (!open.exists()) showList();
            else if (!NoteFiles.read(open).equals(saved)) {
                saved = NoteFiles.read(open);
                text.load(saved);
            }
        }
        Reminders.check(this);
    }

    @Override
    protected void onPause() {
        super.onPause();
        stopRecording();
        stopPlaying();
        if (open != null) {
            text.settle();
            save();
            Reminders.check(this);
        }
    }

    @Override
    public void onBackPressed() {
        if (open != null) {
            leaveNote();
            showList();
        } else {
            super.onBackPressed();
        }
    }

    private void say(String s) {
        Toast.makeText(this, s, Toast.LENGTH_SHORT).show();
    }

    private void askForFiles() {
        LinearLayout c = look.column();
        c.setBackgroundColor(look.page);
        c.setGravity(Gravity.CENTER);
        c.setPadding(look.dp(32), 0, look.dp(32), 0);
        TextView t = look.text("Notes are ordinary files in Documents/Notes, the same ones the computer has. Allow access to files to read and write them.", 16, look.ink);
        t.setGravity(Gravity.CENTER);
        c.addView(t);
        TextView b = pill("Allow", true);
        b.setOnClickListener(v -> startActivity(new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Uri.parse("package:" + getPackageName()))));
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-2, -2);
        p.topMargin = look.dp(20);
        c.addView(b, p);
        setContentView(c);
    }

    /** Opened with a note to show, or with something shared to keep. */
    private void arrive(Intent i) {
        String path = i.getStringExtra("path");
        if (Intent.ACTION_SEND.equals(i.getAction())) {
            keepShared(i);
        } else if (path != null && inNotes(new File(path))) {
            openNote(new File(path), false);
        } else {
            showList();
        }
    }

    /** Whether a path given from outside is a note of ours (this screen can be started by other programs). */
    private static boolean inNotes(File f) {
        try {
            return f.isFile() && f.getCanonicalPath().startsWith(NoteFiles.root().getCanonicalPath() + "/");
        } catch (IOException e) {
            return false;
        }
    }

    private void keepShared(Intent i) {
        NoteFiles.root().mkdirs();
        String subject = i.getStringExtra(Intent.EXTRA_SUBJECT);
        CharSequence body = i.getCharSequenceExtra(Intent.EXTRA_TEXT);
        Uri stream = i.getParcelableExtra(Intent.EXTRA_STREAM);
        StringBuilder s = new StringBuilder("# ").append(subject == null ? "Shared" : subject.replace('\n', ' ')).append("\n\n");
        try {
            if (body != null) s.append(body).append('\n');
            if (stream != null && "content".equals(stream.getScheme())) {
                try (InputStream in = getContentResolver().openInputStream(stream)) {
                    String name = "Picture " + stamp() + ".jpg";
                    s.append("![](").append(NoteFiles.attach(NoteFiles.root(), name, in)).append(")\n");
                }
            }
            File f = NoteFiles.unique(NoteFiles.root(), "Shared", ".md");
            f = NoteFiles.save(f, s.toString());
            say("Saved to Myelin");
            openNote(f, false);
        } catch (IOException | SecurityException e) {
            say("Could not save: " + e.getMessage());
            showList();
        }
    }

    private static String stamp() {
        return new SimpleDateFormat("yyyy-MM-dd HH.mm.ss", Locale.ROOT).format(new Date());
    }

    private TextView pill(String s, boolean on) {
        TextView t = look.text(s, 15, on ? look.page : look.ink);
        t.setPadding(look.dp(16), look.dp(7), look.dp(16), look.dp(7));
        t.setBackground(look.pressable(look.shape(on ? look.accent : look.bar, 18), 18));
        return t;
    }

    // ---- the list

    private void showList() {
        open = null;
        LinearLayout c = look.column();
        c.setBackgroundColor(look.page);
        LinearLayout head = look.row();
        TextView title = look.bold("Myelin", 30);
        title.setPadding(look.dp(20), look.dp(14), 0, look.dp(8));
        head.addView(title, new LinearLayout.LayoutParams(0, -2, 1));
        LinearLayout.LayoutParams add = new LinearLayout.LayoutParams(look.dp(48), look.dp(48));
        add.setMargins(0, look.dp(8), look.dp(10), 0);
        head.addView(look.button("plus", "New note", v -> newNote()), add);
        c.addView(head);

        EditText search = new EditText(this);
        search.setHint("Search");
        search.setText(query);
        search.setSingleLine(true);
        search.setTextSize(16);
        search.setTextColor(look.ink);
        search.setHintTextColor(look.dim);
        search.setBackground(look.shape(look.bar, 14));
        search.setPadding(look.dp(14), look.dp(9), look.dp(14), look.dp(9));
        search.addTextChangedListener(new TextWatcher() {
            public void beforeTextChanged(CharSequence s, int a, int b, int d) {
            }

            public void onTextChanged(CharSequence s, int a, int b, int d) {
                query = s.toString();
                filter();
            }

            public void afterTextChanged(Editable e) {
            }
        });
        LinearLayout.LayoutParams sp = new LinearLayout.LayoutParams(-1, -2);
        sp.setMargins(look.dp(16), 0, look.dp(16), look.dp(8));
        c.addView(search, sp);

        HorizontalScrollView scroll = new HorizontalScrollView(this);
        scroll.setHorizontalScrollBarEnabled(false);
        chips = look.row();
        chips.setPadding(look.dp(16), 0, look.dp(8), look.dp(8));
        scroll.addView(chips);
        c.addView(scroll);

        ListView list = new ListView(this);
        list.setDivider(null);
        list.setSelector(android.R.color.transparent);
        adapter = new BaseAdapter() {
            public int getCount() {
                return shown.size();
            }

            public Object getItem(int i) {
                return shown.get(i);
            }

            public long getItemId(int i) {
                return i;
            }

            public View getView(int i, View had, ViewGroup parent) {
                NoteFiles.Note n = shown.get(i);
                LinearLayout row = look.column();
                row.setPadding(look.dp(20), look.dp(10), look.dp(20), look.dp(10));
                TextView t = look.line((n.pinned ? "📌 " : "") + n.title, 17, look.ink);
                t.setTypeface(android.graphics.Typeface.create("sans-serif-medium", android.graphics.Typeface.NORMAL));
                row.addView(t);
                boolean today = android.text.format.DateUtils.isToday(n.modified);
                CharSequence when = today ? DateFormat.getTimeFormat(NotesActivity.this).format(new Date(n.modified)) : DateFormat.format("d MMM", n.modified);
                row.addView(look.line(when + "  " + n.preview, 14, look.dim));
                return row;
            }
        };
        list.setAdapter(adapter);
        list.setOnItemClickListener((p, v, i, id) -> openNote(shown.get(i).file, false));
        list.setOnItemLongClickListener((p, v, i, id) -> {
            NoteFiles.Note n = shown.get(i);
            new AlertDialog.Builder(this).setTitle(n.title).setItems(new String[] {n.pinned ? "Unpin" : "Pin", "Delete"}, (d, which) -> {
                if (which == 0) NoteFiles.togglePin(n.file);
                else delete(n.file);
                refresh();
            }).show();
            return true;
        });
        c.addView(list, new LinearLayout.LayoutParams(-1, 0, 1));
        setContentView(c);
        refresh();
    }

    private void refresh() {
        all.clear();
        all.addAll(NoteFiles.list());
        chips.removeAllViews();
        List<String> folders = NoteFiles.folders();
        if (folder != null && !folders.contains(folder)) folder = null;
        folders.add(0, null);
        if (folders.size() > 1) {
            for (String f : folders) {
                TextView t = pill(f == null ? "All" : f, f == null ? folder == null : f.equals(folder));
                t.setOnClickListener(v -> {
                    folder = f;
                    refresh();
                });
                LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(-2, -2);
                p.rightMargin = look.dp(8);
                chips.addView(t, p);
            }
        }
        filter();
    }

    private void filter() {
        shown.clear();
        String q = query.trim().toLowerCase();
        for (NoteFiles.Note n : all) {
            if (folder != null && !folder.equals(n.folder)) continue;
            if (!q.isEmpty() && !n.lower.contains(q)) continue;
            shown.add(n);
        }
        adapter.notifyDataSetChanged();
    }

    private void newNote() {
        File dir = NoteFiles.dir(folder == null ? "" : folder);
        // (written only once there is something in it)
        openNote(NoteFiles.unique(dir, "New Note", ".md"), true);
    }

    private void delete(File f) {
        try {
            NoteFiles.trash(f);
        } catch (IOException e) {
            say("Could not delete: " + e.getMessage());
        }
    }

    // ---- the editor

    private void openNote(File f, boolean fresh) {
        adapter = null;
        open = f;
        LinearLayout c = look.column();
        c.setBackgroundColor(look.page);

        LinearLayout head = look.row();
        head.setPadding(look.dp(6), look.dp(6), look.dp(6), 0);
        head.addView(look.button("back", "Back", v -> onBackPressed()), square());
        head.addView(new View(this), new LinearLayout.LayoutParams(0, 1, 1));
        pin = look.button(NoteFiles.pinned(f) ? "pin-full" : "pin", "Pin", v -> {
            save();
            if (!open.exists()) return;
            NoteFiles.togglePin(open);
            pin.setImageDrawable(new Look.Glyph(NoteFiles.pinned(open) ? "pin-full" : "pin", look.ink, look.dp(22)));
        });
        head.addView(pin, square());
        head.addView(look.button("share", "Share", v -> startActivity(Intent.createChooser(new Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, text.getText().toString()), null))), square());
        head.addView(look.button("trash", "Delete", v -> new AlertDialog.Builder(this).setMessage("Move this note to Recently Deleted?").setNegativeButton("Cancel", null).setPositiveButton("Delete", (d, w) -> {
            save();
            if (open.exists()) delete(open);
            showList();
        }).show()), square());
        c.addView(head);

        text = new NoteText(this, look);
        text.dir = f.getParentFile();
        saved = fresh ? "" : NoteFiles.read(f);
        text.load(fresh ? "# " : saved);
        if (fresh) text.setSelection(2);
        text.events = new NoteText.Events() {
            public void changed() {
                later.removeCallbacks(autosave);
                later.postDelayed(autosave, 800);
            }

            public void play(File recording) {
                NotesActivity.this.play(recording);
            }
        };
        ScrollView scroll = new ScrollView(this);
        scroll.setFillViewport(true);
        scroll.addView(text, new ViewGroup.LayoutParams(-1, -2));
        c.addView(scroll, new LinearLayout.LayoutParams(-1, 0, 1));

        LinearLayout bar = look.row();
        bar.setBackgroundColor(look.bar);
        bar.setPadding(look.dp(8), look.dp(2), look.dp(8), look.dp(2));
        bar.addView(look.button("check", "Checklist", v -> text.toggleList()), wide());
        bar.addView(look.button("bold", "Bold", v -> text.bold()), wide());
        bar.addView(look.button("image", "Add picture", v -> startActivityForResult(new Intent(Intent.ACTION_GET_CONTENT).setType("image/*"), PICK)), wide());
        mic = look.button("mic", "Record", v -> {
            if (recording) stopRecording();
            else startRecording();
        });
        bar.addView(mic, wide());
        recordingTime = look.text("", 15, 0xFFE0382F);
        recordingTime.setPadding(0, 0, look.dp(12), 0);
        recordingTime.setVisibility(View.GONE);
        bar.addView(recordingTime);
        c.addView(bar);
        setContentView(c);
        if (fresh) {
            text.requestFocus();
            text.postDelayed(() -> getSystemService(InputMethodManager.class).showSoftInput(text, 0), 200);
        }
    }

    private LinearLayout.LayoutParams square() {
        return new LinearLayout.LayoutParams(look.dp(48), look.dp(48));
    }

    private LinearLayout.LayoutParams wide() {
        return new LinearLayout.LayoutParams(0, look.dp(48), 1);
    }

    private final Runnable autosave = this::save;

    private void save() {
        later.removeCallbacks(autosave);
        if (open == null) return;
        String now = text.getText().toString();
        if (now.equals(saved)) return;
        // a note with nothing in it is not made
        if (!open.exists() && NoteFiles.titleAndPreview(now)[0].isEmpty() && !now.contains("](")) return;
        try {
            open = NoteFiles.save(open, now);
            saved = now;
        } catch (IOException e) {
            say("Could not save: " + e.getMessage());
        }
    }

    private void leaveNote() {
        if (open == null) return;
        stopRecording();
        stopPlaying();
        text.settle();
        save();
        open = null;
        Reminders.check(this);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request != PICK || result != RESULT_OK || data == null || data.getData() == null || open == null) return;
        try (InputStream in = getContentResolver().openInputStream(data.getData())) {
            text.put("![](" + NoteFiles.attach(open.getParentFile(), "Picture " + stamp() + ".jpg", in) + ")", true);
        } catch (IOException e) {
            say("Could not add the picture: " + e.getMessage());
        }
    }

    // ---- recordings: 16 kHz, one channel, as the computer makes them

    private void startRecording() {
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(new String[] {Manifest.permission.RECORD_AUDIO}, ASK_MIC);
            return;
        }
        stopPlaying();
        int rate = 16000;
        int size = Math.max(8192, AudioRecord.getMinBufferSize(rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT));
        AudioRecord input;
        try {
            input = new AudioRecord(MediaRecorder.AudioSource.MIC, rate, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, size);
            input.startRecording();
        } catch (IllegalStateException | IllegalArgumentException e) {
            say("The microphone is not free");
            return;
        }
        File dir = new File(open.getParentFile(), NoteFiles.ATTACH);
        dir.mkdirs();
        recordingFile = new File(dir, "Voice " + stamp() + ".wav");
        recording = true;
        File to = recordingFile;
        recorder = new Thread(() -> {
            try (RandomAccessFile out = new RandomAccessFile(to, "rw")) {
                out.write(new byte[44]);
                byte[] data = new byte[size];
                int written = 0;
                while (recording) {
                    int n = input.read(data, 0, data.length);
                    if (n <= 0) break;
                    out.write(data, 0, n);
                    written += n;
                }
                out.seek(0);
                out.write(wavHeader(written, rate));
            } catch (IOException e) {
                recording = false;
            } finally {
                input.release();
            }
        });
        recorder.start();
        mic.setImageDrawable(new Look.Glyph("stop", 0xFFE0382F, look.dp(22)));
        recordingTime.setVisibility(View.VISIBLE);
        long since = System.currentTimeMillis();
        later.post(new Runnable() {
            public void run() {
                if (!recording) return;
                long s = (System.currentTimeMillis() - since) / 1000;
                recordingTime.setText(String.format(Locale.ROOT, "● %d:%02d", s / 60, s % 60));
                later.postDelayed(this, 250);
            }
        });
    }

    private static byte[] wavHeader(int data, int rate) {
        ByteBuffer b = ByteBuffer.allocate(44).order(ByteOrder.LITTLE_ENDIAN);
        b.put("RIFF".getBytes()).putInt(36 + data).put("WAVEfmt ".getBytes()).putInt(16);
        b.putShort((short) 1).putShort((short) 1).putInt(rate).putInt(rate * 2).putShort((short) 2).putShort((short) 16);
        b.put("data".getBytes()).putInt(data);
        return b.array();
    }

    private void stopRecording() {
        if (recorder == null) return;
        recording = false;
        try {
            recorder.join(2000);
        } catch (InterruptedException e) {
            Thread.currentThread().interrupt();
        }
        recorder = null;
        mic.setImageDrawable(new Look.Glyph("mic", look.ink, look.dp(22)));
        recordingTime.setVisibility(View.GONE);
        if (open != null && recordingFile.length() > 44) {
            String name = recordingFile.getName();
            text.put("[" + name.substring(0, name.length() - 4) + "](" + NoteFiles.link(NoteFiles.ATTACH + "/" + name) + ")", false);
            save();
        }
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] results) {
        if (request == ASK_MIC && results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED && open != null) startRecording();
    }

    private File playingFile;

    private void play(File f) {
        boolean same = f.equals(playingFile);
        stopPlaying();
        if (same) return;
        try {
            player = new MediaPlayer();
            player.setDataSource(f.getPath());
            player.prepare();
            player.setOnCompletionListener(p -> stopPlaying());
            player.start();
            playingFile = f;
            text.playing(f);
        } catch (IOException e) {
            stopPlaying();
            say("Could not play it");
        }
    }

    private void stopPlaying() {
        if (player != null) player.release();
        player = null;
        playingFile = null;
        if (text != null) text.playing(null);
    }
}
