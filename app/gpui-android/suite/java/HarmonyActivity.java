package io.github.avias8.harmonyng.android;

import android.app.NativeActivity;
import android.app.AlertDialog;
import android.content.Intent;
import android.net.Uri;
import java.io.InputStream;
import android.text.InputType;
import android.view.View;
import android.view.WindowManager;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import java.nio.charset.StandardCharsets;
import java.util.Arrays;

/** One Android window hosts the GPUI Companion and Setup views. */
public final class HarmonyActivity extends NativeActivity {
    private AlertDialog editor;
    private long document;
    private int limit;
    private static final int PICK = 2001;
    private native void complete(long request, byte[] value);

    public int prepareRuntime() throws Exception {
        return SetupRuntime.prepare(this);
    }

    public HubUsb openHub(boolean prompt) {
        return HubUsb.open(this, prompt);
    }

    public byte[] vault(String scope, String operation, String id, byte[] data) throws Exception {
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
                    startActivityForResult(pick, PICK);
                    document = request;
                    return;
                }
                edit(request, mode, label, data);
            } catch (RuntimeException e) {
                complete(request, null);
            } finally {
                Arrays.fill(data, (byte) 0);
            }
        });
    }

    @Override protected void onActivityResult(int requestCode, int result, Intent data) {
        super.onActivityResult(requestCode, result, data);
        if (requestCode != PICK || document == 0) return;
        long id = document;
        document = 0;
        Uri uri = data == null ? null : data.getData();
        if (result != RESULT_OK || uri == null || !"content".equals(uri.getScheme())) {
            complete(id, null);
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

    private void edit(long request, String mode, String label, byte[] data) {
        boolean secret = "password".equals(mode);
        EditText field = new EditText(this);
        field.setHint(label);
        field.setSingleLine(true);
        field.setSaveEnabled(false);
        field.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
        field.setInputType(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS |
            (secret ? InputType.TYPE_TEXT_VARIATION_PASSWORD : InputType.TYPE_TEXT_VARIATION_NORMAL));
        field.setImeOptions(EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING |
            EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        field.setText(new String(data, StandardCharsets.UTF_8));
        field.setSelection(field.length());
        int margin = (int) (20 * getResources().getDisplayMetrics().density);
        android.widget.FrameLayout box = new android.widget.FrameLayout(this);
        box.setPadding(margin, 0, margin, 0);
        box.addView(field);
        AlertDialog dialog = new AlertDialog.Builder(this)
            .setTitle(label)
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
        dialog.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE);
        field.requestFocus();
        dialog.show();
        editor = dialog;
    }

    @Override protected void onDestroy() {
        if (document != 0) complete(document, null);
        if (editor != null) editor.dismiss();
        super.onDestroy();
    }
}
