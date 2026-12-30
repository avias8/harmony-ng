/* Classic Bluetooth (BR/EDR) HID keyboard input (bt_classic_keyboard.h). */
#define _GNU_SOURCE
#include "bt_classic_keyboard.h"
#include "bt_classic_input.h"
#include "bt_pairing.h"
#include "bt_remote.h"
#include "../atomic_file.h"

#define CLASSIC_KBD_INQUIRY_UNITS 8 /* 8 x 1.28 s */
#define CLASSIC_KBD_GIAC          0x9E8B33
#define CLASSIC_KBD_MAX_CANDS     24
#define CLASSIC_KBD_NAME_MAX      64
#define CLASSIC_KBD_LOG_FIRST_N   10

typedef struct {
    bd_addr_t addr;
    uint32_t cod;
    int rssi;
    bool is_keyboard;
    char name[CLASSIC_KBD_NAME_MAX];
} ckbd_cand_t;

static bd_addr_t ckbd_addr;
static char ckbd_name[CLASSIC_KBD_NAME_MAX];
static bool ckbd_have;
static uint16_t ckbd_cid;
static bool ckbd_scanning;
static bool ckbd_pairing;
static bool ckbd_found;
static bool ckbd_connecting;
static bool ckbd_drop;
static bd_addr_t ckbd_pair_addr;
static char ckbd_pair_name[CLASSIC_KBD_NAME_MAX];
static bd_addr_t ckbd_drop_addr;
static char ckbd_addr_str[18];
static int ckbd_raw_log_left;

static ckbd_cand_t ckbd_cands[CLASSIC_KBD_MAX_CANDS];
static int ckbd_cand_count;

static void ckbd_status_changed(void) {
    update_status(app_state == APP_READY ? "ready" : "standby");
}

static void ckbd_sanitize_name(char *dst, size_t dst_len, const char *src) {
    if (dst_len == 0) return;
    size_t j = 0;
    if (src) {
        for (size_t i = 0; src[i] && j + 1 < dst_len; i++) {
            unsigned char c = (unsigned char)src[i];
            if (c >= 0x20 && c < 0x7f) dst[j++] = (char)c;
        }
    }
    dst[j] = '\0';
}

static void ckbd_save_state(void) {
    if (ckbd_have) {
        char buf[128];
        if (ckbd_name[0])
            snprintf(buf, sizeof(buf), "%s %s\n", bd_addr_to_str(ckbd_addr), ckbd_name);
        else
            snprintf(buf, sizeof(buf), "%s\n", bd_addr_to_str(ckbd_addr));
        atomic_file_write(CLASSIC_KEYBOARD_FILE, buf, strlen(buf));
    } else {
        unlink(CLASSIC_KEYBOARD_FILE);
    }
}

static void ckbd_load_state(void) {
    ckbd_have = false;
    ckbd_name[0] = '\0';
    FILE *f = fopen(CLASSIC_KEYBOARD_FILE, "r");
    if (!f) return;
    char line[128] = "";
    unsigned int b[6];
    if (fgets(line, sizeof(line), f) &&
        sscanf(line, "%2x:%2x:%2x:%2x:%2x:%2x", &b[0], &b[1], &b[2], &b[3], &b[4], &b[5]) == 6) {
        for (int i = 0; i < 6; i++) ckbd_addr[i] = (uint8_t)b[i];
        ckbd_have = true;
        char *sp = strchr(line, ' ');
        if (sp) {
            while (*sp == ' ') sp++;
            size_t n = strlen(sp);
            while (n > 0 && (sp[n - 1] == '\n' || sp[n - 1] == '\r')) sp[--n] = '\0';
            ckbd_sanitize_name(ckbd_name, sizeof(ckbd_name), sp);
        }
    }
    fclose(f);
}

static bool ckbd_is_known_host_or_remote(const bd_addr_t addr) {
    if (bt_classic_input_is_ours(addr)) return true;
    for (int i = 0; i < MAX_HOST_CONNS; i++) {
        if (!is_null_bd_addr(g_hosts[i].addr) && memcmp(g_hosts[i].addr, addr, 6) == 0) return true;
    }
    return false;
}

static bool ckbd_is_registered(const uint8_t *addr) {
    return ckbd_have && memcmp(addr, ckbd_addr, 6) == 0;
}

