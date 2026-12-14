package ua.memrium.mobile;

import android.os.Environment;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.regex.Pattern;

/**
 * The notes on the phone: the same Markdown files, folders and hidden helpers as on the computer
 * (src/bin/memrium_myelin/store.rs), in Documents/Notes, which is where the computer syncs them to.
 */
final class NoteFiles {
    static final String ATTACH = ".attachments";
    static final String TRASH = ".trash";

    static File root() {
        return new File(Environment.getExternalStorageDirectory(), "Documents/Notes");
    }

    static final class Note {
        File file;
        String folder, title, preview, lower;
        long modified;
        boolean pinned;
    }

    static String read(File f) {
        try {
            return new String(Files.readAllBytes(f.toPath()), StandardCharsets.UTF_8);
        } catch (IOException e) {
            return "";
        }
    }

    static void write(File f, String text) throws IOException {
        File dir = f.getParentFile();
        dir.mkdirs();
        File tmp = new File(dir, "." + f.getName() + ".saving");
        try (OutputStream out = new FileOutputStream(tmp)) {
            out.write(text.getBytes(StandardCharsets.UTF_8));
        }
        Files.move(tmp.toPath(), f.toPath(), StandardCopyOption.REPLACE_EXISTING);
    }

    private static final Pattern VOICE = Pattern.compile("\\[Voice [^\\]]*\\]\\([^)]*\\.wav\\)");
    private static final Pattern PICTURE = Pattern.compile("!\\[[^\\]]*\\]\\([^)]*\\)");
    private static final Pattern LINK = Pattern.compile("\\[([^\\]]*)\\]\\([^)]*\\)");
    private static final Pattern WHEN = Pattern.compile("@\\d{4}-\\d\\d-\\d\\d \\d\\d:\\d\\d");
    private static final Pattern PREFIX = Pattern.compile("^\\s*(#{1,6} |[-*+] \\[[ xX]\\] ?|[-*+] |> ?)");

    /** A line without its Markdown marks. */
    static String plain(String line) {
        String s = PREFIX.matcher(line).replaceFirst("");
        s = VOICE.matcher(s).replaceAll("");
        s = PICTURE.matcher(s).replaceAll("");
        s = LINK.matcher(s).replaceAll("$1");
        s = WHEN.matcher(s).replaceAll("");
        return s.replace("**", "").replace("==", "").replace("~~", "").replace("`", "").trim();
    }

    /** The first words of a text and those after them. */
    static String[] titleAndPreview(String text) {
        String title = "";
        StringBuilder preview = new StringBuilder();
        for (String l : text.split("\n")) {
            String words = plain(l);
            if (words.isEmpty() && VOICE.matcher(l).find()) words = "Voice note";
            if (words.isEmpty()) continue;
            if (title.isEmpty()) title = words;
            else {
                if (preview.length() > 0) preview.append(' ');
                preview.append(words);
                if (preview.length() > 120) break;
            }
        }
        return new String[] {title, preview.toString()};
    }

    static List<String> folders() {
        List<String> out = new ArrayList<>();
        File[] all = root().listFiles();
        if (all != null) for (File f : all) if (f.isDirectory() && !f.getName().startsWith(".")) out.add(f.getName());
        out.sort(String::compareToIgnoreCase);
        return out;
    }

    static List<Note> list() {
        List<Note> out = new ArrayList<>();
        List<String> pins = pins();
        List<String> places = folders();
        places.add(0, "");
        for (String folder : places) {
            File[] files = dir(folder).listFiles();
            if (files == null) continue;
            for (File f : files) {
                String name = f.getName().toLowerCase();
                if (!f.isFile() || name.startsWith(".") || !(name.endsWith(".md") || name.endsWith(".markdown") || name.endsWith(".txt"))) continue;
                String text = read(f);
                Note n = new Note();
                n.file = f;
                n.folder = folder;
                String[] t = titleAndPreview(text);
                n.title = t[0].isEmpty() ? "New Note" : t[0];
                n.preview = t[1];
                n.lower = text.toLowerCase();
                n.modified = f.lastModified();
                n.pinned = pins.contains(rel(f));
                out.add(n);
            }
        }
        out.sort((a, b) -> a.pinned != b.pinned ? (a.pinned ? -1 : 1) : Long.compare(b.modified, a.modified));
        return out;
    }

