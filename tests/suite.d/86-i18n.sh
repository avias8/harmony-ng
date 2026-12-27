# Svelte runs npm run i18n:check in app/ui. Keep the Python hardcoded-text scan checks.
echo "[-] Running web UI translation tests..."
python3 "$SCRIPT_DIR/test_webui_hardcoded_text.py"
python3 "$SCRIPT_DIR/test_webui_hardcoded_text_cases.py"