static bool ckbd_is_being_paired(const uint8_t *addr) {
    return ckbd_pairing && ckbd_found && memcmp(addr, ckbd_pair_addr, 6) == 0;
}

static bool ckbd_is_dropped(const uint8_t *addr) {
    return ckbd_drop && memcmp(addr, ckbd_drop_addr, 6) == 0;
}

bool bt_classic_keyboard_is_ours(const bd_addr_t addr) {
    return ckbd_is_dropped(addr) || ckbd_is_registered(addr) || ckbd_is_being_paired(addr);
}

const char *bt_classic_keyboard_addr_str(void) {
    if (!ckbd_have) return "";
    snprintf(ckbd_addr_str, sizeof(ckbd_addr_str), "%s", bd_addr_to_str(ckbd_addr));
    return ckbd_addr_str;
}

const char *bt_classic_keyboard_name(void) { return ckbd_name; }
bool bt_classic_keyboard_connected(void) { return ckbd_cid != 0; }
bool bt_classic_keyboard_pairing(void) { return ckbd_pairing; }
bool bt_classic_keyboard_scanning(void) { return ckbd_scanning; }

static void ckbd_json_put_str(FILE *f, const char *s) {
    fputc('"', f);
    for (; s && *s; s++) {
        unsigned char c = (unsigned char)*s;
        if (c == '"' || c == '\\') { fputc('\\', f); fputc(c, f); }
        else if (c >= 0x20 && c < 0x7f) fputc(c, f);
    }
    fputc('"', f);
}

static int ckbd_cand_cmp(const void *a, const void *b) {
    const ckbd_cand_t *x = (const ckbd_cand_t *)a;
    const ckbd_cand_t *y = (const ckbd_cand_t *)b;
    if (x->is_keyboard != y->is_keyboard) return y->is_keyboard - x->is_keyboard;
    return y->rssi - x->rssi;
}

static void ckbd_write_scan_json(void) {
    ckbd_cand_t sorted[CLASSIC_KBD_MAX_CANDS];
    int n = ckbd_cand_count;
    if (n > CLASSIC_KBD_MAX_CANDS) n = CLASSIC_KBD_MAX_CANDS;
    if (n > 0) {
        memcpy(sorted, ckbd_cands, (size_t)n * sizeof(ckbd_cand_t));
        qsort(sorted, (size_t)n, sizeof(ckbd_cand_t), ckbd_cand_cmp);
    }
    char tmp[128];
    snprintf(tmp, sizeof(tmp), "%s.tmp", CLASSIC_SCAN_FILE);
    FILE *f = fopen(tmp, "w");
    if (!f) return;
    fprintf(f, "{\"scanning\": %s, \"devices\": [\n", ckbd_scanning ? "true" : "false");
    for (int i = 0; i < n; i++) {
        const ckbd_cand_t *c = &sorted[i];
        fprintf(f, "  {\"addr\": \"%s\", \"name\": ", bd_addr_to_str(c->addr));
        ckbd_json_put_str(f, c->name);
        fprintf(f, ", \"cod\": \"0x%06x\", \"rssi\": %d, \"is_keyboard\": %s, \"transport\": \"classic\"}%s\n",
                (unsigned)c->cod, c->rssi, c->is_keyboard ? "true" : "false",
                i + 1 < n ? "," : "");
    }
    fprintf(f, "]}\n");
    fclose(f);
    rename(tmp, CLASSIC_SCAN_FILE);
}

static void ckbd_record_cand(const bd_addr_t addr, uint32_t cod, const char *name, int rssi) {
    int idx = -1;
    for (int i = 0; i < ckbd_cand_count; i++) {
        if (memcmp(ckbd_cands[i].addr, addr, 6) == 0) { idx = i; break; }
    }
    bool is_kbd = bt_classic_keyboard_cod_matches(cod);
    if (idx < 0) {
        if (ckbd_cand_count < CLASSIC_KBD_MAX_CANDS) {
            idx = ckbd_cand_count++;
        } else {
            int victim = -1;
            for (int i = 0; i < ckbd_cand_count; i++) {
                if (ckbd_cands[i].is_keyboard) continue;
                if (victim < 0 || ckbd_cands[i].rssi < ckbd_cands[victim].rssi) victim = i;
            }
            if (!is_kbd || victim < 0) return;
            idx = victim;
        }
        memset(&ckbd_cands[idx], 0, sizeof(ckbd_cands[idx]));
        memcpy(ckbd_cands[idx].addr, addr, 6);
        ckbd_cands[idx].rssi = rssi;
    }
    if (cod) ckbd_cands[idx].cod = cod;
    if (is_kbd) ckbd_cands[idx].is_keyboard = true;
    if (rssi != 0) ckbd_cands[idx].rssi = rssi;
    if (name && name[0]) ckbd_sanitize_name(ckbd_cands[idx].name, sizeof(ckbd_cands[idx].name), name);
}

