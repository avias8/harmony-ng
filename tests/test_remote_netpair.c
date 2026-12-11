/* Add network device on the remote (remote_ui_netpair.c): the Hub's RF_MSG_PAIR_STATUS frames
 * drive the screen, and the steps go back as RF_MSG_PAIR_INPUT (rf_send_pair_input wrapped):
 * the search, a device picked from the list, the code (keypad taps, number keys, Back to delete,
 * sent at the code's length), Replace or Just add, Back cancelling, and the screen closing. */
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
static void status(int stage, int pin_len, int part, int idx, int count, const char *text) {
    rf_frame_t f;
    memset(&f, 0, sizeof(f));
    f.dev_slot = 1;
    f.msg_type = RF_MSG_PAIR_STATUS;
    f.seq = ++s_seq;
    f.hdr_flag = 0x40 | (f.seq & 0x0F);
    f.payload[0] = (uint8_t)stage;
    f.payload[1] = (uint8_t)pin_len;
    f.payload[2] = (uint8_t)part;
    if (part == RF_PAIR_PART_CAND || part == RF_PAIR_PART_ACT) {
        f.payload[3] = (uint8_t)idx;
        f.payload[4] = (uint8_t)count;
        strncpy((char *)&f.payload[5], text, 20);
    } else {
        strncpy((char *)&f.payload[3], text, 22);
    }
    handle_hub_frame_remote(&f);
}

int main(void) {
    printf("[-] start\n");
    ui_netpair_start();
    CHECK(ui_netpair_active() && s_nsent == 1 && last()[0] == RF_PAIR_IN_DISCOVER, "opening the screen asks the Hub to search");
    status(RF_PAIR_ST_IDLE, 0, RF_PAIR_PART_HEAD, 0, 0, "");
    CHECK(ui_netpair_active(), "an idle frame before the search started does not close it");

    printf("[-] choose\n");
    status(RF_PAIR_ST_DISCOVERING, 0, RF_PAIR_PART_HEAD, 0, 0, "");
    status(RF_PAIR_ST_CHOOSE, 0, RF_PAIR_PART_HEAD, 0, 0, "");
    status(RF_PAIR_ST_CHOOSE, 0, RF_PAIR_PART_CAND, 0, 2, "Living Room");
    status(RF_PAIR_ST_CHOOSE, 0, RF_PAIR_PART_CAND, 1, 2, "Theatre");
    render_netpair();
    ui_netpair_handle_key(108);  /* down */
    ui_netpair_handle_key(28);   /* OK */
    CHECK(last()[0] == RF_PAIR_IN_PICK && last()[1] == 1, "down and OK pick the second device");
    int n = s_nsent;
    ui_netpair_handle_key(28);
    CHECK(s_nsent == n, "a second OK while the Hub works sends nothing");

    printf("[-] code\n");
    status(RF_PAIR_ST_PAIRING, 0, RF_PAIR_PART_HEAD, 0, 0, "Theatre");
    status(RF_PAIR_ST_PIN, 4, RF_PAIR_PART_HEAD, 0, 0, "Theatre");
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
    CHECK(s_nsent == n + 1 && last()[0] == RF_PAIR_IN_PIN && memcmp(&last()[1], "3403", 5) == 0,
          "the fourth digit sends the code 3403");

    printf("[-] activities\n");
    status(RF_PAIR_ST_PAIRED, 0, RF_PAIR_PART_HEAD, 0, 0, "Theatre");
    status(RF_PAIR_ST_PAIRED, 0, RF_PAIR_PART_ACT, 0, 1, "Watch Apple TV");
    render_netpair();
    ui_netpair_handle_key(106);  /* right: Just add */
    ui_netpair_handle_key(105);  /* left: Replace */
    ui_netpair_handle_key(28);
    CHECK(last()[0] == RF_PAIR_IN_FINISH && last()[1] == 1, "Replace sends finish with the replacements");
    status(RF_PAIR_ST_APPLYING, 0, RF_PAIR_PART_HEAD, 0, 0, "Theatre");
    status(RF_PAIR_ST_DONE, 0, RF_PAIR_PART_HEAD, 0, 0, "Theatre");
    render_netpair();
    ui_netpair_handle_key(28);
    CHECK(!ui_netpair_active(), "OK on Done closes the screen");

    printf("[-] cancel\n");
    ui_netpair_start();
    status(RF_PAIR_ST_CHOOSE, 0, RF_PAIR_PART_HEAD, 0, 0, "");
    status(RF_PAIR_ST_CHOOSE, 0, RF_PAIR_PART_CAND, 0, 1, "Roku");
    ui_netpair_handle_key(158);
    CHECK(!ui_netpair_active() && last()[0] == RF_PAIR_IN_CANCEL, "Back cancels the session and closes");
    status(RF_PAIR_ST_PIN, 4, RF_PAIR_PART_HEAD, 0, 0, "Roku");
    CHECK(!ui_netpair_active(), "frames after closing do not reopen it");

    printf("[-] no activities\n");
    ui_netpair_start();
    status(RF_PAIR_ST_PAIRED, 0, RF_PAIR_PART_HEAD, 0, 0, "Roku");
    ui_netpair_handle_tap(120, 320 - 60 + 10);
    CHECK(last()[0] == RF_PAIR_IN_FINISH && last()[1] == 0, "with nothing to replace, the button just adds it");
    ui_netpair_close();

    if (s_fail) {
        printf("[-] FAIL: remote netpair\n");
        return 1;
    }
    printf("[+] test_remote_netpair: all checks passed\n");
    return 0;
}