    static File dir(String folder) {
        return folder.isEmpty() ? root() : new File(root(), folder);
    }

    private static String rel(File f) {
        String r = root().getAbsolutePath() + "/";
        String p = f.getAbsolutePath();
        return p.startsWith(r) ? p.substring(r.length()) : p;
    }

    private static List<String> pins() {
        List<String> out = new ArrayList<>(Arrays.asList(read(new File(root(), ".pinned")).split("\n")));
        out.removeIf(String::isEmpty);
        return out;
    }

    private static void writePins(List<String> pins) {
        try {
            write(new File(root(), ".pinned"), String.join("\n", pins) + "\n");
        } catch (IOException e) {
            // pins are a convenience
        }
    }

    static boolean pinned(File f) {
        return pins().contains(rel(f));
    }

    static void togglePin(File f) {
        List<String> pins = pins();
        if (!pins.remove(rel(f))) pins.add(rel(f));
        writePins(pins);
    }

    static String cleanName(String s) {
        s = s.replaceAll("[/\\\\:\\x00\\n\\r\\t]", " ").trim().replaceAll("^\\.+", "").trim();
        return s.length() > 80 ? s.substring(0, 80).trim() : s;
    }

    static File unique(File dir, String stem, String ext) {
        File f = new File(dir, stem + ext);
        for (int n = 2; f.exists(); n++) f = new File(dir, stem + " " + n + ext);
        return f;
    }

    /** Writes a note and names its file after its title; gives the file it is in now. */
    static File save(File f, String text) throws IOException {
        write(f, text);
        String want = cleanName(titleAndPreview(text)[0]);
        if (want.isEmpty()) want = "New Note";
        String name = f.getName();
        int dot = name.lastIndexOf('.');
        String stem = dot < 0 ? name : name.substring(0, dot);
        // ("Note 2" stays "Note 2" while the title is "Note")
        if (stem.equals(want) || stem.startsWith(want + " ") && stem.substring(want.length() + 1).matches("\\d+")) return f;
        File to = unique(f.getParentFile(), want, dot < 0 ? ".md" : name.substring(dot));
        List<String> pins = pins();
        int at = pins.indexOf(rel(f));
        if (!f.renameTo(to)) return f;
        if (at >= 0) {
            pins.set(at, rel(to));
            writePins(pins);
        }
        return to;
    }

    /** Into Recently Deleted, with the files it links to. */
    static void trash(File f) throws IOException {
        File to = new File(root(), TRASH);
        to.mkdirs();
        String text = read(f);
        java.util.regex.Matcher m = Pattern.compile("\\]\\((\\.attachments/[^)]+)\\)").matcher(text);
        while (m.find()) {
            String rel = decode(m.group(1));
            File from = new File(f.getParentFile(), rel);
            File dst = new File(to, rel);
            if (from.isFile() && !dst.exists()) {
                dst.getParentFile().mkdirs();
                from.renameTo(dst);
            }
        }
        Files.move(f.toPath(), unique(to, f.getName().replaceAll("\\.[^.]*$", ""), ".md").toPath());
    }

    /** Copies a file in beside a note; gives the link to write. */
    static String attach(File noteDir, String name, InputStream from) throws IOException {
        File dir = new File(noteDir, ATTACH);
        dir.mkdirs();
        int dot = name.lastIndexOf('.');
        File to = unique(dir, cleanName(dot < 0 ? name : name.substring(0, dot)), dot < 0 ? "" : name.substring(dot));
        Files.copy(from, to.toPath());
        return link(ATTACH + "/" + to.getName());
    }

    static String link(String rel) {
        return rel.replace(" ", "%20").replace("(", "%28").replace(")", "%29");
    }

    static String decode(String path) {
        return path.replace("%20", " ").replace("%28", "(").replace("%29", ")");
    }
}