void bt_classic_keyboard_init(void) {
    ckbd_load_state();
    if (ckbd_have) {
        char msg[128];
        snprintf(msg, sizeof(msg), "Classic HID keyboard: %s%s%s registered",
                 bd_addr_to_str(ckbd_addr), ckbd_name[0] ? " (" : "", ckbd_name[0] ? ckbd_name : "");
        if (ckbd_name[0]) strncat(msg, ")", sizeof(msg) - strlen(msg) - 1);
        log_msg(msg);
    }
}

static void ckbd_pairing_end(const char *why) {
    ckbd_pairing = false;
    ckbd_scanning = false;
    ckbd_found = false;
    ckbd_connecting = false;
    ckbd_pair_name[0] = '\0';
    gap_inquiry_set_lap(CLASSIC_KBD_GIAC);
    ckbd_write_scan_json();
    char msg[128];
    snprintf(msg, sizeof(msg), "Classic HID keyboard: ended (%s)", why);
    log_msg(msg);
    ckbd_status_changed();
}

static void ckbd_begin_connect(const bd_addr_t addr) {
    uint16_t cid = 0;
    uint8_t status = hid_device_connect((uint8_t *)addr, &cid);
    if (status != ERROR_CODE_SUCCESS) {
        char msg[96];
        snprintf(msg, sizeof(msg), "connect failed, status 0x%02x", status);
        ckbd_pairing_end(msg);
        return;
    }
    ckbd_connecting = true;
    char msg[96];
    snprintf(msg, sizeof(msg), "Classic HID keyboard: connecting to %s (cid=0x%04x)",
             bd_addr_to_str(addr), cid);
    log_msg(msg);
}

void bt_classic_keyboard_scan_start(void) {
    if (ckbd_pairing || ckbd_scanning || bt_classic_input_pairing()) {
        log_msg("Classic HID keyboard: scan skipped (inquiry already active)");
        return;
    }
    ckbd_cand_count = 0;
    ckbd_scanning = true;
    ckbd_write_scan_json();
    gap_inquiry_set_lap(CLASSIC_KBD_GIAC);
    int err = gap_inquiry_start(CLASSIC_KBD_INQUIRY_UNITS);
    char msg[96];
    snprintf(msg, sizeof(msg), "Classic HID keyboard: scanning (GIAC), err=%d", err);
    log_msg(msg);
    if (err) ckbd_pairing_end("inquiry could not start");
    else ckbd_status_changed();
}

void bt_classic_keyboard_pair_start(const bd_addr_t target_addr, bool has_addr) {
    if (ckbd_pairing || ckbd_scanning || bt_classic_input_pairing()) {
        log_msg("Classic HID keyboard: pair skipped (already active)");
        return;
    }
    ckbd_pairing = true;
    ckbd_found = false;
    ckbd_connecting = false;
    ckbd_pair_name[0] = '\0';
    if (has_addr && !is_null_bd_addr(target_addr)) {
        if (ckbd_is_known_host_or_remote(target_addr)) {
            ckbd_pairing_end("target address belongs to a host or BD remote");
            return;
        }
        memcpy(ckbd_pair_addr, target_addr, 6);
        for (int i = 0; i < ckbd_cand_count; i++) {
            if (memcmp(ckbd_cands[i].addr, target_addr, 6) == 0 && ckbd_cands[i].name[0]) {
                snprintf(ckbd_pair_name, sizeof(ckbd_pair_name), "%s", ckbd_cands[i].name);
                break;
            }
        }
        ckbd_found = true;
        char msg[128];
        snprintf(msg, sizeof(msg), "Classic HID keyboard: pairing directly with %s", bd_addr_to_str(target_addr));
        log_msg(msg);
        ckbd_status_changed();
        ckbd_begin_connect(ckbd_pair_addr);
        return;
    }
    ckbd_cand_count = 0;
    ckbd_scanning = true;
    ckbd_write_scan_json();
    gap_inquiry_set_lap(CLASSIC_KBD_GIAC);
    int err = gap_inquiry_start(CLASSIC_KBD_INQUIRY_UNITS);
    char msg[128];
    snprintf(msg, sizeof(msg), "Classic HID keyboard: looking for a keyboard in pairing mode, err=%d", err);
    log_msg(msg);
    if (err) ckbd_pairing_end("inquiry could not start");
    else ckbd_status_changed();
}

