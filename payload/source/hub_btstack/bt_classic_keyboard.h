#ifndef HARMONY_BT_CLASSIC_KEYBOARD_H
#define HARMONY_BT_CLASSIC_KEYBOARD_H

/* A Classic Bluetooth (BR/EDR) HID keyboard as a Hub input, separate from the Classic HID remote
 * (bt_classic_input.c) so both can stay paired at the same time. Pairing discovers keyboards
 * (CoD major 0x05 Peripheral + minor keyboard bit 0x40), lets BTstack encrypt and bond normally,
 * fetches the remote's SDP HID Report Descriptor (0x0206) and friendly name, tracks battery
 * reports (A1 03 <pct> <addr>), and forwards both keyboard and Consumer/System Control reports
 * through bt_remote_keyboard_report() / bt_remote_keyboard_consumer() (bt_remote.c) so the same
 * bt_remote_map.json "keyboard" {"source", "targets"} routing applies to both BLE and Classic
 * keyboards. */

#include "bt_state.h"

#ifdef __cplusplus
extern "C" {
#endif

#ifndef CLASSIC_KEYBOARD_FILE
#define CLASSIC_KEYBOARD_FILE bt_path(BT_P_CLASSIC_KEYBOARD)
#endif
#ifndef CLASSIC_KEYBOARD_HID_FILE
#define CLASSIC_KEYBOARD_HID_FILE bt_path(BT_P_CLASSIC_KEYBOARD_HID)
#endif
#ifndef CLASSIC_SCAN_FILE
#define CLASSIC_SCAN_FILE "/tmp/hub_btstack_classic_scan.json"
#endif

/* Initialize from CLASSIC_KEYBOARD_FILE / CLASSIC_KEYBOARD_HID_FILE (during bt_main startup). */
void bt_classic_keyboard_init(void);

/* Commands from bt_cmd.c */
void bt_classic_keyboard_scan_start(void);
void bt_classic_keyboard_pair_start(const bd_addr_t target_addr, bool has_addr);
void bt_classic_keyboard_connect(void);
void bt_classic_keyboard_query_sdp(void);
void bt_classic_keyboard_forget(void);

/* From bt_main.c packet handler */
void bt_classic_keyboard_inquiry_result(const bd_addr_t addr, uint32_t cod,
                                        const char *name, int rssi);
void bt_classic_keyboard_inquiry_complete(void);
void bt_classic_keyboard_on_remote_name(const bd_addr_t addr, const char *name);
bool bt_classic_keyboard_on_opened(uint8_t status, uint16_t cid, const bd_addr_t addr);
bool bt_classic_keyboard_on_closed(uint16_t cid);
bool bt_classic_keyboard_confirm_request(const bd_addr_t addr);
bool bt_classic_keyboard_passkey_request(const bd_addr_t addr);
bool bt_classic_keyboard_pin_request(const bd_addr_t addr);

/* Registered keyboard or keyboard currently being paired (not a host; keep link key out of TLV_TAG_HIDR). */
bool bt_classic_keyboard_is_ours(const bd_addr_t addr);

/* Raw HID DATA packet callback (returns true when consumed for this keyboard). */
bool bt_classic_keyboard_report(uint16_t hid_cid, const uint8_t *packet, uint16_t size);

/* Status accessors (bt_status_json). */
const char *bt_classic_keyboard_addr_str(void);
const char *bt_classic_keyboard_name(void);
bool bt_classic_keyboard_connected(void);
bool bt_classic_keyboard_pairing(void);
bool bt_classic_keyboard_scanning(void);
bool bt_classic_keyboard_has_battery(void);
int bt_classic_keyboard_battery(void);

/* Major Device Class = Peripheral (0x05, bits 12..8) and Minor keyboard bit (0x40). */
static inline bool bt_classic_keyboard_cod_matches(uint32_t cod) {
    return (cod & 0x1F40u) == 0x0540u;
}

#ifdef __cplusplus
}
#endif

#endif /* HARMONY_BT_CLASSIC_KEYBOARD_H */
