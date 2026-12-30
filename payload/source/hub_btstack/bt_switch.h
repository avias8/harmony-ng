#ifndef HARMONY_BT_SWITCH_H
#define HARMONY_BT_SWITCH_H

/* Nintendo Switch Pro Controller host profile (profile "switch"):
 * The Hub pairs as a Switch 1 Bluetooth Classic Pro Controller (VID 0x057E, PID 0x2009),
 * which is accepted by both Nintendo Switch and Nintendo Switch 2 consoles while awake.
 * Combined with the switch2-wake BLE beacon plugin, this gives Harmony-NG full navigation,
 * button control, and Sleep (long Home + A) on a Switch 2 over the Hub's CSR8811 radio.
 *
 * Protocol reference: dekuNukem/Nintendo_Switch_Reverse_Engineering (bluetooth_hid_notes.md,
 * bluetooth_hid_subcommands_notes.md). Clean-room C99 implementation, endian-independent.
 *
 * Input reports 0x21 (subcommand reply) and 0x30 (full state) are 50 bytes including the
 * leading 0xA1 HID DATA header:
 *   [0]      0xA1 (DATA | INPUT)
 *   [1]      report id (0x21 or 0x30)
 *   [2]      rolling timer (0..255)
 *   [3]      battery (high nibble, 0x90 = full) | connection info (low nibble, 0x00 = Pro)
 *   [4..6]   button bitmask (right, shared, left)
 *   [7..9]   left stick (12-bit X, 12-bit Y packed LE)
 *   [10..12] right stick (12-bit X, 12-bit Y packed LE)
 *   [13]     vibrator report byte (0x00)
 *   [14..49] subcommand reply (0x21) or 36 bytes of IMU data (0x30) */

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

#define SWITCH_PRO_NAME     "Pro Controller"
/* Peripheral, Gamepad (0x0508), with limited discoverable bit (0x2000) */
#define SWITCH_PRO_COD      0x002508
#define SWITCH_PRO_SUBCLASS 0x08
#define SWITCH_PRO_VID      0x057E /* Nintendo */
#define SWITCH_PRO_PID      0x2009 /* Switch Pro Controller */
#define SWITCH_REPORT_LEN   50     /* 0xA1, id, 48 bytes */

/* Button byte indices within the 3-byte button state (stored at report[4 + byte]) */
#define SWITCH_BTN_RIGHT    0 /* Y, X, B, A, SR, SL, R, ZR */
#define SWITCH_BTN_SHARED   1 /* -, +, RStick, LStick, Home, Capture */
#define SWITCH_BTN_LEFT     2 /* Down, Up, Right, Left, SR, SL, L, ZL */

typedef struct {
    const char *name;
    uint8_t byte; /* SWITCH_BTN_RIGHT / SHARED / LEFT */
    uint8_t mask;
} switch_key_t;

typedef struct {
    uint8_t timer;
    uint8_t report_mode;    /* 0x30 (full) or 0x3F (simple); default 0x30 */
    uint8_t player_leds;    /* subcommand 0x30 argument */
    bool imu_enabled;       /* subcommand 0x40 */
    bool rumble_enabled;    /* subcommand 0x48 */
    bool device_info_seen;  /* subcommand 0x02 received */
    uint8_t buttons[3];     /* currently pressed button mask */
    uint8_t local_addr[6];  /* controller BD_ADDR in big-endian reading order */
} switch_state_t;

/* Authentic Nintendo Switch Pro Controller HID report descriptor (203 bytes) */
extern const uint8_t switch_pro_descriptor[];
extern const size_t switch_pro_descriptor_len;

/* Reset protocol state (called on connect/disconnect), recording the controller BD_ADDR */
void switch_state_init(switch_state_t *st, const uint8_t local_addr[6]);

/* Key lookup by name (case-insensitive, with Harmony aliases), or NULL */
const switch_key_t *switch_key_by_name(const char *name);

/* Standard keyboard (page 0x07) and consumer (page 0x0C) usage mappings */
const switch_key_t *switch_key_from_keyboard(uint8_t usage);
const switch_key_t *switch_key_from_consumer(uint16_t usage);

/* Update pressed state for a single key (NULL clears all buttons) */
void switch_state_set_key(switch_state_t *st, const switch_key_t *key, bool down);

/* Build input report 0x30 for the current state */
void switch_build_report_30(switch_state_t *st, uint8_t out[SWITCH_REPORT_LEN]);

/* Handle an incoming HID interrupt OUTPUT packet (leading 0xA2 DATA header).
 * If a subcommand reply (0xA1 0x21 ...) should be sent back, writes SWITCH_REPORT_LEN
 * bytes into reply_out and returns true. Returns false for rumble-only / ignored packets. */
bool switch_handle_output(switch_state_t *st, const uint8_t *pkt, size_t len,
                          uint8_t reply_out[SWITCH_REPORT_LEN]);

#ifdef __cplusplus
}
#endif

#endif /* HARMONY_BT_SWITCH_H */