void bt_classic_keyboard_connect(void) {
    if (!ckbd_have || ckbd_cid || ckbd_pairing) return;
    uint16_t cid = 0;
    uint8_t status = hid_device_connect(ckbd_addr, &cid);
    char msg[96];
    snprintf(msg, sizeof(msg), "Classic HID keyboard: reconnect to %s status=0x%02x cid=0x%04x",
             bd_addr_to_str(ckbd_addr), status, cid);
    log_msg(msg);
}

void bt_classic_keyboard_forget(void) {
    if (ckbd_cid) hid_device_disconnect(ckbd_cid);
    ckbd_cid = 0;
    if ((ckbd_pairing || ckbd_scanning) && !ckbd_connecting) gap_inquiry_stop();
    if (ckbd_pairing && ckbd_connecting) {
        memcpy(ckbd_drop_addr, ckbd_pair_addr, 6);
        ckbd_drop = true;
    }
    if (ckbd_pairing || ckbd_scanning) ckbd_pairing_end("cancelled");
    bool had = ckbd_have;
    if (ckbd_have) gap_drop_link_key_for_bd_addr(ckbd_addr);
    ckbd_have = false;
    ckbd_name[0] = '\0';
    memset(ckbd_addr, 0, sizeof(ckbd_addr));
    ckbd_save_state();
    log_msg(had ? "Classic HID keyboard: forgotten" : "Classic HID keyboard: none to forget");
    ckbd_status_changed();
}

void bt_classic_keyboard_inquiry_result(const bd_addr_t addr, uint32_t cod,
                                        const char *name, int rssi) {
    if (!ckbd_scanning && !ckbd_pairing) return;
    if (ckbd_is_known_host_or_remote(addr)) return;
    bool is_kbd = bt_classic_keyboard_cod_matches(cod);
    ckbd_record_cand(addr, cod, name, rssi);
    char msg[160];
    snprintf(msg, sizeof(msg), "Classic inquiry: %s cod=0x%06x rssi=%d kbd=%d name='%s'",
             bd_addr_to_str(addr), (unsigned)cod, rssi, is_kbd ? 1 : 0, name ? name : "");
    log_msg(msg);
    ckbd_write_scan_json();
    if (ckbd_pairing && !ckbd_found && is_kbd) {
        ckbd_found = true;
        memcpy(ckbd_pair_addr, addr, 6);
        ckbd_sanitize_name(ckbd_pair_name, sizeof(ckbd_pair_name), name);
        snprintf(msg, sizeof(msg), "Classic HID keyboard: selected %s ('%s', cod=0x%06x)",
                 bd_addr_to_str(addr), ckbd_pair_name, (unsigned)cod);
        log_msg(msg);
        gap_inquiry_stop();
    }
}

void bt_classic_keyboard_inquiry_complete(void) {
    if (!ckbd_scanning && !ckbd_pairing) return;
    ckbd_scanning = false;
    ckbd_write_scan_json();
    if (!ckbd_pairing || ckbd_connecting) {
        char msg[64];
        snprintf(msg, sizeof(msg), "Classic HID keyboard: scan complete (%d devices)", ckbd_cand_count);
        log_msg(msg);
        ckbd_status_changed();
        return;
    }
    if (!ckbd_found) {
        ckbd_pairing_end("no Classic BT keyboard found");
        return;
    }
    ckbd_begin_connect(ckbd_pair_addr);
}

bool bt_classic_keyboard_confirm_request(const bd_addr_t addr) {
    if (!ckbd_is_being_paired(addr) && !ckbd_is_registered(addr)) return false;
    log_msg("Classic HID keyboard: SSP User Confirmation Request -> auto-accepting");
    return true;
}

bool bt_classic_keyboard_passkey_request(const bd_addr_t addr) {
    if (!ckbd_is_being_paired(addr) && !ckbd_is_registered(addr)) return false;
    log_msg("Classic HID keyboard: SSP Passkey Request -> replying 0");
    return true;
}

