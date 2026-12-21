package ua.memrium.mobile;

import android.content.Context;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.location.GnssStatus;
import android.location.Location;
import android.location.LocationListener;
import android.location.LocationManager;
import android.os.Handler;
import android.os.Looper;
import java.nio.charset.StandardCharsets;

/**
 * Where the phone is, for the paired computer's maps. Off until the owner turns "Share my location" on (and allows the
 * location permission); while it is off nothing is asked of Android. The newest fix is kept in memory only.
 */
final class Place {
    /** the newest fix from the satellites, and from Wi-Fi networks and cell towers, kept apart so the computer can judge */
    private static volatile Location gnss, network;
    /** the satellite fix's time minus the phone's network clock when it came, seconds */
    private static volatile float skew = Float.NaN;
    /** what the receiver hears: seen, used, mean C/N0 of the used ones, its spread */
    private static volatile float[] sky;
    private static LocationListener listener;
    private static GnssStatus.Callback skyListener;

    private static SharedPreferences kept(Context c) {
        return c.getSharedPreferences("place", Context.MODE_PRIVATE);
    }

    static boolean wanted(Context c) {
        return kept(c).getBoolean("share", false);
    }

    static void wanted(Context c, boolean on) {
        kept(c).edit().putBoolean("share", on).apply();
        if (!on) stop(c);
    }

    static boolean allowed(Context c) {
        return c.checkSelfPermission("android.permission.ACCESS_FINE_LOCATION") == PackageManager.PERMISSION_GRANTED;
    }

    static boolean active(Context c) {
        return wanted(c) && allowed(c);
    }

    /** Starts listening to the sensors (satellites, and the network as a help indoors). Safe to call again. */
    static synchronized void start(Context c) {
        if (listener != null || !active(c)) return;
        LocationManager lm = c.getSystemService(LocationManager.class);
        listener = new LocationListener() {
            @Override
            public void onLocationChanged(Location l) {
                if (LocationManager.GPS_PROVIDER.equals(l.getProvider())) {
                    gnss = l;
                    skew = (l.getTime() - System.currentTimeMillis()) / 1000f;
                } else {
                    network = l;
                }
            }

            @Override
            public void onProviderEnabled(String p) {}

            @Override
            public void onProviderDisabled(String p) {}
        };
        skyListener = new GnssStatus.Callback() {
            @Override
            public void onSatelliteStatusChanged(GnssStatus st) {
                int seen = st.getSatelliteCount(), used = 0;
                double sum = 0, sq = 0;
                for (int i = 0; i < seen; i++) {
                    if (!st.usedInFix(i)) continue;
                    double c = st.getCn0DbHz(i);
                    used++;
                    sum += c;
                    sq += c * c;
                }
                float mean = used > 0 ? (float) (sum / used) : 0f;
                float spread = used > 1 ? (float) Math.sqrt(Math.max(0, sq / used - mean * mean)) : 0f;
                sky = new float[] {seen, used, mean, spread};
            }
        };
        try {
            for (String p : new String[] {LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER}) {
                if (lm.getProvider(p) != null) lm.requestLocationUpdates(p, 2000, 3, listener, Looper.getMainLooper());
            }
            lm.registerGnssStatusCallback(skyListener, new Handler(Looper.getMainLooper()));
            // (an old position is no news: only one from the last minute is shown)
            Location g = lm.getLastKnownLocation(LocationManager.GPS_PROVIDER);
            if (g != null && System.currentTimeMillis() - g.getTime() < 60000) gnss = g;
            Location n = lm.getLastKnownLocation(LocationManager.NETWORK_PROVIDER);
            if (n != null && System.currentTimeMillis() - n.getTime() < 60000) network = n;
        } catch (SecurityException e) {
            listener = null;
            skyListener = null;
        }
    }

    static synchronized void stop(Context c) {
        LocationManager lm = c.getSystemService(LocationManager.class);
        if (listener != null) {
            lm.removeUpdates(listener);
            listener = null;
        }
        if (skyListener != null) {
            lm.unregisterGnssStatusCallback(skyListener);
            skyListener = null;
        }
        gnss = null;
        network = null;
        sky = null;
        skew = Float.NaN;
    }

    private static String fix(String tag, Location l) {
        return tag + "\t" + l.getLatitude() + "\t" + l.getLongitude() + "\t" + (l.hasAccuracy() ? l.getAccuracy() : 5000f) + "\t" + l.getTime() / 1000 + "\n";
    }

    /**
     * For link.rs: null = sharing is off; empty = no position yet; else lines, each a tag and TAB-separated numbers:
     * "G lat lon accuracy seconds" (satellites), "N lat lon accuracy seconds" (Wi-Fi and towers),
     * "S seen used cn0 spread" (the sky), "K skew" (seconds).
     */
    static byte[] line(Context c) {
        if (!active(c)) return null;
        start(c);
        StringBuilder s = new StringBuilder();
        Location g = gnss, n = network;
        long now = System.currentTimeMillis();
        // a satellite fix that stopped coming (jammed) is not "now" after 20 s; a network one after 2 min
        if (g != null && now - g.getTime() < 20000) {
            s.append(fix("G", g));
            if (!Float.isNaN(skew)) s.append("K\t").append(skew).append("\n");
        }
        if (n != null && now - n.getTime() < 120000) s.append(fix("N", n));
        float[] k = sky;
        if (k != null) s.append("S\t").append((int) k[0]).append("\t").append((int) k[1]).append("\t").append(k[2]).append("\t").append(k[3]).append("\n");
        return s.toString().getBytes(StandardCharsets.UTF_8);
    }
}
