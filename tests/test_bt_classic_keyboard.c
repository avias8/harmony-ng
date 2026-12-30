/* Classic Bluetooth (BR/EDR) HID keyboard input (bt_classic_keyboard.c), against fake BTstack. */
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
static const uint8_t SPEAKER[6] = {0xAA, 0xBB, 0xCC, 0xDD, 0xEE, 0x02};
#define KBD_CID 0x50

int main(void) {
    mkdir(TEST_DIR, 0755);
    unlink(CLASSIC_KEYBOARD_FILE);
    unlink(CLASSIC_SCAN_FILE);

    /* CoD matching: standalone keyboard, combo keyboard+mouse match; mouse/remote/speaker do not */
    CHECK(bt_classic_keyboard_cod_matches(0x002540), "standalone keyboard CoD 0x002540 matches");
    CHECK(bt_classic_keyboard_cod_matches(0x0005C0), "combo keyboard+mouse CoD 0x0005C0 matches");
    CHECK(!bt_classic_keyboard_cod_matches(0x002580), "mouse CoD 0x002580 rejected");
    CHECK(!bt_classic_keyboard_cod_matches(0x00250C), "remote CoD 0x00250C rejected");
    CHECK(!bt_classic_keyboard_cod_matches(0x240404), "headset CoD 0x240404 rejected");

    bt_classic_keyboard_init();
    CHECK(bt_classic_keyboard_addr_str()[0] == '\0', "starts unregistered");

    /* Pair flow via inquiry */
    const bd_addr_t zero = {0};
    bt_classic_keyboard_pair_start(zero, false);
    CHECK(bt_classic_keyboard_pairing() && bt_classic_keyboard_scanning(), "pairing starts inquiry");
    bt_classic_keyboard_inquiry_result(SPEAKER, 0x240404, "Speaker", -50);
    CHECK(!bt_classic_keyboard_is_ours(SPEAKER), "speaker ignored during pairing");
    bt_classic_keyboard_inquiry_result(KBD, 0x002540, "Keyboard", -42);
    CHECK(bt_classic_keyboard_is_ours(KBD), "keyboard selected");
    CHECK(bt_classic_keyboard_confirm_request(KBD), "SSP confirmation auto-accepted for keyboard");
    CHECK(bt_classic_keyboard_pin_request(KBD), "legacy PIN answered for keyboard");
    bt_classic_keyboard_inquiry_complete();
    CHECK(bt_classic_keyboard_on_opened(ERROR_CODE_SUCCESS, KBD_CID, KBD), "opened claimed by keyboard");
    CHECK(bt_classic_keyboard_connected(), "keyboard marked connected");
    CHECK(!bt_classic_keyboard_pairing(), "pairing ended on open");
    CHECK(strcmp(bt_classic_keyboard_name(), "Keyboard") == 0, "friendly name saved");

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

    /* Another link's report is untouched */
    CHECK(!bt_classic_keyboard_report(0x99, r1, sizeof(r1)), "other cid ignored");

    /* Close sends release report */
    CHECK(bt_classic_keyboard_on_closed(KBD_CID), "close claimed");
    CHECK(!bt_classic_keyboard_connected(), "disconnected after close");
    CHECK(s_kbd_reports == 3 && s_last_kbd_report[3] == 0, "release sent on close");

    /* Reload from disk preserves addr and name */
    bt_classic_keyboard_init();
    CHECK(strcmp(bt_classic_keyboard_addr_str(), "AA:BB:CC:DD:EE:01") == 0, "addr persisted");
    CHECK(strcmp(bt_classic_keyboard_name(), "Keyboard") == 0, "name persisted");

    /* Forget clears state and drops link key */
    bt_classic_keyboard_forget();
    CHECK(bt_classic_keyboard_addr_str()[0] == '\0', "forgotten");
    CHECK(!bt_classic_keyboard_is_ours(KBD), "no longer ours after forget");

    return s_fail;
}