bool bt_classic_keyboard_pin_request(const bd_addr_t addr) {
    if (!ckbd_is_being_paired(addr) && !ckbd_is_registered(addr)) return false;
    log_msg("Classic HID keyboard: legacy PIN request -> replying 0000");
    gap_pin_code_response((uint8_t *)addr, "0000");
    return true;
}

bool bt_classic_keyboard_on_opened(uint8_t status, uint16_t cid, const bd_addr_t addr) {
    if (ckbd_is_dropped(addr) && !ckbd_is_being_paired(addr)) {
        ckbd_drop = false;
        if (status == ERROR_CODE_SUCCESS && cid) hid_device_disconnect(cid);
        log_msg("Classic HID keyboard: dropped forgotten pending connection");
        return true;
    }
    bool pairing = ckbd_is_being_paired(addr);
    if (!pairing && !ckbd_is_registered(addr)) return false;
    char msg[128];
    if (status != ERROR_CODE_SUCCESS) {
        if (pairing) {
            snprintf(msg, sizeof(msg), "opening %s failed, status 0x%02x", bd_addr_to_str(addr), status);
            ckbd_pairing_end(msg);
        } else {
            snprintf(msg, sizeof(msg), "Classic HID keyboard: reconnect %s failed, status 0x%02x",
                     bd_addr_to_str(addr), status);
            log_msg(msg);
        }
        return true;
    }
    if (pairing) {
        if (ckbd_cid && ckbd_cid != cid && memcmp(ckbd_addr, addr, 6) != 0) hid_device_disconnect(ckbd_cid);
        memcpy(ckbd_addr, addr, 6);
        snprintf(ckbd_name, sizeof(ckbd_name), "%s", ckbd_pair_name);
        ckbd_have = true;
        ckbd_save_state();
        ckbd_cid = cid;
        ckbd_raw_log_left = CLASSIC_KBD_LOG_FIRST_N;
        snprintf(msg, sizeof(msg), "Classic HID keyboard: paired %s%s%s",
                 bd_addr_to_str(addr), ckbd_name[0] ? " (" : "", ckbd_name[0] ? ckbd_name : "");
        if (ckbd_name[0]) strncat(msg, ")", sizeof(msg) - strlen(msg) - 1);
        log_msg(msg);
        ckbd_pairing_end("paired");
        return true;
    }
    ckbd_cid = cid;
    ckbd_raw_log_left = CLASSIC_KBD_LOG_FIRST_N;
    snprintf(msg, sizeof(msg), "Classic HID keyboard: %s connected (cid=0x%04x)",
             bd_addr_to_str(addr), cid);
    log_msg(msg);
    ckbd_status_changed();
    return true;
}

bool bt_classic_keyboard_on_closed(uint16_t cid) {
    if (cid == 0 || cid != ckbd_cid) return false;
    ckbd_cid = 0;
    /* Release any key that might have been held when the keyboard slept. */
    static const uint8_t up[9] = {0x01, 0, 0, 0, 0, 0, 0, 0, 0};
    bt_remote_keyboard_report(ckbd_addr, up, sizeof(up), true);
    log_msg("Classic HID keyboard: disconnected");
    ckbd_status_changed();
    return true;
}

bool bt_classic_keyboard_report(uint16_t hid_cid, const uint8_t *packet, uint16_t size) {
    if (hid_cid == 0 || hid_cid != ckbd_cid || !packet || size == 0) return false;
    if (ckbd_raw_log_left > 0) {
        ckbd_raw_log_left--;
        char hex[96];
        int p = snprintf(hex, sizeof(hex), "Classic HID keyboard raw len=%u:", (unsigned)size);
        for (uint16_t i = 0; i < size && i < 16 && p < (int)sizeof(hex) - 4; i++)
            p += snprintf(hex + p, sizeof(hex) - (size_t)p, " %02X", packet[i]);
        log_msg(hex);
    }
    if (packet[0] != 0xA1) return true;
    if (size == 10 && packet[1] == 0x01) {
        bt_remote_keyboard_report(ckbd_addr, packet + 1, 9, true);
    } else if (size == 9) {
        bt_remote_keyboard_report(ckbd_addr, packet + 1, 8, false);
    } else {
        hub_bt_log_debug("Classic HID keyboard: non-boot report ignored");
    }
    return true;
}
