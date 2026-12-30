/* Classic Bluetooth (BR/EDR) HID keyboard input (bt_classic_keyboard.c) and HID Consumer
 * descriptor parser (bt_classic_kbd_desc.h), against fake BTstack. */
#define TEST_DIR "/tmp/hng_bt_classic_keyboard_test"
#include "bt_fake_btstack.h"

#include "../payload/source/hub_btstack/bt_state.c"
#include "../payload/source/hub_btstack/bt_paths.c"
#include "../payload/source/hub_btstack/bt_instance.c"
#include "../payload/source/bt_adapters.c"
#include "../payload/source/hub_btstack/bt_hid.c"
#include "../payload/source/hub_btstack/bt_hid_queue.c"
#include "../payload/source/hub_btstack/bt_cmd.c"
#include "../payload/source/hub_btstack/bt_reply.c"
#include "../payload/source/hub_btstack/bt_pairing.c"

static int s_fail;
#define CHECK(cond, ...) do { if (!(cond)) { printf("[-] FAIL: " __VA_ARGS__); printf("\n"); s_fail = 1; } else { printf("  ok  " __VA_ARGS__); printf("\n"); } } while (0)

static const uint8_t KBD[6] = {0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0x01};
static const uint8_t OTHER[6] = {0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0x02};
#define KBD_CID 0x50

static void test_hid_desc_parser(void) {
    /* 1. 24-bit Consumer variable bitfield (Hangshi/Broadcom/Arteck style, Report ID 2):
     *    bit 0 = Home (0x0223), bit 1 = Vol Up (0x00E9), bit 2 = Vol Down (0x00EA),
     *    bit 3 = Mute (0x00E2), bit 4 = Play/Pause (0x00CD), bits 5..23 = padding */
    static const uint8_t desc_var[] = {
        0x05, 0x0C,       /* Usage Page (Consumer) */
        0x09, 0x01,       /* Usage (Consumer Control) */
        0xA1, 0x01,       /* Collection (Application) */
        0x85, 0x02,       /*   Report ID (2) */
        0x15, 0x00,       /*   Logical Minimum (0) */
        0x25, 0x01,       /*   Logical Maximum (1) */
        0x75, 0x01,       /*   Report Size (1) */
        0x95, 0x05,       /*   Report Count (5) */
        0x0A, 0x23, 0x02, /*   Usage (AC Home) */
        0x09, 0xE9,       /*   Usage (Volume Increment) */
        0x09, 0xEA,       /*   Usage (Volume Decrement) */
        0x09, 0xE2,       /*   Usage (Mute) */
        0x09, 0xCD,       /*   Usage (Play/Pause) */
        0x81, 0x02,       /*   Input (Data, Var, Abs) */
        0x75, 0x01,       /*   Report Size (1) */
        0x95, 0x13,       /*   Report Count (19) */
        0x81, 0x03,       /*   Input (Const) */
        0xC0              /* End Collection */
    };
    ckbd_hid_map_t m;
    ckbd_hid_map_parse(&m, desc_var, sizeof(desc_var));
    CHECK(m.nfields == 5, "bitfield descriptor parsed 5 consumer fields (got %d)", m.nfields);

    uint16_t u = 0;
    uint8_t r_home[4] = {0x02, 0x01, 0x00, 0x00};
    uint8_t r_vol_up[4] = {0x02, 0x02, 0x00, 0x00};
    uint8_t r_vol_dn[4] = {0x02, 0x04, 0x00, 0x00};
    uint8_t r_mute[4] = {0x02, 0x08, 0x00, 0x00};
    uint8_t r_play[4] = {0x02, 0x10, 0x00, 0x00};
    uint8_t r_up[4] = {0x02, 0x00, 0x00, 0x00};
    CHECK(ckbd_hid_map_decode(&m, r_home, 4, &u) && u == 0x0223, "bitfield Home decoded");
    CHECK(ckbd_hid_map_decode(&m, r_vol_up, 4, &u) && u == 0x00E9, "bitfield Vol Up decoded");
    CHECK(ckbd_hid_map_decode(&m, r_vol_dn, 4, &u) && u == 0x00EA, "bitfield Vol Down decoded");
    CHECK(ckbd_hid_map_decode(&m, r_mute, 4, &u) && u == 0x00E2, "bitfield Mute decoded");
    CHECK(ckbd_hid_map_decode(&m, r_play, 4, &u) && u == 0x00CD, "bitfield Play/Pause decoded");
    CHECK(ckbd_hid_map_decode(&m, r_up, 4, &u) && u == 0x0000, "bitfield release decoded");

    /* 2. 16-bit Consumer array field (Report ID 2) */
    static const uint8_t desc_arr[] = {
        0x05, 0x0C,
        0x09, 0x01,
        0xA1, 0x01,
        0x85, 0x02,
        0x15, 0x00,
        0x26, 0xFF, 0x03,
        0x19, 0x00,
        0x2A, 0xFF, 0x03,
        0x75, 0x10,
        0x95, 0x01,
        0x81, 0x00,       /* Input (Data, Array, Abs) */
        0xC0
    };
    ckbd_hid_map_parse(&m, desc_arr, sizeof(desc_arr));
    CHECK(m.nfields == 1, "array descriptor parsed 1 consumer field");
    uint8_t arr_home[3] = {0x02, 0x23, 0x02};
    uint8_t arr_up[3] = {0x02, 0x00, 0x00};
    CHECK(ckbd_hid_map_decode(&m, arr_home, 3, &u) && u == 0x0223, "array Home decoded");
    CHECK(ckbd_hid_map_decode(&m, arr_up, 3, &u) && u == 0x0000, "array release decoded");

    /* 3. System Control descriptor (0x01, 0x81 Power Down / 0x82 Sleep -> Consumer 0x0030) */
    static const uint8_t desc_sys[] = {
        0x05, 0x01,       /* Usage Page (Generic Desktop) */
        0x09, 0x80,       /* Usage (System Control) */
        0xA1, 0x01,       /* Collection (Application) */
        0x85, 0x04,       /*   Report ID (4) */
        0x15, 0x00,
        0x25, 0x01,
        0x75, 0x01,
        0x95, 0x02,
        0x09, 0x81,       /*   System Power Down */
        0x09, 0x82,       /*   System Sleep */
        0x81, 0x02,       /*   Input (Data, Var, Abs) */
        0x75, 0x06,
        0x95, 0x01,
        0x81, 0x03,       /*   Input (Const) */
        0xC0
    };
    ckbd_hid_map_parse(&m, desc_sys, sizeof(desc_sys));
    uint8_t sys_sleep[2] = {0x04, 0x02};
    uint8_t sys_unknown[2] = {0x09, 0x01};
    CHECK(ckbd_hid_map_decode(&m, sys_sleep, 2, &u) && u == 0x0030, "system sleep mapped to 0x0030");
    CHECK(!ckbd_hid_map_decode(&m, sys_unknown, 2, &u), "unknown report ID returns false");
}

