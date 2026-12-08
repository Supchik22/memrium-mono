package ua.memrium.mobile;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.ServiceInfo;
import android.graphics.Bitmap;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaMetadata;
import android.media.MediaPlayer;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.util.Size;
import java.util.ArrayList;
import java.util.Collections;
import java.util.List;
import java.util.Random;

/**
 * Memrium Endorphin's playback: the queue, the system's MediaPlayer (it plays Opus, MP3, FLAC, AAC, Ogg), a media session
 * for the lock screen, headphones and the notification, and the listening history (`Recorder.own`, when it is on).
 * MusicActivity drives it through the static methods; it runs as a foreground service while something plays.
 */
public class MusicService extends Service {
    /** A song of the phone's music, as MediaStore knows it. */
    static final class Song {
        final long id, albumId, duration;
        final String title, artist, album;
        final int track;
        /** The file itself (MediaStore's DATA), for the cover in its tags: Android reads none from Ogg and Opus. */
        String path = "";

        Song(long id, String title, String artist, String album, long albumId, long duration, int track) {
            this.id = id;
            this.title = title;
            this.artist = artist;
            this.album = album;
            this.albumId = albumId;
            this.duration = duration;
            this.track = track;
        }

        Uri uri() {
            return Uri.withAppendedPath(android.provider.MediaStore.Audio.Media.EXTERNAL_CONTENT_URI, Long.toString(id));
        }
    }

    static final int REPEAT_OFF = 0, REPEAT_ALL = 1, REPEAT_ONE = 2;
    private static final String CHANNEL = "music";
    private static final int NOTICE = 7;
    /** How often what plays is told to the history. */
    private static final long TICK_MS = 2000;

    /** The running service, or null. */
    static MusicService it;
    /** A queue asked for before the service was up. */
    private static List<Song> asked;
    private static int askedAt;

    private final Handler handler = new Handler(Looper.getMainLooper());
    private final List<Song> queue = new ArrayList<>();
    /** The order songs are played in: indexes into queue (shuffled or not). */
    private final List<Integer> order = new ArrayList<>();
    private int at = -1;
    private boolean shuffle;
    private int repeat = REPEAT_OFF;
    private MediaPlayer player;
    private boolean prepared;
    private MediaSession session;
    private AudioManager audio;
    private AudioFocusRequest focus;
    private boolean pausedByLoss;
    /** Songs that would not play, one after the other: a whole queue of them stops the player. */
    private int failures;
    private boolean noisyOn;
    private Bitmap cover;
    private long coverOf = -1;

    private final BroadcastReceiver noisy = new BroadcastReceiver() {
        @Override
        public void onReceive(Context c, Intent i) {
            // headphones out: the room should not hear it
            pause();
        }
    };

    private final Runnable tick = new Runnable() {
        @Override
        public void run() {
            tell();
            handler.postDelayed(this, TICK_MS);
        }
    };

    // ---- what MusicActivity calls ----

    /** Plays `songs` from `start` on, as a new queue. */
    static void play(Context c, List<Song> songs, int start) {
        if (songs.isEmpty()) return;
        if (it != null) {
            it.load(songs, start);
            return;
        }
        asked = new ArrayList<>(songs);
        askedAt = start;
        c.startForegroundService(new Intent(c, MusicService.class));
    }

    static Song current() {
        MusicService s = it;
        return s == null || s.at < 0 || s.at >= s.order.size() ? null : s.queue.get(s.order.get(s.at));
    }

    static boolean playing() {
        MusicService s = it;
        return s != null && s.player != null && s.prepared && s.player.isPlaying();
    }

    static long position() {
        MusicService s = it;
        return s == null || s.player == null || !s.prepared ? 0 : s.player.getCurrentPosition();
    }

    static boolean shuffled() {
        return it != null && it.shuffle;
    }

    static int repeating() {
        return it == null ? REPEAT_OFF : it.repeat;
    }

    static void toggle() {
        if (it == null) return;
        if (playing()) it.pause();
        else it.resume();
    }

    static void next() {
        if (it != null) it.skip(1, true);
    }

    static void previous() {
        if (it == null) return;
        // a few seconds in, back to the start of this one
        if (position() > 3000) it.seek(0);
        else it.skip(-1, true);
    }

    static void seekTo(long ms) {
        if (it != null) it.seek(ms);
    }

    static void setShuffle(boolean on) {
        if (it == null) return;
        it.shuffle = on;
        it.reorder();
        it.publish();
    }

    static void cycleRepeat() {
        if (it == null) return;
        it.repeat = (it.repeat + 1) % 3;
        it.publish();
    }

    // ---- the service ----

