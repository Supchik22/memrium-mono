package ua.memrium.mobile;

import android.content.Context;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import java.io.ByteArrayInputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * Ads and trackers: fetches the filter lists from their authors (again after four days), has the native engine built
 * from them, and answers for each request of a page. Requests come on WebView's own threads.
 */
final class Shield {
    private static final long OLD = 4L * 24 * 3600 * 1000;
    private static final long LARGEST = 20L << 20;

    private static final ExecutorService worker = Executors.newSingleThreadExecutor();
    private static final Handler main = new Handler(Looper.getMainLooper());

    private static volatile boolean ready;
    private static volatile boolean busy;
    private static volatile String problem;

    private static volatile boolean on = true;
    private static volatile Set<String> unblocked;

    private static File folder(Context c) {
        return new File(Web.folder(c), "filters");
    }

    static void settings(Prefs p) {
        on = p.block();
        unblocked = p.unblocked();
    }

    /** Loads what is here, then fetches what is old or missing (`all`: every list). `done` runs on the main thread. */
    static void refresh(Context context, boolean all, Runnable done) {
        Context c = context.getApplicationContext();
        if (busy) return;
        busy = true;
        worker.execute(() -> {
            File dir = folder(c);
            dir.mkdirs();
            problem = null;
            if (!ready) ready = Web.nativeShieldLoad(dir.getAbsolutePath());
            boolean fresh = false;
            for (String line : Web.nativeLists().split("\n")) {
                String[] f = line.split("\t");
                if (f.length != 2) continue;
                File file = new File(dir, f[0] + ".txt");
                if (!all && file.isFile() && System.currentTimeMillis() - file.lastModified() < OLD) continue;
                try {
                    fetch(f[1], file);
                    fresh = true;
                } catch (IOException e) {
                    problem = "Some filter lists could not be fetched";
                }
            }
            if (fresh) ready = Web.nativeShieldLoad(dir.getAbsolutePath());
            busy = false;
            if (done != null) main.post(done);
        });
    }

    private static void fetch(String from, File to) throws IOException {
        File part = new File(to.getPath() + ".part");
        HttpURLConnection net = (HttpURLConnection) new URL(from).openConnection();
        net.setConnectTimeout(20000);
        net.setReadTimeout(30000);
        try (InputStream in = net.getInputStream()) {
            if (net.getResponseCode() != 200) throw new IOException("status " + net.getResponseCode());
            Files.copy(in, part.toPath(), StandardCopyOption.REPLACE_EXISTING);
        } finally {
            net.disconnect();
        }
        byte[] head = new byte[64];
        int n;
        try (InputStream in = Files.newInputStream(part.toPath())) {
            n = in.read(head);
        }
        // an error page of some network is not a filter list
        if (n <= 0 || part.length() > LARGEST || !new String(head, 0, n, "UTF-8").trim().startsWith("[")) {
            part.delete();
            throw new IOException("not a filter list");
        }
        Files.move(part.toPath(), to.toPath(), StandardCopyOption.REPLACE_EXISTING);
    }

    static String status() {
        if (busy) return ready ? "Updating the filter lists…" : "Preparing the filter lists…";
        if (problem != null) return problem;
        return ready ? "EasyList, EasyPrivacy, RU AdList" : "No filter lists yet";
    }

    static String site(String url) {
        if (url == null) return "";
        String host = Uri.parse(url).getHost();
        if (host == null) return "";
        host = host.toLowerCase(Locale.ROOT);
        return host.startsWith("www.") ? host.substring(4) : host;
    }

    static boolean activeOn(String page) {
        if (!on) return false;
        String host = site(page);
        Set<String> left = unblocked;
        if (left != null) {
            for (String s : left) {
                if (host.equals(s) || host.endsWith("." + s)) return false;
            }
        }
        return true;
    }

    /** What a request may be, as filter lists name it; WebView does not say. */
    private static String kinds(WebResourceRequest r) {
        String accept = "";
        for (Map.Entry<String, String> h : r.getRequestHeaders().entrySet()) {
            if (h.getKey().equalsIgnoreCase("Accept")) accept = h.getValue();
        }
        if (accept.startsWith("text/html")) return "subdocument";
        if (accept.startsWith("text/css")) return "stylesheet";
        if (accept.startsWith("image/")) return "image";
        String path = r.getUrl().getPath();
        String end = path == null ? "" : path.substring(path.lastIndexOf('.') + 1).toLowerCase(Locale.ROOT);
        switch (end) {
            case "js":
            case "mjs":
                return "script";
            case "css":
                return "stylesheet";
            case "png": case "jpg": case "jpeg": case "gif": case "webp": case "svg": case "ico": case "avif":
                return "image";
            case "woff": case "woff2": case "ttf": case "otf":
                return "font";
            case "mp4": case "webm": case "m3u8": case "mp3": case "m4s":
                return "media";
            default:
                return "script,xmlhttprequest";
        }
    }

    /** An empty answer in place of a request the lists block, or null to let it through. */
    static WebResourceResponse intercept(String page, WebResourceRequest r) {
        if (!ready || r.isForMainFrame() || !activeOn(page)) return null;
        String scheme = r.getUrl().getScheme();
        if (!"http".equals(scheme) && !"https".equals(scheme)) return null;
        if (!Web.nativeBlocks(r.getUrl().toString(), page == null ? "" : page, kinds(r))) return null;
        return new WebResourceResponse("text/plain", "utf-8", new ByteArrayInputStream(new byte[0]));
    }

    /** Script that hides what the lists name for this page, or null. */
    static String hiding(String page) {
        if (!ready || !activeOn(page)) return null;
        String style = Web.nativeStyle(page);
        if (style == null || style.isEmpty()) return null;
        return "(function(c){var s=document.getElementById('memrium-shield')||document.createElement('style');"
                + "s.id='memrium-shield';s.textContent=c;(document.head||document.documentElement).appendChild(s)})("
                + org.json.JSONObject.quote(style) + ")";
    }
}
