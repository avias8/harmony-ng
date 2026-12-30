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
} kbd_cand_t;

static bd_addr_t s_addr;
static char s_name[CLASSIC_KBD_NAME_MAX];
static bool s_have;
static uint16_t s_cid;
static bool s_scanning;
static bool s_pairing;
static bool s_found;
static bool s_connecting;
static bool s_drop;
static bd_addr_t s_pair_addr;
static char s_pair_name[CLASSIC_KBD_NAME_MAX];
static bd_addr_t s_drop_addr;
static char s_addr_str[18];
static int s_raw_log_left;

static kbd_cand_t s_cands[CLASSIC_KBD_MAX_CANDS];
static int s_cand_count;

static void status_changed(void) {
    update_status(app_state == APP_READY ? "ready" : "standby");
}

static void sanitize_name(char *dst, size_t dst_len, const char *src) {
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

static void save_state(void) {
    if (s_have) {
        char buf[128];
        if (s_name[0])
            snprintf(buf, sizeof(buf), "%s %s\n", bd_addr_to_str(s_addr), s_name);
        else
            snprintf(buf, sizeof(buf), "%s\n", bd_addr_to_str(s_addr));
        atomic_file_write(CLASSIC_KEYBOARD_FILE, buf, strlen(buf));
    } else {
        unlink(CLASSIC_KEYBOARD_FILE);
    }
}

static void load_state(void) {
    s_have = false;
    s_name[0] = '\0';
    FILE *f = fopen(CLASSIC_KEYBOARD_FILE, "r");
    if (!f) return;
    char line[128] = "";
    unsigned int b[6];
    if (fgets(line, sizeof(line), f) &&
        sscanf(line, "%2x:%2x:%2x:%2x:%2x:%2x", &b[0], &b[1], &b[2], &b[3], &b[4], &b[5]) == 6) {
        for (int i = 0; i < 6; i++) s_addr[i] = (uint8_t)b[i];
        s_have = true;
        char *sp = strchr(line, ' ');
        if (sp) {
            while (*sp == ' ') sp++;
            size_t n = strlen(sp);
            while (n > 0 && (sp[n - 1] == '\n' || sp[n - 1] == '\r')) sp[--n] = '\0';
            sanitize_name(s_name, sizeof(s_name), sp);
        }
    }
    fclose(f);
}

static bool is_known_host_or_remote(const bd_addr_t addr) {
    if (bt_classic_input_is_ours(addr)) return true;
    for (int i = 0; i < MAX_HOST_CONNS; i++) {
        if (!is_null_bd_addr(g_hosts[i].addr) && memcmp(g_hosts[i].addr, addr, 6) == 0) return true;
    }
    return false;
}

static bool is_registered(const uint8_t *addr) {
    return s_have && memcmp(addr, s_addr, 6) == 0;
}

static bool is_being_paired(const uint8_t *addr) {
    return s_pairing && s_found && memcmp(addr, s_pair_addr, 6) == 0;
}

static bool is_dropped(const uint8_t *addr) {
    return s_drop && memcmp(addr, s_drop_addr, 6) == 0;
}

bool bt_classic_keyboard_is_ours(const bd_addr_t addr) {
    return is_dropped(addr) || is_registered(addr) || is_being_paired(addr);
}

const char *bt_classic_keyboard_addr_str(void) {
    if (!s_have) return "";
    snprintf(s_addr_str, sizeof(s_addr_str), "%s", bd_addr_to_str(s_addr));
    return s_addr_str;
}

const char *bt_classic_keyboard_name(void) { return s_name; }
bool bt_classic_keyboard_connected(void) { return s_cid != 0; }
bool bt_classic_keyboard_pairing(void) { return s_pairing; }
bool bt_classic_keyboard_scanning(void) { return s_scanning; }

static void json_put_str(FILE *f, const char *s) {
    fputc('"', f);
    for (; s && *s; s++) {
        unsigned char c = (unsigned char)*s;
        if (c == '"' || c == '\\') { fputc('\\', f); fputc(c, f); }
        else if (c >= 0x20 && c < 0x7f) fputc(c, f);
    }
    fputc('"', f);
}

static int cand_cmp(const void *a, const void *b) {
    const kbd_cand_t *x = (const kbd_cand_t *)a;
    const kbd_cand_t *y = (const kbd_cand_t *)b;
    if (x->is_keyboard != y->is_keyboard) return y->is_keyboard - x->is_keyboard;
    return y->rssi - x->rssi;
}

static void write_scan_json(void) {
    kbd_cand_t sorted[CLASSIC_KBD_MAX_CANDS];
    int n = s_cand_count;
    if (n > CLASSIC_KBD_MAX_CANDS) n = CLASSIC_KBD_MAX_CANDS;
    if (n > 0) {
        memcpy(sorted, s_cands, (size_t)n * sizeof(kbd_cand_t));
        qsort(sorted, (size_t)n, sizeof(kbd_cand_t), cand_cmp);
    }
    char tmp[128];
    snprintf(tmp, sizeof(tmp), "%s.tmp", CLASSIC_SCAN_FILE);
    FILE *f = fopen(tmp, "w");
    if (!f) return;
    fprintf(f, "{\"scanning\": %s, \"devices\": [\n", s_scanning ? "true" : "false");
    for (int i = 0; i < n; i++) {
        const kbd_cand_t *c = &sorted[i];
        fprintf(f, "  {\"addr\": \"%s\", \"name\": ", bd_addr_to_str(c->addr));
        json_put_str(f, c->name);
        fprintf(f, ", \"cod\": \"0x%06x\", \"rssi\": %d, \"is_keyboard\": %s, \"transport\": \"classic\"}%s\n",
                (unsigned)c->cod, c->rssi, c->is_keyboard ? "true" : "false",
                i + 1 < n ? "," : "");
    }
    fprintf(f, "]}\n");
    fclose(f);
    rename(tmp, CLASSIC_SCAN_FILE);
}

static void record_cand(const bd_addr_t addr, uint32_t cod, const char *name, int rssi) {
    int idx = -1;
    for (int i = 0; i < s_cand_count; i++) {
        if (memcmp(s_cands[i].addr, addr, 6) == 0) { idx = i; break; }
    }
    bool is_kbd = bt_classic_keyboard_cod_matches(cod);
    if (idx < 0) {
        if (s_cand_count < CLASSIC_KBD_MAX_CANDS) {
            idx = s_cand_count++;
        } else {
            int victim = -1;
            for (int i = 0; i < s_cand_count; i++) {
                if (s_cands[i].is_keyboard) continue;
                if (victim < 0 || s_cands[i].rssi < s_cands[victim].rssi) victim = i;
            }
            if (!is_kbd || victim < 0) return;
            idx = victim;
        }
        memset(&s_cands[idx], 0, sizeof(s_cands[idx]));
        memcpy(s_cands[idx].addr, addr, 6);
        s_cands[idx].rssi = rssi;
    }
    if (cod) s_cands[idx].cod = cod;
    if (is_kbd) s_cands[idx].is_keyboard = true;
    if (rssi != 0) s_cands[idx].rssi = rssi;
    if (name && name[0]) sanitize_name(s_cands[idx].name, sizeof(s_cands[idx].name), name);
}

void bt_classic_keyboard_init(void) {
    load_state();
    if (s_have) {
        char msg[128];
        snprintf(msg, sizeof(msg), "Classic HID keyboard: %s%s%s registered",
                 bd_addr_to_str(s_addr), s_name[0] ? " (" : "", s_name[0] ? s_name : "");
        if (s_name[0]) strncat(msg, ")", sizeof(msg) - strlen(msg) - 1);
        log_msg(msg);
    }
}

static void pairing_end(const char *why) {
    s_pairing = false;
    s_scanning = false;
    s_found = false;
    s_connecting = false;
    s_pair_name[0] = '\0';
    gap_inquiry_set_lap(CLASSIC_KBD_GIAC);
    write_scan_json();
    char msg[128];
    snprintf(msg, sizeof(msg), "Classic HID keyboard: ended (%s)", why);
    log_msg(msg);
    status_changed();
}

static void begin_connect(const bd_addr_t addr) {
    uint16_t cid = 0;
    uint8_t status = hid_device_connect((uint8_t *)addr, &cid);
    if (status != ERROR_CODE_SUCCESS) {
        char msg[96];
        snprintf(msg, sizeof(msg), "connect failed, status 0x%02x", status);
        pairing_end(msg);
        return;
    }
    s_connecting = true;
    char msg[96];
    snprintf(msg, sizeof(msg), "Classic HID keyboard: connecting to %s (cid=0x%04x)",
             bd_addr_to_str(addr), cid);
    log_msg(msg);
}

void bt_classic_keyboard_scan_start(void) {
    if (s_pairing || s_scanning || bt_classic_input_pairing()) {
        log_msg("Classic HID keyboard: scan skipped (inquiry already active)");
        return;
    }
    s_cand_count = 0;
    s_scanning = true;
    write_scan_json();
    gap_inquiry_set_lap(CLASSIC_KBD_GIAC);
    int err = gap_inquiry_start(CLASSIC_KBD_INQUIRY_UNITS);
    char msg[96];
    snprintf(msg, sizeof(msg), "Classic HID keyboard: scanning (GIAC), err=%d", err);
    log_msg(msg);
    if (err) pairing_end("inquiry could not start");
    else status_changed();
}

void bt_classic_keyboard_pair_start(const bd_addr_t target_addr, bool has_addr) {
    if (s_pairing || s_scanning || bt_classic_input_pairing()) {
        log_msg("Classic HID keyboard: pair skipped (already active)");
        return;
    }
    s_pairing = true;
    s_found = false;
    s_connecting = false;
    s_pair_name[0] = '\0';
    if (has_addr && !is_null_bd_addr(target_addr)) {
        if (is_known_host_or_remote(target_addr)) {
            pairing_end("target address belongs to a host or BD remote");
            return;
        }
        memcpy(s_pair_addr, target_addr, 6);
        for (int i = 0; i < s_cand_count; i++) {
            if (memcmp(s_cands[i].addr, target_addr, 6) == 0 && s_cands[i].name[0]) {
                snprintf(s_pair_name, sizeof(s_pair_name), "%s", s_cands[i].name);
                break;
            }
        }
        s_found = true;
        char msg[128];
        snprintf(msg, sizeof(msg), "Classic HID keyboard: pairing directly with %s", bd_addr_to_str(target_addr));
        log_msg(msg);
        status_changed();
        begin_connect(s_pair_addr);
        return;
    }
    s_cand_count = 0;
    s_scanning = true;
    write_scan_json();
    gap_inquiry_set_lap(CLASSIC_KBD_GIAC);
    int err = gap_inquiry_start(CLASSIC_KBD_INQUIRY_UNITS);
    char msg[128];
    snprintf(msg, sizeof(msg), "Classic HID keyboard: looking for a keyboard in pairing mode, err=%d", err);
    log_msg(msg);
    if (err) pairing_end("inquiry could not start");
    else status_changed();
}

void bt_classic_keyboard_connect(void) {
    if (!s_have || s_cid || s_pairing) return;
    uint16_t cid = 0;
    uint8_t status = hid_device_connect(s_addr, &cid);
    char msg[96];
    snprintf(msg, sizeof(msg), "Classic HID keyboard: reconnect to %s status=0x%02x cid=0x%04x",
             bd_addr_to_str(s_addr), status, cid);
    log_msg(msg);
}

void bt_classic_keyboard_forget(void) {
    if (s_cid) hid_device_disconnect(s_cid);
    s_cid = 0;
    if ((s_pairing || s_scanning) && !s_connecting) gap_inquiry_stop();
    if (s_pairing && s_connecting) {
        memcpy(s_drop_addr, s_pair_addr, 6);
        s_drop = true;
    }
    if (s_pairing || s_scanning) pairing_end("cancelled");
    bool had = s_have;
    if (s_have) gap_drop_link_key_for_bd_addr(s_addr);
    s_have = false;
    s_name[0] = '\0';
    memset(s_addr, 0, sizeof(s_addr));
    save_state();
    log_msg(had ? "Classic HID keyboard: forgotten" : "Classic HID keyboard: none to forget");
    status_changed();
}

void bt_classic_keyboard_inquiry_result(const bd_addr_t addr, uint32_t cod,
                                        const char *name, int rssi) {
    if (!s_scanning && !s_pairing) return;
    if (is_known_host_or_remote(addr)) return;
    bool is_kbd = bt_classic_keyboard_cod_matches(cod);
    record_cand(addr, cod, name, rssi);
    char msg[160];
    snprintf(msg, sizeof(msg), "Classic inquiry: %s cod=0x%06x rssi=%d kbd=%d name='%s'",
             bd_addr_to_str(addr), (unsigned)cod, rssi, is_kbd ? 1 : 0, name ? name : "");
    log_msg(msg);
    write_scan_json();
    if (s_pairing && !s_found && is_kbd) {
        s_found = true;
        memcpy(s_pair_addr, addr, 6);
        sanitize_name(s_pair_name, sizeof(s_pair_name), name);
        snprintf(msg, sizeof(msg), "Classic HID keyboard: selected %s ('%s', cod=0x%06x)",
                 bd_addr_to_str(addr), s_pair_name, (unsigned)cod);
        log_msg(msg);
        gap_inquiry_stop();
    }
}

void bt_classic_keyboard_inquiry_complete(void) {
    if (!s_scanning && !s_pairing) return;
    s_scanning = false;
    write_scan_json();
    if (!s_pairing || s_connecting) {
        char msg[64];
        snprintf(msg, sizeof(msg), "Classic HID keyboard: scan complete (%d devices)", s_cand_count);
        log_msg(msg);
        status_changed();
        return;
    }
    if (!s_found) {
        pairing_end("no Classic BT keyboard found");
        return;
    }
    begin_connect(s_pair_addr);
}

bool bt_classic_keyboard_confirm_request(const bd_addr_t addr) {
    if (!is_being_paired(addr) && !is_registered(addr)) return false;
    log_msg("Classic HID keyboard: SSP User Confirmation Request -> auto-accepting");
    return true;
}

bool bt_classic_keyboard_passkey_request(const bd_addr_t addr) {
    if (!is_being_paired(addr) && !is_registered(addr)) return false;
    log_msg("Classic HID keyboard: SSP Passkey Request -> replying 0");
    return true;
}

bool bt_classic_keyboard_pin_request(const bd_addr_t addr) {
    if (!is_being_paired(addr) && !is_registered(addr)) return false;
    log_msg("Classic HID keyboard: legacy PIN request -> replying 0000");
    gap_pin_code_response((uint8_t *)addr, "0000");
    return true;
}

bool bt_classic_keyboard_on_opened(uint8_t status, uint16_t cid, const bd_addr_t addr) {
    if (is_dropped(addr) && !is_being_paired(addr)) {
        s_drop = false;
        if (status == ERROR_CODE_SUCCESS && cid) hid_device_disconnect(cid);
        log_msg("Classic HID keyboard: dropped forgotten pending connection");
        return true;
    }
    bool pairing = is_being_paired(addr);
    if (!pairing && !is_registered(addr)) return false;
    char msg[128];
    if (status != ERROR_CODE_SUCCESS) {
        if (pairing) {
            snprintf(msg, sizeof(msg), "opening %s failed, status 0x%02x", bd_addr_to_str(addr), status);
            pairing_end(msg);
        } else {
            snprintf(msg, sizeof(msg), "Classic HID keyboard: reconnect %s failed, status 0x%02x",
                     bd_addr_to_str(addr), status);
            log_msg(msg);
        }
        return true;
    }
    if (pairing) {
        if (s_cid && s_cid != cid && memcmp(s_addr, addr, 6) != 0) hid_device_disconnect(s_cid);
        memcpy(s_addr, addr, 6);
        snprintf(s_name, sizeof(s_name), "%s", s_pair_name);
        s_have = true;
        save_state();
        s_cid = cid;
        s_raw_log_left = CLASSIC_KBD_LOG_FIRST_N;
        snprintf(msg, sizeof(msg), "Classic HID keyboard: paired %s%s%s",
                 bd_addr_to_str(addr), s_name[0] ? " (" : "", s_name[0] ? s_name : "");
        if (s_name[0]) strncat(msg, ")", sizeof(msg) - strlen(msg) - 1);
        log_msg(msg);
        pairing_end("paired");
        return true;
    }
    s_cid = cid;
    s_raw_log_left = CLASSIC_KBD_LOG_FIRST_N;
    snprintf(msg, sizeof(msg), "Classic HID keyboard: %s connected (cid=0x%04x)",
             bd_addr_to_str(addr), cid);
    log_msg(msg);
    status_changed();
    return true;
}

bool bt_classic_keyboard_on_closed(uint16_t cid) {
    if (cid == 0 || cid != s_cid) return false;
    s_cid = 0;
    /* Release any key that might have been held when the keyboard slept. */
    static const uint8_t up[9] = {0x01, 0, 0, 0, 0, 0, 0, 0, 0};
    bt_remote_keyboard_report(s_addr, up, sizeof(up), true);
    log_msg("Classic HID keyboard: disconnected");
    status_changed();
    return true;
}

bool bt_classic_keyboard_report(uint16_t hid_cid, const uint8_t *packet, uint16_t size) {
    if (hid_cid == 0 || hid_cid != s_cid || !packet || size == 0) return false;
    if (s_raw_log_left > 0) {
        s_raw_log_left--;
        char hex[96];
        int p = snprintf(hex, sizeof(hex), "Classic HID keyboard raw len=%u:", (unsigned)size);
        for (uint16_t i = 0; i < size && i < 16 && p < (int)sizeof(hex) - 4; i++)
            p += snprintf(hex + p, sizeof(hex) - (size_t)p, " %02X", packet[i]);
        log_msg(hex);
    }
    if (packet[0] != 0xA1) return true;
    if (size == 10 && packet[1] == 0x01) {
        bt_remote_keyboard_report(s_addr, packet + 1, 9, true);
    } else if (size == 9) {
        bt_remote_keyboard_report(s_addr, packet + 1, 8, false);
    } else {
        hub_bt_log_debug("Classic HID keyboard: non-boot report ignored");
    }
    return true;
}