    @Override
    public void onCreate() {
        super.onCreate();
        it = this;
        audio = getSystemService(AudioManager.class);
        AudioAttributes music = new AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                .build();
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                .setAudioAttributes(music)
                .setOnAudioFocusChangeListener(this::focusChanged, handler)
                .build();
        session = new MediaSession(this, "Memrium Endorphin");
        session.setCallback(new MediaSession.Callback() {
            @Override
            public void onPlay() {
                resume();
            }

            @Override
            public void onPause() {
                pause();
            }

            @Override
            public void onSkipToNext() {
                skip(1, true);
            }

            @Override
            public void onSkipToPrevious() {
                previous();
            }

            @Override
            public void onSeekTo(long ms) {
                seek(ms);
            }

            @Override
            public void onStop() {
                stopSelf();
            }
        }, handler);
        session.setActive(true);
        getSystemService(NotificationManager.class).createNotificationChannel(
                new NotificationChannel(CHANNEL, "Music playing", NotificationManager.IMPORTANCE_LOW));
        foreground();
        handler.postDelayed(tick, TICK_MS);
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int id) {
        String action = intent == null ? null : intent.getAction();
        if (asked != null) {
            List<Song> songs = asked;
            asked = null;
            load(songs, askedAt);
        } else if ("toggle".equals(action)) {
            toggle();
        } else if ("next".equals(action)) {
            skip(1, true);
        } else if ("previous".equals(action)) {
            previous();
        } else if ("stop".equals(action)) {
            stopSelf();
        } else if (current() == null) {
            stopSelf();
        }
        return START_NOT_STICKY;
    }

    @Override
    public void onDestroy() {
        tell();
        // the history closes the song going on
        Recorder.own(this, false, "", "", "", 0, -1);
        handler.removeCallbacksAndMessages(null);
        quiet();
        stopForeground(STOP_FOREGROUND_REMOVE);
        if (player != null) player.release();
        player = null;
        audio.abandonAudioFocusRequest(focus);
        session.release();
        it = null;
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }

    private void load(List<Song> songs, int start) {
        tell();
        queue.clear();
        queue.addAll(songs);
        order.clear();
        at = -1;
        reorder();
        int i = order.indexOf(Math.max(0, Math.min(start, songs.size() - 1)));
        if (shuffle) {
            // the chosen one first, then the rest in their shuffled order
            Collections.swap(order, 0, i);
            at = 0;
        } else {
            at = i;
        }
        failures = 0;
        open(true);
    }

    /** Builds the order again, keeping the song going on where it is. */
    private void reorder() {
        Integer now = at >= 0 && at < order.size() ? order.get(at) : null;
        order.clear();
        for (int i = 0; i < queue.size(); i++) order.add(i);
        if (shuffle) {
            Collections.shuffle(order, new Random());
            if (now != null) {
                order.remove(now);
                order.add(0, now);
            }
            at = 0;
        } else {
            at = now == null ? 0 : now;
        }
    }

    private void open(boolean start) {
        Song s = current();
        if (s == null) return;
        if (player != null) player.release();
        prepared = false;
        player = new MediaPlayer();
        player.setAudioAttributes(new AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                .build());
        player.setWakeMode(this, android.os.PowerManager.PARTIAL_WAKE_LOCK);
        player.setOnPreparedListener(p -> {
            prepared = true;
            failures = 0;
            if (start) resume();
            else publish();
        });
        player.setOnCompletionListener(p -> {
            tell();
            if (repeat == REPEAT_ONE) {
                seek(0);
                resume();
            } else {
                skip(1, false);
            }
        });
        player.setOnErrorListener((p, what, extra) -> {
            handler.post(this::failed);
            return true;
        });
        try {
            player.setDataSource(this, s.uri());
            player.prepareAsync();
        } catch (Exception e) {
            handler.post(this::failed);
        }
        publish();
    }

    /** A file that will not play: on to the next one, unless none of them would. */
    private void failed() {
        prepared = false;
        if (++failures >= queue.size()) {
            publish();
            return;
        }
        skip(1, false);
    }

    /** One song on (`by` 1) or back (-1). `asked` is a press of Next: the end of the queue then wraps around. */
    private void skip(int by, boolean asked) {
        if (order.isEmpty()) return;
        tell();
        int to = at + by;
        if (to >= order.size()) {
            if (repeat == REPEAT_ALL || asked) {
                to = 0;
            } else {
                // the end of the queue: stop at the start of the last song
                seek(0);
                pause();
                return;
            }
        }
        if (to < 0) to = repeat == REPEAT_ALL ? order.size() - 1 : 0;
        at = to;
        open(true);
    }

