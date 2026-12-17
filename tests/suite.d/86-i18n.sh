# Svelte runs npm run i18n:check in app/ui. These scans cover the frozen frontend.
echo "[-] Running web UI translation tests..."
python3 "$SCRIPT_DIR/test_webui_hardcoded_text.py"
# the hard-coded text check and the escape scan find each form they are meant to find
python3 "$SCRIPT_DIR/test_webui_hardcoded_text_cases.py"
if command -v node >/dev/null 2>&1; then
    node "$SCRIPT_DIR/test_frontend_views_translated.mjs"
    node "$SCRIPT_DIR/test_i18n_checker.mjs"
    node "$SCRIPT_DIR/test_webui_rows_translated.mjs"
    node "$SCRIPT_DIR/test_webui_i18n_fill.mjs"
    node "$REPO_ROOT/frontend/scripts/i18n-check.js" "$REPO_ROOT/frontend" >/dev/null
    echo "    i18n checker: frozen UI ok"
else
    echo "    (node not found, translation checks skipped)"
fi
