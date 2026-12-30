# Svelte has its own unit and browser jobs. Keep cross-checks that apply to app/ui.
echo "[-] Running web UI tests..."
if command -v node >/dev/null 2>&1; then
    node "$SCRIPT_DIR/test_web_hub_ram.mjs"
else
    echo "    (node not found, test_web_hub_ram.mjs skipped)"
fi
# The web UI does not load the Hub's root, which opens the app (/app/)
python3 "$SCRIPT_DIR/test_webui_root_links.py"
python3 "$SCRIPT_DIR/test_webui_routes.py"
python3 "$SCRIPT_DIR/test_webui_packaging.py"
python3 "$SCRIPT_DIR/test_webui_log_sources.py"
python3 "$SCRIPT_DIR/test_ui_escape_scan.py"