    private void resume() {
        if (player == null || !prepared) return;
        if (audio.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_GRANTED) return;
        player.setVolume(1f, 1f);
        player.start();
        pausedByLoss = false;
        if (!noisyOn) {
            registerReceiver(noisy, new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY));
            noisyOn = true;
        }
        foreground();
        publish();
        tell();
    }

    private void pause() {
        if (player != null && prepared && player.isPlaying()) player.pause();
        quiet();
        publish();
        tell();
        // the notice stays, but it may be swiped away and the system may stop us
        stopForeground(STOP_FOREGROUND_DETACH);
    }

    private void quiet() {
        if (noisyOn) {
            unregisterReceiver(noisy);
            noisyOn = false;
        }
    }

    private void seek(long ms) {
        if (player != null && prepared) player.seekTo((int) Math.max(0, ms));
        publish();
    }

    private void focusChanged(int change) {
        switch (change) {
            case AudioManager.AUDIOFOCUS_LOSS:
                pause();
                break;
            case AudioManager.AUDIOFOCUS_LOSS_TRANSIENT:
                // a call or a voice message: on again after it
                if (playing()) {
                    pause();
                    pausedByLoss = true;
                }
                break;
            case AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK:
                if (player != null && prepared) player.setVolume(0.25f, 0.25f);
                break;
            case AudioManager.AUDIOFOCUS_GAIN:
                if (player != null && prepared) player.setVolume(1f, 1f);
                if (pausedByLoss) resume();
                break;
        }
    }

    /** The history learns what plays now (MusicActivity's Statistics page reads it). */
    private void tell() {
        Song s = current();
        if (s == null) return;
        Recorder.own(this, playing(), s.title, s.artist, s.album, s.duration, position());
    }

    private Bitmap coverOf(Song s) {
        if (s.albumId != coverOf) {
            coverOf = s.albumId;
            try {
                cover = getContentResolver().loadThumbnail(s.uri(), new Size(512, 512), null);
            } catch (Exception e) {
                // Ogg and Opus: Android reads no cover from them, ours does
                cover = MusicActivity.ownCover(s.path, 512);
            }
        }
        return cover;
    }

    /** The session, the notice and the screen learn the state. */
    private void publish() {
        Song s = current();
        boolean on = playing();
        long actions = PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE
                | PlaybackState.ACTION_SKIP_TO_NEXT | PlaybackState.ACTION_SKIP_TO_PREVIOUS | PlaybackState.ACTION_SEEK_TO
                | PlaybackState.ACTION_STOP;
        session.setPlaybackState(new PlaybackState.Builder()
                .setActions(actions)
                .setState(on ? PlaybackState.STATE_PLAYING : PlaybackState.STATE_PAUSED, position(), on ? 1f : 0f)
                .build());
        if (s != null) {
            MediaMetadata.Builder m = new MediaMetadata.Builder()
                    .putString(MediaMetadata.METADATA_KEY_TITLE, s.title)
                    .putString(MediaMetadata.METADATA_KEY_ARTIST, s.artist)
                    .putString(MediaMetadata.METADATA_KEY_ALBUM, s.album)
                    .putLong(MediaMetadata.METADATA_KEY_DURATION, s.duration);
            Bitmap b = coverOf(s);
            if (b != null) m.putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, b);
            session.setMetadata(m.build());
        }
        getSystemService(NotificationManager.class).notify(NOTICE, notice());
        MusicActivity.changed();
    }

    private Notification.Action button(int icon, String says, String name, int code) {
        return new Notification.Action.Builder(android.graphics.drawable.Icon.createWithResource("android", icon), says,
                action(name, code)).build();
    }

    private PendingIntent action(String name, int code) {
        return PendingIntent.getService(this, code, new Intent(this, MusicService.class).setAction(name),
                PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    private Notification notice() {
        Song s = current();
        boolean on = playing();
        Notification.Builder b = new Notification.Builder(this, CHANNEL)
                .setSmallIcon(android.R.drawable.ic_media_play)
                .setContentTitle(s == null ? "Memrium Endorphin" : s.title)
                .setContentText(s == null ? "" : s.artist)
                .setOngoing(on)
                .setShowWhen(false)
                .setVisibility(Notification.VISIBILITY_PUBLIC)
                .setContentIntent(PendingIntent.getActivity(this, 0, new Intent(this, MusicActivity.class),
                        PendingIntent.FLAG_IMMUTABLE))
                .setDeleteIntent(action("stop", 4))
                .addAction(button(android.R.drawable.ic_media_previous, "Previous", "previous", 1))
                .addAction(button(on ? android.R.drawable.ic_media_pause : android.R.drawable.ic_media_play, on ? "Pause" : "Play", "toggle", 2))
                .addAction(button(android.R.drawable.ic_media_next, "Next", "next", 3))
                .setStyle(new Notification.MediaStyle().setMediaSession(session.getSessionToken()).setShowActionsInCompactView(0, 1, 2));
        if (s != null) {
            Bitmap c = coverOf(s);
            if (c != null) b.setLargeIcon(c);
        }
        return b.build();
    }

    private void foreground() {
        Notification n = notice();
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(NOTICE, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
        } else {
            startForeground(NOTICE, n);
        }
    }
}
