package io.github.avias8.harmonyng.android;

import android.animation.ValueAnimator;
import android.app.NativeActivity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.res.Configuration;
import android.graphics.Insets;
import android.os.Build;
import android.os.Bundle;
import android.os.PersistableBundle;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;
import android.net.Uri;
import java.io.File;
import java.io.InputStream;
import java.io.OutputStream;
import java.nio.file.Files;
import android.provider.Settings;
import android.text.InputType;
import android.text.format.DateFormat;
import android.view.View;
import android.view.WindowInsetsController;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import java.nio.charset.StandardCharsets;
import java.text.SimpleDateFormat;
import java.util.Arrays;
import java.util.Date;
import java.util.Locale;

/** One Android window hosts the GPUI Companion and Setup views. */
public final class HarmonyActivity extends NativeActivity {
    private AlertDialog editor;
    private long document;
    private int limit;
    private File export;
    private boolean importing;
    private static final int PICK = 2001;
    private native void complete(long request, byte[] value);
    private native void navigateBack();
    native void controlAction(long revision, int index, int action);
    private ControlLayer controls;

    /**
     * The Companion's sizes are in units of the display's density, which the person's text size
     * doesn't change. Larger text enlarges everything instead, as far as the screen stays at
     * least 320 units wide.
     */
    @Override protected void attachBaseContext(Context base) {
        super.attachBaseContext(base);
        Configuration now = base.getResources().getConfiguration();
        float room = now.smallestScreenWidthDp / 320f;
        float scale = Math.min(Math.min(now.fontScale, 1.6f), room);
        if (scale <= 1.01f || !base.getPackageName().contains(".companion")) return;
        Configuration larger = new Configuration();
        larger.densityDpi = Math.round(now.densityDpi * scale);
        larger.fontScale = 1f;
        applyOverrideConfiguration(larger);
    }

