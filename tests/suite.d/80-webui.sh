# Svelte has its own unit and browser jobs. Keep cross-checks and frozen frontend tests.
webui_node_test() {
    if command -v node >/dev/null 2>&1; then
        node "$SCRIPT_DIR/$1"
    else
        echo "    (node not found, $1 skipped)"
    fi
}
echo "[-] Running web UI tests..."
webui_node_test test_frontend_auth.mjs
webui_node_test test_frontend_connection.mjs
webui_node_test test_webui_keymap_load.mjs
webui_node_test test_webui_map_identity.mjs
webui_node_test test_webui_numpad.mjs
webui_node_test test_webui_command_port.mjs
webui_node_test test_webui_test_blast_repeats.mjs
webui_node_test test_webui_blaster_assignment.mjs
webui_node_test test_webui_remote_slots.mjs
webui_node_test test_web_hub_ram.mjs
# Both UIs draw the home control keys where the remote sends them: Light 2 is Ha2 (#825)
webui_node_test test_webui_home_keys.mjs
# Neither web UI loads the Hub's root, which opens the new app (/app/)
python3 "$SCRIPT_DIR/test_webui_root_links.py"
webui_node_test test_frontend_b25.mjs
webui_node_test test_webui_dead_routes.mjs
python3 "$SCRIPT_DIR/test_webui_routes.py"
python3 "$SCRIPT_DIR/test_webui_packaging.py"
webui_node_test test_webui_i18n.mjs
webui_node_test test_webui_usb_wifi_toggle.mjs
webui_node_test test_webui_update_banner.mjs
webui_node_test test_webui_plugin_fields.mjs
webui_node_test test_webui_plugin_library.mjs
webui_node_test test_webui_matter_keys.mjs
webui_node_test test_webui_network_pairing.mjs
webui_node_test test_webui_bt_pair_poll.mjs
