#include <stdio.h>
#include <string.h>
#include <stdint.h>
#include <stdbool.h>
#include "hub_btstack/bt_switch.h"

static int g_fail = 0;
#define CHECK(cond, msg) do { \
    if (!(cond)) { printf("FAIL: %s\n", msg); g_fail++; } \
    else { printf("PASS: %s\n", msg); } \
} while (0)

static bool send_subcmd(switch_state_t *st, uint8_t subcmd, const uint8_t *args, size_t alen,
                        uint8_t reply[SWITCH_REPORT_LEN]) {
    uint8_t pkt[64] = {0};
    pkt[0] = 0xa2;
    pkt[1] = 0x01;
    pkt[10] = subcmd;
    if (args && alen) memcpy(pkt + 11, args, alen);
    return switch_handle_output(st, pkt, 11 + alen, reply);
}

int main(void) {
    uint8_t mac[6] = { 0xc8, 0xdb, 0x26, 0x10, 0xc3, 0x65 };
    switch_state_t st;
    uint8_t rep[SWITCH_REPORT_LEN];

    switch_state_init(&st, mac);
    CHECK(switch_pro_descriptor_len == 203, "HID descriptor is 203 bytes");

    /* Rumble-only packet (0x10) produces no reply */
    uint8_t rumble[10] = { 0xa2, 0x10, 0, 0, 0, 0, 0, 0, 0, 0 };
    CHECK(!switch_handle_output(&st, rumble, sizeof(rumble), rep), "0x10 rumble-only returns false");

    /* Non-0xA2 / truncated packets ignored */
    uint8_t bad[4] = { 0xa1, 0x01, 0, 0 };
    CHECK(!switch_handle_output(&st, bad, sizeof(bad), rep), "non-0xA2 packet ignored");

    /* 0x02 Request device info */
    CHECK(send_subcmd(&st, 0x02, NULL, 0, rep), "0x02 device info replied");
    CHECK(rep[0] == 0xa1 && rep[1] == 0x21 && rep[14] == 0x82 && rep[15] == 0x02, "0x02 ACK header");
    CHECK(rep[18] == 0x03 && memcmp(rep + 20, mac, 6) == 0 && rep[27] == 0x01, "0x02 Pro Controller + MAC + SPI colors");
    CHECK(st.device_info_seen, "device_info_seen latched");

    /* 0x01 manual pairing */
    CHECK(send_subcmd(&st, 0x01, NULL, 0, rep) && rep[14] == 0x81 && rep[16] == 0x03, "0x01 pairing complete ACK");

    /* 0x03 set report mode */
    uint8_t mode30[1] = { 0x30 };
    CHECK(send_subcmd(&st, 0x03, mode30, 1, rep) && rep[14] == 0x80 && st.report_mode == 0x30, "0x03 sets report mode 0x30");

    /* 0x04 trigger buttons elapsed */
    CHECK(send_subcmd(&st, 0x04, NULL, 0, rep) && rep[14] == 0x83 && rep[15] == 0x04, "0x04 trigger elapsed ACK");

    /* 0x10 SPI read: factory stick calibration 0x603D (18 bytes) */
    uint8_t spi_stick[5] = { 0x3d, 0x60, 0x00, 0x00, 0x12 };
    CHECK(send_subcmd(&st, 0x10, spi_stick, 5, rep), "0x10 SPI read stick cal");
    CHECK(rep[14] == 0x90 && rep[16] == 0x3d && rep[17] == 0x60 && rep[20] == 0x12, "0x10 echoes addr & len");
    CHECK(rep[21] == 0xba && rep[29] == 0x5b && rep[30] == 0x16 && rep[38] == 0x5e, "0x10 L/R stick cal bytes match");

    /* 0x10 SPI read: colors 0x6050 (12 bytes) */
    uint8_t spi_col[5] = { 0x50, 0x60, 0x00, 0x00, 0x0c };
    CHECK(send_subcmd(&st, 0x10, spi_col, 5, rep) && rep[21] == 0x32 && rep[24] == 0xe6, "0x10 body/button colors");

    /* 0x10 SPI read: oversized len clamped to 0x1D */
    uint8_t spi_big[5] = { 0x00, 0x60, 0x00, 0x00, 0x40 };
    CHECK(send_subcmd(&st, 0x10, spi_big, 5, rep) && rep[20] == 0x1d && rep[21] == 0xff, "0x10 clamps len to 0x1d");

    /* 0x30 player lights, 0x40 IMU enable, 0x48 rumble enable, 0x50 voltage */
    uint8_t leds[1] = { 0x01 };
    CHECK(send_subcmd(&st, 0x30, leds, 1, rep) && st.player_leds == 0x01 && rep[14] == 0x80, "0x30 player LEDs");
    uint8_t one[1] = { 0x01 };
    CHECK(send_subcmd(&st, 0x40, one, 1, rep) && st.imu_enabled && rep[14] == 0x80, "0x40 IMU enable");
    CHECK(send_subcmd(&st, 0x48, one, 1, rep) && st.rumble_enabled && rep[14] == 0x80, "0x48 rumble enable");
    CHECK(send_subcmd(&st, 0x50, NULL, 0, rep) && rep[14] == 0xd0 && rep[17] == 0x10, "0x50 voltage reply");
    CHECK(send_subcmd(&st, 0xfe, NULL, 0, rep) && rep[14] == 0x80 && rep[15] == 0xfe, "unknown subcommand ACKed");

    /* Button mapping & 0x30 report */
    const switch_key_t *a = switch_key_by_name("A");
    const switch_key_t *home = switch_key_by_name("Home");
    const switch_key_t *up = switch_key_by_name("DirectionUp");
    const switch_key_t *sel = switch_key_by_name("Select");
    const switch_key_t *back = switch_key_by_name("Back");
    CHECK(a && sel && a->byte == sel->byte && a->mask == sel->mask, "Select aliases A");
    CHECK(back && back->byte == SWITCH_BTN_RIGHT && back->mask == 0x04, "Back aliases B");
    CHECK(switch_key_from_keyboard(0x4a) == home, "Keyboard Home maps to Switch Home");
    CHECK(switch_key_from_consumer(0x0223) == home, "Consumer AC Home maps to Switch Home");
    CHECK(switch_key_from_consumer(0x0224) == back, "Consumer AC Back maps to Switch B");

    switch_state_set_key(&st, a, true);
    switch_state_set_key(&st, home, true);
    switch_state_set_key(&st, up, true);
    switch_build_report_30(&st, rep);
    CHECK(rep[0] == 0xa1 && rep[1] == 0x30 && rep[3] == 0x90, "0x30 report header + full battery");
    CHECK(rep[4] == 0x08 && rep[5] == 0x10 && rep[6] == 0x02, "0x30 encodes A + Home + Up simultaneously");
    CHECK(rep[7] == 0x00 && rep[8] == 0x08 && rep[9] == 0x80, "0x30 neutral L stick");
    CHECK(rep[10] == 0x00 && rep[11] == 0x08 && rep[12] == 0x80, "0x30 neutral R stick");
    CHECK(rep[14] == 0x75 && rep[18] == 0x09, "0x30 includes resting IMU when enabled");

    switch_state_set_key(&st, NULL, false);
    switch_build_report_30(&st, rep);
    CHECK(rep[4] == 0 && rep[5] == 0 && rep[6] == 0, "NULL clears all buttons");

    if (g_fail) {
        printf("\nFAILED: %d check(s)\n", g_fail);
        return 1;
    }
    printf("\n[+] test_bt_switch: all checks passed\n");
    return 0;
}