    /** "Remove animations" in the accessibility settings. */
    public boolean animationsOff() {
        return !ValueAnimator.areAnimatorsEnabled();
    }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        drawBehindBars();
    }

    // GPUI fills the window and reads its safe area from where NativeActivity's own
    // view sits in it. Keep that view clear of the bars, the cutout and the keyboard.
    @SuppressWarnings("deprecation")
    private void drawBehindBars() {
        View decor = getWindow().getDecorView();
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
        } else {
            decor.setSystemUiVisibility(View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION);
        }
        View panel = ((ViewGroup) findViewById(android.R.id.content)).getChildAt(0);
        decor.setOnApplyWindowInsetsListener((view, insets) -> {
            int left, top, right, bottom;
            if (Build.VERSION.SDK_INT >= 30) {
                Insets safe = insets.getInsets(WindowInsets.Type.systemBars()
                    | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                left = safe.left; top = safe.top; right = safe.right; bottom = safe.bottom;
            } else {
                left = insets.getSystemWindowInsetLeft(); top = insets.getSystemWindowInsetTop();
                right = insets.getSystemWindowInsetRight(); bottom = insets.getSystemWindowInsetBottom();
            }
            ViewGroup.MarginLayoutParams place = (ViewGroup.MarginLayoutParams) panel.getLayoutParams();
            if (place.leftMargin != left || place.topMargin != top
                    || place.rightMargin != right || place.bottomMargin != bottom) {
                place.setMargins(left, top, right, bottom);
                panel.setLayoutParams(place);
            }
            return insets;
        });
    }

    boolean hasEditor() { return editor != null || document != 0; }

    public void controls(long revision, String json) {
        runOnUiThread(() -> {
            if (isFinishing() || isDestroyed()) return;
            if (controls == null) {
                controls = new ControlLayer(this);
                addContentView(controls, new android.view.ViewGroup.LayoutParams(-1, -1));
            }
            controls.present(revision, json);
        });
    }
    private boolean backReady;

    public void listenForBack() {
        runOnUiThread(() -> {
            if (backReady || isDestroyed()) return;
            backReady = true;
            if (Build.VERSION.SDK_INT >= 33) {
                getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::navigateBack);
            }
        });
    }

    @Override public boolean dispatchKeyEvent(KeyEvent event) {
        if (controls != null && !hasEditor() && controls.navigate(event)) return true;
        if (backReady && editor == null && event.getKeyCode() == KeyEvent.KEYCODE_BACK) {
            if (event.getAction() == KeyEvent.ACTION_UP && !event.isCanceled()) navigateBack();
            return true;
        }
        return super.dispatchKeyEvent(event);
    }

    @SuppressWarnings("deprecation")
    @Override public void onBackPressed() {
        if (backReady) navigateBack();
        else super.onBackPressed();
    }

    public void hint(String text) {
        runOnUiThread(() -> Toast.makeText(this, text, Toast.LENGTH_SHORT).show());
    }

    public void tapFeedback() {
        runOnUiThread(() -> {
            if (!isDestroyed() && hasWindowFocus()) {
                getWindow().getDecorView().performHapticFeedback(
                    android.view.HapticFeedbackConstants.VIRTUAL_KEY);
            }
        });
    }

    private volatile boolean awake;
    private volatile boolean whole;

    public void keepAwake(boolean enabled) {
        if (enabled == awake) return;
        awake = enabled;
        runOnUiThread(() -> {
            if (isDestroyed() || isFinishing()) return;
            if (enabled) getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
            else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        });
    }

    /** Hides the system bars. Asked for on every frame, so only a change does anything. */
    @SuppressWarnings("deprecation")
    public void wholeScreen(boolean on) {
        if (on == whole) return;
        whole = on;
        runOnUiThread(() -> {
            if (isDestroyed() || isFinishing()) return;
            View decor = getWindow().getDecorView();
            if (Build.VERSION.SDK_INT >= 30) {
                WindowInsetsController bars = decor.getWindowInsetsController();
                if (bars == null) return;
                bars.setSystemBarsBehavior(WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                if (on) bars.hide(WindowInsets.Type.systemBars());
                else bars.show(WindowInsets.Type.systemBars());
            } else {
                int hidden = View.SYSTEM_UI_FLAG_FULLSCREEN | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                    | View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY;
                int now = decor.getSystemUiVisibility();
                decor.setSystemUiVisibility(on ? now | hidden : now & ~hidden);
            }
        });
    }

    /** The light the screen gives, 0 to 1. */
    public float brightness() {
        return Settings.System.getInt(getContentResolver(), Settings.System.SCREEN_BRIGHTNESS, 255) / 255f;
    }

    /** The time this many milliseconds from now, with 12 or 24 hours as the person set it. */
    public String timeIn(long ahead) {
        return DateFormat.getTimeFormat(this).format(new Date(System.currentTimeMillis() + ahead));
    }

    /** "Tuesday, December 22", in the person's own order and language. */
    public String today() {
        Locale locale = getResources().getConfiguration().getLocales().get(0);
        String pattern = DateFormat.getBestDateTimePattern(locale, "EEEEMMMMd");
        return new SimpleDateFormat(pattern, locale).format(new Date());
    }

    public void minimizePanel() {
        runOnUiThread(() -> moveTaskToBack(true));
    }

    // Called only from an explicit Paste action. Do not coerce a URI into
    // content, follow a provider or touch the clipboard on focus changes.
    public String pasteText() {
        try {
            ClipData clip = getSystemService(ClipboardManager.class).getPrimaryClip();
            if (clip == null || clip.getItemCount() == 0) return "";
            CharSequence value = clip.getItemAt(0).getText();
            return value == null || value.length() > 16384 ? "" : value.toString();
        } catch (RuntimeException unavailable) {
            return "";
        }
    }

    public boolean copyText(String value) {
        try {
            ClipData clip = ClipData.newPlainText("Harmony-NG", value);
            PersistableBundle flags = new PersistableBundle();
            flags.putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true);
            clip.getDescription().setExtras(flags);
            getSystemService(ClipboardManager.class).setPrimaryClip(clip);
            return true;
        } catch (RuntimeException unavailable) {
            return false;
        }
    }

    // A Hub can provide a release URL. Never treat it as an Android intent,
    // a local file or an arbitrary scheme. Do not pass authentication headers.
    public void openPage(String url) {
        runOnUiThread(() -> {
            try {
                if (!PageLink.allowed(url)) throw new IllegalArgumentException();
                Uri uri = Uri.parse(url);
                startActivity(new Intent(Intent.ACTION_VIEW, uri).addCategory(Intent.CATEGORY_BROWSABLE));
            } catch (RuntimeException unavailable) {
                Toast.makeText(this, "Cannot open this link on this device.", Toast.LENGTH_SHORT).show();
            }
        });
    }

    // Only the separate lab package has simulated Setup screens.
    public String example() {
        if (!getPackageName().endsWith(".lab")) return "";
        String name = getIntent().getStringExtra("example");
        return name != null && name.matches("[a-z0-9-]{1,48}") ? name : "";
    }

    public int prepareRuntime() throws Exception {
        return SetupRuntime.prepare(this);
    }

    public byte[] remoteRuntime() throws Exception {
        return SetupRuntime.handset(this);
    }

    public String remoteNetwork() {
        if (getPackageName().endsWith(".lab")) return "usb";
        return RemoteNetwork.inspect(this);
    }

    public long backupSpace() {
        return getFilesDir().getUsableSpace();
    }

    public int countRemoteHid() {
        return HubUsb.countRemotes(this);
    }

    public HubUsb openHid(boolean prompt, boolean remote) {
        return HubUsb.open(this, prompt, remote);
    }

    public byte[] vault(String scope, String operation, String id, byte[] data) throws Exception {
        if (getPackageName().endsWith(".lab") && scope.equals("companion")
                && operation.equals("write") &&
                (example().equals("vault-unavailable") ||
                 example().equals("vault-full") && data.length > 16)) {
            Arrays.fill(data, (byte) 0);
            throw new java.io.IOException("Simulated storage failure");
        }
        return SealedStore.apply(this, scope, operation, id, data);
    }

    // GPUI owns the view. A system editor supplies IME composition, selection,
    // paste, accessibility and hardware keyboard support on phones and Quest.
    public void interact(long request, String mode, String label, byte[] data) {
        runOnUiThread(() -> {
            try {
                if (isFinishing() || isDestroyed() || editor != null || document != 0) {
                    complete(request, null);
                    return;
                }
                if ("backup-open".equals(mode) || "backup-save".equals(mode)) {
                    boolean save = mode.equals("backup-save");
                    Intent pick = new Intent(save ? Intent.ACTION_CREATE_DOCUMENT : Intent.ACTION_OPEN_DOCUMENT)
                        .addCategory(Intent.CATEGORY_OPENABLE).setType("application/zip")
                        .putExtra(Intent.EXTRA_LOCAL_ONLY, true);
                    if (save) pick.putExtra(Intent.EXTRA_TITLE, "Harmony-NG-settings.zip");
                    if (pick.resolveActivity(getPackageManager()) == null) {
                        complete(request, new byte[0]);
                        return;
                    }
                    export = save ? new File(new String(data, StandardCharsets.UTF_8)) : null;
                    importing = !save;
                    document = request;
                    startActivityForResult(pick, PICK);
                    return;
                }
                if (mode.startsWith("file:")) {
                    limit = Integer.parseInt(mode.substring(5));
                    if (limit < 1 || limit > 16 * 1024 * 1024) throw new IllegalArgumentException();
                    Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                        .addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
                        .putExtra(Intent.EXTRA_LOCAL_ONLY, true);
                    if (pick.resolveActivity(getPackageManager()) == null) {
                        complete(request, new byte[0]);
                        return;
                    }
                    document = request;
                    startActivityForResult(pick, PICK);
                    return;
                }
                edit(request, mode, label, data);
            } catch (RuntimeException e) {
                if (document == request) {
                    document = 0;
                    export = null;
                    importing = false;
                    complete(request, new byte[0]);
                } else {
                    complete(request, null);
                }
            } finally {
                Arrays.fill(data, (byte) 0);
            }
        });
    }

    @Override protected void onActivityResult(int requestCode, int result, Intent data) {
        super.onActivityResult(requestCode, result, data);
        if (requestCode != PICK || document == 0) return;
        long id = document;
        File archive = export;
        boolean restore = importing;
        export = null;
        importing = false;
        document = 0;
        Uri uri = data == null ? null : data.getData();
        if (result != RESULT_OK || uri == null || !"content".equals(uri.getScheme())) {
            complete(id, null);
            return;
        }
        if (archive != null || restore) {
            new Thread(() -> transferSettings(id, archive, uri), "Settings file").start();
            return;
        }
        int max = limit;
        new Thread(() -> {
            try (InputStream stream = getContentResolver().openInputStream(uri)) {
                byte[] bytes = SetupRuntime.bounded(stream, max);
                complete(id, bytes);
                Arrays.fill(bytes, (byte) 0);
            } catch (Exception e) {
                complete(id, new byte[0]);
            }
        }, "Harmony document").start();
    }

    private void transferSettings(long id, File archive, Uri uri) {
        File stage = null;
        try {
            if (archive != null) {
                byte[] expected;
                try (OutputStream out = getContentResolver().openOutputStream(uri, "wt")) {
                    expected = BackupPair.write(getFilesDir(), archive, out);
                }
                try (InputStream in = getContentResolver().openInputStream(uri)) {
                    BackupPair.read(in, null, expected);
                }
                complete(id, new byte[]{1});
                return;
            }
            stage = Files.createTempDirectory(getFilesDir().toPath(), "settings-import-").toFile();
            try (InputStream in = getContentResolver().openInputStream(uri)) {
                String name = BackupPair.read(in, stage, null);
                complete(id, new File(stage, name).getPath().getBytes(StandardCharsets.UTF_8));
            }
        } catch (Exception failure) {
            if (stage != null) {
                File[] files = stage.listFiles();
                if (files != null) for (File file : files) file.delete();
                stage.delete();
            }
            complete(id, new byte[0]);
        }
    }

    private int dp(float value) {
        return Math.round(value * getResources().getDisplayMetrics().density);
    }

    private void edit(long request, String mode, String label, byte[] data) {
        boolean secret = "password".equals(mode);
        AlertDialog.Builder builder = new AlertDialog.Builder(this, R.style.Harmony_Editor);
        android.content.Context themed = builder.getContext();
        EditText field = new EditText(themed);
        field.setSingleLine(true);
        field.setSaveEnabled(false);
        field.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
        field.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS |
            (secret ? InputType.TYPE_TEXT_VARIATION_PASSWORD : InputType.TYPE_TEXT_VARIATION_NORMAL));
        field.setImeOptions(EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING |
            EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        field.setText(new String(data, StandardCharsets.UTF_8));
        field.setSelection(field.length());
        field.setTextSize(17);
        field.setBackgroundResource(R.drawable.editor_field);
        field.setPadding(dp(16), dp(14), dp(16), dp(14));

        TextView title = new TextView(themed);
        title.setText(label);
        title.setTextColor(getColor(R.color.text));
        title.setTextSize(20);
        title.setTypeface(android.graphics.Typeface.create("sans-serif-medium", 0));
        title.setAccessibilityHeading(true);
        title.setLabelFor(View.generateViewId());
        field.setId(title.getLabelFor());
        LinearLayout heading = new LinearLayout(themed);
        heading.setGravity(Gravity.CENTER_VERTICAL);
        heading.addView(title, new LinearLayout.LayoutParams(0, -2, 1));
        if (secret) heading.addView(reveal(field), new LinearLayout.LayoutParams(-2, dp(48)));

        LinearLayout box = new LinearLayout(themed);
        box.setOrientation(LinearLayout.VERTICAL);
        box.setPadding(dp(24), dp(12), dp(24), dp(4));
        box.addView(heading, new LinearLayout.LayoutParams(-1, dp(48)));
        LinearLayout.LayoutParams under = new LinearLayout.LayoutParams(-1, -2);
        under.topMargin = dp(8);
        box.addView(field, under);

        AlertDialog dialog = builder
            .setView(box)
            .setPositiveButton("Done", (d, which) -> {
                byte[] value = field.getText().toString().getBytes(StandardCharsets.UTF_8);
                complete(request, value);
                Arrays.fill(value, (byte) 0);
            })
            .setNegativeButton("Cancel", null).create();
        dialog.setOnDismissListener(d -> {
            field.getText().clear();
            editor = null;
            complete(request, null);
        });
        field.setOnEditorActionListener((v, action, key) -> {
            if (action != EditorInfo.IME_ACTION_DONE && action != EditorInfo.IME_NULL) return false;
            dialog.getButton(AlertDialog.BUTTON_POSITIVE).performClick();
            return true;
        });
        if (secret) dialog.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE
            | WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        dialog.getWindow().setGravity(Gravity.BOTTOM);
        field.requestFocus();
        dialog.show();
        // A sheet across a phone. On a wide screen it stays a readable width.
        int width = getWindow().getDecorView().getWidth();
        dialog.getWindow().setLayout(width > dp(640) ? dp(560) : -1, -2);
        for (int which : new int[]{AlertDialog.BUTTON_POSITIVE, AlertDialog.BUTTON_NEGATIVE}) {
            Button button = dialog.getButton(which);
            button.setAllCaps(false);
            button.setTextSize(16);
            button.setMinHeight(dp(48));
        }
        editor = dialog;
    }

    private Button reveal(EditText field) {
        Button show = new Button(field.getContext(), null, android.R.attr.borderlessButtonStyle);
        show.setAllCaps(false);
        show.setText("Show");
        show.setTextColor(getColor(R.color.accent));
        show.setContentDescription("Show password");
        show.setOnClickListener(view -> {
            boolean hidden = field.getTransformationMethod() != null;
            int at = field.getSelectionEnd();
            field.setTransformationMethod(hidden ? null
                : android.text.method.PasswordTransformationMethod.getInstance());
            field.setSelection(Math.max(at, 0));
            show.setText(hidden ? "Hide" : "Show");
            show.setContentDescription(hidden ? "Hide password" : "Show password");
        });
        return show;
    }

    @Override protected void onDestroy() {
        if (document != 0) complete(document, null);
        if (editor != null) editor.dismiss();
        super.onDestroy();
    }
}
