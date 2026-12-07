package ua.memrium.mobile;

import android.content.BroadcastReceiver;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.media.MediaScannerConnection;
import android.util.Log;

/**
 * Puts a picture that the computer copied to the phone onto the clipboard, ready to be pasted into any program
 * (prototype of "drop into a phone window", see LINK.md). Only adb can send to it: the manifest asks for
 * android.permission.DUMP, which ordinary programs do not have.
 */
public class PasteReceiver extends BroadcastReceiver {
    @Override
    public void onReceive(Context context, Intent intent) {
        String path = intent.getStringExtra("path");
        if (path == null) return;
        PendingResult result = goAsync();
        Context app = context.getApplicationContext();
        // the media store gives the file a content:// address that the pasting program is allowed to open
        MediaScannerConnection.scanFile(app, new String[] {path}, null, (scanned, uri) -> {
            try {
                if (uri == null) throw new IllegalStateException("not a picture the phone knows");
                app.getSystemService(ClipboardManager.class)
                        .setPrimaryClip(ClipData.newUri(app.getContentResolver(), "Memrium", uri));
                result.setResultCode(1);
                result.setResultData(uri.toString());
            } catch (RuntimeException e) {
                Log.w("memrium-link", "paste: " + e);
                result.setResultCode(2);
                result.setResultData(e.toString());
            }
            result.finish();
        });
    }
}
