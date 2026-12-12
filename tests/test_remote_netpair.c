/* Device controls, scoped pairing prompts, hardware keys and touchscreen. */
#include <stdio.h>
#include <string.h>

#include "remote/remote_state.h"
#include "remote/remote_rf_sync.h"
#include "remote/remote_ui.h"

static int s_fail;
#define CHECK(cond, msg) do { if (!(cond)) { printf("[-] %s\n", msg); s_fail = 1; } else printf("[+] %s\n", msg); } while (0)

static uint8_t s_sent[16][25];
static int s_nsent;
void __wrap_rf_send_pair_input(const uint8_t *p, int len) {
    if (s_nsent < 16) {
        memset(s_sent[s_nsent], 0, 25);
        memcpy(s_sent[s_nsent], p, (size_t)len);
        s_nsent++;
    }
}
static const uint8_t *last(void) { return s_nsent ? s_sent[s_nsent - 1] : (const uint8_t *)"\0"; }

static uint8_t s_seq;
static void status(int stage, int stale) {
    rf_frame_t f = {0};
    f.dev_slot = 1;
    f.msg_type = RF_MSG_PAIR_STATUS;
    f.seq = ++s_seq;
    f.hdr_flag = 0x40 | (f.seq & 0x0F);
    f.payload[0] = (uint8_t)stage;
    f.payload[1] = 4;
    f.payload[2] = RF_PAIR_PART_DEVICE;
    memcpy(f.payload + 3, last() + 5, 4);
    if (stale) f.payload[3] ^= 1;
    handle_hub_frame_remote(&f);
}

static void device(int idx, int pairable, const char *id, const char *name) {
    rf_frame_t f = {0};
    f.dev_slot = 1;
    f.msg_type = RF_MSG_DEVICE_LIST_CHUNK;
    f.seq = ++s_seq;
    f.hdr_flag = 0x40 | (f.seq & 0x0F);
    f.payload[0] = idx;
    f.payload[1] = 2 | (pairable ? RF_DEVICE_PAIRABLE : 0);
    memcpy(f.payload + 3, id, strlen(id));
    memcpy(f.payload + 7, name, strlen(name));
    handle_hub_frame_remote(&f);
}

int main(void) {
    device(0, 0, "1", "Roku");
    device(1, 1, "28", "Apple TV");
    open_device_browser();
    CHECK(!device_browser_pair_tap(215, 50), "no Pair on device list");
    device_browser_activate(0);
    CHECK(!device_browser_pair_tap(215, 50), "no Pair on a device without pairing");
    device_browser_back();
    device_browser_activate(1);
    render_device_browser_view();
    CHECK(!device_browser_pair_tap(12, 50) && s_nsent == 0, "opening and tapping the title starts nothing");
    CHECK(device_browser_pair_tap(215, 50) && ui_netpair_active() && s_nsent == 1 &&
          last()[0] == RF_PAIR_IN_DEVICE && !memcmp(last()+1, "28", 3) && !last()[9],
          "Pair sends only the selected saved device");
    status(RF_PAIR_ST_PIN, 1);
    CHECK(!ui_netpair_handle_key(4), "a stale PIN prompt cannot take keys");
    status(RF_PAIR_ST_PIN, 0);
    int n;
    render_netpair();
    ui_netpair_handle_key(4);    /* KEY_3 */
    ui_netpair_handle_key(2);    /* KEY_1 */
    ui_netpair_handle_key(158);  /* Back: deletes the 1 */
    CHECK(ui_netpair_active(), "Back with digits typed only deletes one");
    ui_netpair_handle_key(5);    /* KEY_4 */
    ui_netpair_handle_key(11);   /* KEY_0 */
    n = s_nsent;
    /* the last digit by a keypad tap: "3" is the third cell of the first row */
    int cell_w = (240 - 24 - 12) / 3;
    ui_netpair_handle_tap(12 + 2 * (cell_w + 6) + 5, 38 + 96 + 5);
    CHECK(s_nsent == n + 1 && last()[9] == RF_PAIR_IN_PIN && memcmp(&last()[10], "3403", 5) == 0,
          "the fourth digit sends the code 3403");

    n = s_nsent;
    status(RF_PAIR_ST_APPLYING, 0);
    status(RF_PAIR_ST_DONE, 0);
    render_netpair();
    ui_netpair_handle_key(28);
    CHECK(!ui_netpair_active() && g_browse_dev == 1 && s_nsent == n, "returns directly to the same controls");
    g_rf_dev_cmd_count = 1;
    g_rf_dev_cmds_gen++;
    g_rf_dev_cmds[0].dev_idx = 1;
    strcpy(g_rf_dev_cmds[0].name, "Menu");
    open_device_from_card(1);
    device_browser_move(-1);
    render_device_browser_view();
    device_browser_activate(g_browse_sel);
    CHECK(ui_netpair_active() && !last()[9], "Up and OK from the first command starts pairing");
    ui_netpair_handle_key(158);
    CHECK(!ui_netpair_active() && last()[9] == RF_PAIR_IN_CANCEL && g_browse_dev == 1,
          "Back cancels even while connecting");
    status(RF_PAIR_ST_PIN, 0);
    CHECK(!ui_netpair_active(), "late status cannot reopen the prompt");
    device(1, 0, "28", "Apple TV");
    CHECK(!device_browser_pair_tap(215, 50), "next sync clears stale capability");

    if (s_fail) {
        printf("[-] FAIL: remote netpair\n");
        return 1;
    }
    printf("[+] test_remote_netpair: all checks passed\n");
    return 0;
}
