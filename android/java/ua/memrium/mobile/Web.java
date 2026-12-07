package ua.memrium.mobile;

import android.content.Context;
import java.io.File;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;
import org.json.JSONTokener;

/**
 * The browser's store and blocker, which live in the native library (web.rs over web/core) so that the screens and the
 * Link service share them and the merging is the same code as on the computer.
 */
final class Web {
    static {
        System.loadLibrary("memrium_mobile");
    }

    private static native String nativeCall(String dir, String request);
    static native String nativeLists();
    static native boolean nativeShieldLoad(String dir);
    static native boolean nativeBlocks(String url, String source, String kinds);
    static native String nativeStyle(String url);

    static File folder(Context c) {
        return new File(c.getFilesDir(), "web");
    }

    /** Asks the store: "op" and then pairs of name and value. */
    private static Object ask(Context c, String op, Object... pairs) {
        try {
            JSONObject q = new JSONObject().put("op", op);
            for (int i = 0; i + 1 < pairs.length; i += 2) q.put((String) pairs[i], pairs[i + 1]);
            String answer = nativeCall(folder(c).getAbsolutePath(), q.toString());
            return answer == null ? null : new JSONTokener(answer).nextValue();
        } catch (JSONException e) {
            return null;
        }
    }

    static void tell(Context c, String op, Object... pairs) {
        ask(c, op, pairs);
    }

    static boolean yes(Context c, String op, Object... pairs) {
        return Boolean.TRUE.equals(ask(c, op, pairs));
    }

    static String string(Context c, String op, Object... pairs) {
        Object a = ask(c, op, pairs);
        return a instanceof String ? (String) a : null;
    }

    static JSONArray list(Context c, String op, Object... pairs) {
        Object a = ask(c, op, pairs);
        return a instanceof JSONArray ? (JSONArray) a : new JSONArray();
    }

    static JSONObject object(Context c, String op, Object... pairs) {
        Object a = ask(c, op, pairs);
        return a instanceof JSONObject ? (JSONObject) a : new JSONObject();
    }
}
