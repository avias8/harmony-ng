package proof;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.Intent;
import android.graphics.Bitmap;
import android.os.*;
import android.view.*;
import java.io.*;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;

/** A separate, locally signed test APK. Capture the panel only, never headset passthrough. */
public final class Probe extends Instrumentation {
    private Bundle args;
    @Override public void onCreate(Bundle b) { args = b; start(); }

    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            String pkg = getTargetContext().getPackageName();
            Activity a = startActivitySync(new Intent(Intent.ACTION_MAIN)
                .setClassName(pkg, pkg + ".HarmonyActivity").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            Thread.sleep(2200);
            for (String step : args.getString("steps", "shot-home").split(",")) {
                String[] parts = step.split("-");
                switch (parts[0]) {
                    case "wait": Thread.sleep(Integer.parseInt(parts[1])); break;
                    case "shot": capture(a, parts[1]); break;
                    case "tap": gesture(Integer.parseInt(parts[1]), Integer.parseInt(parts[2]), 0, 0); break;
                    case "drag": gesture(Integer.parseInt(parts[1]), Integer.parseInt(parts[2]),
                        Integer.parseInt(parts[3]), Integer.parseInt(parts[4])); break;
                    case "back": sendKeyDownUpSync(KeyEvent.KEYCODE_BACK); break;
                    default: throw new IllegalArgumentException("Unknown step");
                }
            }
            finish(Activity.RESULT_OK, result);
        } catch (Throwable e) {
            result.putString("Error", android.util.Log.getStackTraceString(e));
            finish(Activity.RESULT_CANCELED, result);
        }
    }

    private void gesture(int x, int y, int endX, int endY) throws Exception {
        int moves = endX == 0 && endY == 0 ? 0 : 15;
        long start = SystemClock.uptimeMillis();
        for (int i = 0; i <= moves + 1; i++) {
            int action = i == 0 ? MotionEvent.ACTION_DOWN :
                (i > moves ? MotionEvent.ACTION_UP : MotionEvent.ACTION_MOVE);
            float t = moves == 0 ? 0 : Math.min(1, i / (float)moves);
            MotionEvent event = MotionEvent.obtain(start, SystemClock.uptimeMillis(), action,
                x + (endX - x) * t, y + (endY - y) * t, 0);
            event.setSource(InputDevice.SOURCE_TOUCHSCREEN);
            sendPointerSync(event);
            event.recycle();
            Thread.sleep(moves == 0 ? 85 : 23);
        }
        Thread.sleep(800);
    }

    private void capture(Activity a, String name) throws Exception {
        if (!name.matches("[A-Za-z0-9_]+")) throw new IllegalArgumentException("Bad file name");
        View v = a.getWindow().getDecorView();
        Bitmap b = Bitmap.createBitmap(v.getWidth(), v.getHeight(), Bitmap.Config.ARGB_8888);
        CountDownLatch done = new CountDownLatch(1);
        int[] status = {-1};
        runOnMainSync(() -> PixelCopy.request(a.getWindow(), b, value -> {
            status[0] = value;
            done.countDown();
        }, new Handler(Looper.getMainLooper())));
        if (!done.await(4, TimeUnit.SECONDS) || status[0] != PixelCopy.SUCCESS)
            throw new IOException("PixelCopy status " + status[0]);
        File file = new File(a.getExternalFilesDir(null), "test_" + name + ".png");
        try (FileOutputStream stream = new FileOutputStream(file)) {
            if (!b.compress(Bitmap.CompressFormat.PNG, 100, stream)) throw new IOException("PNG");
        }
        b.recycle();
        Bundle info = new Bundle();
        info.putString("Screenshot", file.getAbsolutePath());
        sendStatus(1, info);
    }
}