int main(void) {
    mkdir(TEST_DIR, 0755);
    unlink(CLASSIC_KEYBOARD_FILE);
    unlink(CLASSIC_KEYBOARD_HID_FILE);
    unlink(CLASSIC_SCAN_FILE);

    test_hid_desc_parser();

    /* CoD matching: standalone keyboard, combo keyboard+mouse match; mouse/remote/speaker do not */
    CHECK(bt_classic_keyboard_cod_matches(0x002540), "standalone keyboard CoD 0x002540 matches");
    CHECK(bt_classic_keyboard_cod_matches(0x0005C0), "combo keyboard+mouse CoD 0x0005C0 matches");
    CHECK(!bt_classic_keyboard_cod_matches(0x002580), "mouse CoD 0x002580 rejected");
    CHECK(!bt_classic_keyboard_cod_matches(0x00250C), "remote CoD 0x00250C rejected");
    CHECK(!bt_classic_keyboard_cod_matches(0x240404), "headset CoD 0x240404 rejected");

    bt_classic_keyboard_init();
    CHECK(bt_classic_keyboard_addr_str()[0] == '\0', "starts unregistered");
    CHECK(!bt_classic_keyboard_has_battery() && bt_classic_keyboard_battery() == -1, "battery starts unknown");

    /* Pair flow via inquiry */
    const bd_addr_t zero = {0};
    bt_classic_keyboard_pair_start(zero, false);
    CHECK(bt_classic_keyboard_pairing() && bt_classic_keyboard_scanning(), "pairing starts inquiry");
    bt_classic_keyboard_inquiry_result(OTHER, 0x240404, "Speaker", -50);
    CHECK(!bt_classic_keyboard_is_ours(OTHER), "speaker ignored during pairing");
    bt_classic_keyboard_inquiry_result(KBD, 0x002540, "", -42);
    CHECK(bt_classic_keyboard_is_ours(KBD), "keyboard selected");
    CHECK(bt_classic_keyboard_confirm_request(KBD), "SSP confirmation auto-accepted for keyboard");
    CHECK(bt_classic_keyboard_pin_request(KBD), "legacy PIN answered for keyboard");
    bt_classic_keyboard_inquiry_complete();
    CHECK(bt_classic_keyboard_on_opened(ERROR_CODE_SUCCESS, KBD_CID, KBD), "opened claimed by keyboard");
    CHECK(bt_classic_keyboard_connected(), "keyboard marked connected");
    CHECK(!bt_classic_keyboard_pairing(), "pairing ended on open");

    /* Remote name resolved and persisted */
    bt_classic_keyboard_on_remote_name(KBD, "Arteck HB342");
    CHECK(strcmp(bt_classic_keyboard_name(), "Arteck HB342") == 0, "remote name updated");

    /* Battery packet A1 03 <pct> <bd_addr> */
    uint8_t bat_bad_mac[9] = {0xA1, 0x03, 55, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06};
    uint8_t bat_bad_pct[9] = {0xA1, 0x03, 150, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0x01};
    uint8_t bat_ok[9]      = {0xA1, 0x03, 100, 0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0x01};
    CHECK(bt_classic_keyboard_report(KBD_CID, bat_bad_mac, 9) && !bt_classic_keyboard_has_battery(),
          "battery packet with wrong MAC ignored");
    CHECK(bt_classic_keyboard_report(KBD_CID, bat_bad_pct, 9) && !bt_classic_keyboard_has_battery(),
          "battery packet >100 ignored");
    CHECK(bt_classic_keyboard_report(KBD_CID, bat_ok, 9) &&
          bt_classic_keyboard_has_battery() && bt_classic_keyboard_battery() == 100,
          "battery packet 100% captured");

    /* 10-byte report with Report ID 0x01 */
    uint8_t r1[10] = {0xA1, 0x01, 0x02, 0x00, 0x04, 0, 0, 0, 0, 0}; /* Shift + 'a' */
    s_kbd_reports = 0;
    CHECK(bt_classic_keyboard_report(KBD_CID, r1, sizeof(r1)), "10-byte report consumed");
    CHECK(s_kbd_reports == 1 && s_last_kbd_hids && s_last_kbd_len == 9 && s_last_kbd_report[3] == 0x04,
          "10-byte report forwarded with hids=true");

    /* 9-byte boot report without Report ID */
    uint8_t r2[9] = {0xA1, 0x00, 0x00, 0x05, 0, 0, 0, 0, 0}; /* 'b' */
    CHECK(bt_classic_keyboard_report(KBD_CID, r2, sizeof(r2)), "9-byte boot report consumed");
    CHECK(s_kbd_reports == 2 && !s_last_kbd_hids && s_last_kbd_len == 8 && s_last_kbd_report[2] == 0x05,
          "9-byte report forwarded with hids=false");

    /* Fallback consumer report A1 02 <lo> <hi> before descriptor is cached */
    s_kbd_consumer_reports = 0;
    uint8_t cc_home[5] = {0xA1, 0x02, 0x23, 0x02, 0x00};
    CHECK(bt_classic_keyboard_report(KBD_CID, cc_home, sizeof(cc_home)), "consumer report consumed");
    CHECK(s_kbd_consumer_reports == 1 && s_last_kbd_consumer == 0x0223, "fallback consumer Home forwarded");

    /* Another link's report is untouched */
    CHECK(!bt_classic_keyboard_report(0x99, r1, sizeof(r1)), "other cid ignored");

    /* Close sends release report for both keyboard and consumer keys */
    CHECK(bt_classic_keyboard_on_closed(KBD_CID), "close claimed");
    CHECK(!bt_classic_keyboard_connected(), "disconnected after close");
    CHECK(s_kbd_reports == 3 && s_last_kbd_report[3] == 0, "keyboard release sent on close");
    CHECK(s_kbd_consumer_reports == 2 && s_last_kbd_consumer == 0, "consumer release sent on close");

    /* Reload from disk preserves addr and name */
    bt_classic_keyboard_init();
    CHECK(strcmp(bt_classic_keyboard_addr_str(), "AA:BB:CC:DD:EE:01") == 0, "addr persisted");
    CHECK(strcmp(bt_classic_keyboard_name(), "Arteck HB342") == 0, "name persisted");

    /* Forget clears state, battery, and drops link key */
    bt_classic_keyboard_forget();
    CHECK(bt_classic_keyboard_addr_str()[0] == '\0', "forgotten");
    CHECK(!bt_classic_keyboard_is_ours(KBD), "no longer ours after forget");

    return s_fail;
}
