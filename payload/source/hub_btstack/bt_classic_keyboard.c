/* Classic Bluetooth (BR/EDR) HID keyboard input (bt_classic_keyboard.h). */
#define _GNU_SOURCE
#include "bt_classic_keyboard.h"
#include "bt_classic_kbd_desc.h"
#include "bt_classic_input.h"
#include "bt_pairing.h"
#include "bt_remote.h"
#include "../atomic_file.h"
#ifndef BT_FAKE_BTSTACK
#include "classic/sdp_client.h"
#include "classic/sdp_util.h"
#endif

#define CLASSIC_KBD_INQUIRY_UNITS 8 /* 8 x 1.28 s */
#define CLASSIC_KBD_GIAC          0x9E8B33
#define CLASSIC_KBD_MAX_CANDS     24
#define CLASSIC_KBD_NAME_MAX      64
#define CLASSIC_KBD_LOG_FIRST_N   10
#define CLASSIC_KBD_DESC_MAX      2048
#define CLASSIC_KBD_SDP_ATTR_MAX  2048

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
static bool ckbd_has_battery;
static int ckbd_battery;

static uint8_t ckbd_desc[CLASSIC_KBD_DESC_MAX];
static uint16_t ckbd_desc_len;
static ckbd_hid_map_t ckbd_hid_map;

static ckbd_cand_t ckbd_cands[CLASSIC_KBD_MAX_CANDS];
static int ckbd_cand_count;

#ifndef BT_FAKE_BTSTACK
static bool ckbd_sdp_active;
static bool ckbd_sdp_timer_armed;
static btstack_timer_source_t ckbd_sdp_timer;
static uint8_t ckbd_sdp_attr[CLASSIC_KBD_SDP_ATTR_MAX];
static uint16_t ckbd_sdp_attr_len;
static uint16_t ckbd_sdp_attr_id;
static uint8_t ckbd_sdp_name_buf[CLASSIC_KBD_NAME_MAX];
static uint16_t ckbd_sdp_name_len;
static const uint8_t ckbd_sdp_pattern[] = { 0x35, 0x03, 0x19, 0x11, 0x24 };
static const uint8_t ckbd_sdp_attrs[]   = { 0x35, 0x05, 0x0A, 0x00, 0x00, 0xFF, 0xFF };
#endif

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

#ifndef BT_FAKE_BTSTACK
static void ckbd_save_desc(void) {
    if (!ckbd_have || ckbd_desc_len == 0 || ckbd_desc_len > CLASSIC_KBD_DESC_MAX) return;
    uint8_t buf[6 + CLASSIC_KBD_DESC_MAX];
    memcpy(buf, ckbd_addr, 6);
    memcpy(buf + 6, ckbd_desc, ckbd_desc_len);
    atomic_file_write(CLASSIC_KEYBOARD_HID_FILE, buf, (size_t)(6 + ckbd_desc_len));
}
#endif

static void ckbd_load_desc(void) {
    ckbd_desc_len = 0;
    memset(&ckbd_hid_map, 0, sizeof(ckbd_hid_map));
    if (!ckbd_have) return;
    FILE *f = fopen(CLASSIC_KEYBOARD_HID_FILE, "rb");
    if (!f) return;
    uint8_t buf[6 + CLASSIC_KBD_DESC_MAX];
    size_t n = fread(buf, 1, sizeof(buf), f);
    fclose(f);
    if (n <= 6 || memcmp(buf, ckbd_addr, 6) != 0) return;
    ckbd_desc_len = (uint16_t)(n - 6);
    memcpy(ckbd_desc, buf + 6, ckbd_desc_len);
    ckbd_hid_map_parse(&ckbd_hid_map, ckbd_desc, ckbd_desc_len);
}

static void ckbd_load_state(void) {
    ckbd_have = false;
    ckbd_name[0] = '\0';
    ckbd_has_battery = false;
    ckbd_battery = -1;
    FILE *f = fopen(CLASSIC_KEYBOARD_FILE, "r");
    if (f) {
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
    ckbd_load_desc();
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
bool bt_classic_keyboard_has_battery(void) { return ckbd_has_battery; }
int bt_classic_keyboard_battery(void) { return ckbd_has_battery ? ckbd_battery : -1; }

#ifndef BT_FAKE_BTSTACK
/* Extract type-0x22 Report Descriptor bytes from SDP attribute 0x0206 (HIDDescriptorList). */
static void ckbd_extract_sdp_hid_desc(const uint8_t *list, uint16_t list_len) {
    if (!list || list_len < 4) return;
    des_iterator_t outer;
    if (!des_iterator_init(&outer, (uint8_t *)list)) return;
    while (des_iterator_has_more(&outer)) {
        if (des_iterator_get_type(&outer) == DE_DES) {
            uint8_t *entry = des_iterator_get_element(&outer);
            des_iterator_t inner;
            if (!des_iterator_init(&inner, entry)) {
                des_iterator_next(&outer);
                continue;
            }
            uint32_t dtype = 0;
            bool have_type = false;
            while (des_iterator_has_more(&inner)) {
                de_type_t t = des_iterator_get_type(&inner);
                uint8_t *el = des_iterator_get_element(&inner);
                if (!have_type && t == DE_UINT) {
                    uint32_t hsz = de_get_header_size(el);
                    uint32_t dsz = de_get_data_size(el);
                    if (dsz == 1 && (size_t)(el - list) + hsz + 1 <= list_len && el[hsz] == 0x22)
                        dtype = 0x22;
                    else if (dsz == 2 && (size_t)(el - list) + hsz + 2 <= list_len &&
                             el[hsz] == 0x00 && el[hsz + 1] == 0x22)
                        dtype = 0x22;
                    have_type = true;
                } else if (have_type && dtype == 0x22 && t == DE_STRING) {
                    uint32_t hsz = de_get_header_size(el);
                    uint32_t dsz = de_get_data_size(el);
                    if (dsz > 0 && dsz <= CLASSIC_KBD_DESC_MAX &&
                        (size_t)(el - list) + hsz + dsz <= list_len) {
                        ckbd_desc_len = (uint16_t)dsz;
                        memcpy(ckbd_desc, el + hsz, dsz);
                        ckbd_hid_map_parse(&ckbd_hid_map, ckbd_desc, ckbd_desc_len);
                        ckbd_save_desc();
                        char msg[256];
                        int p = snprintf(msg, sizeof(msg),
                                         "Classic HID keyboard: SDP HID descriptor %u bytes (%d consumer fields, rids:",
                                         (unsigned)ckbd_desc_len, ckbd_hid_map.nfields);
                        for (int r = 0; r < ckbd_hid_map.nids && p < (int)sizeof(msg) - 16; r++)
                            p += snprintf(msg + p, sizeof(msg) - (size_t)p, " %u", ckbd_hid_map.known_ids[r]);
                        p += snprintf(msg + p, sizeof(msg) - (size_t)p, ", usages:");
                        int shown = 0;
                        for (int f = 0; f < ckbd_hid_map.nfields && shown < 8 && p < (int)sizeof(msg) - 12; f++) {
                            if (!ckbd_hid_map.fields[f].is_array) {
                                p += snprintf(msg + p, sizeof(msg) - (size_t)p, " 0x%04x",
                                              ckbd_hid_map.fields[f].usage);
                                shown++;
                            } else {
                                p += snprintf(msg + p, sizeof(msg) - (size_t)p, " arr");
                                shown++;
                            }
                        }
                        snprintf(msg + p, sizeof(msg) - (size_t)p, ")");
                        log_msg(msg);
                        return;
                    }
                }
                des_iterator_next(&inner);
            }
        }
        des_iterator_next(&outer);
    }
    char hex[128];
    int p = snprintf(hex, sizeof(hex), "Classic HID keyboard: 0x0206 no 0x22 descriptor (len=%u):", (unsigned)list_len);
    for (uint16_t i = 0; i < list_len && i < 24 && p < (int)sizeof(hex) - 4; i++)
        p += snprintf(hex + p, sizeof(hex) - (size_t)p, " %02X", list[i]);
    log_msg(hex);
}

static void ckbd_extract_sdp_service_name(const uint8_t *attr, uint16_t attr_len) {
    if (ckbd_name[0] || !attr || attr_len < 2) return;
    if (de_get_element_type(attr) != DE_STRING) return;
    uint32_t hsz = de_get_header_size(attr);
    uint32_t dsz = de_get_data_size(attr);
    if (dsz == 0 || hsz + dsz > attr_len) return;
    char tmp[CLASSIC_KBD_NAME_MAX];
    size_t copy = dsz < sizeof(tmp) - 1 ? dsz : sizeof(tmp) - 1;
    memcpy(tmp, attr + hsz, copy);
    tmp[copy] = '\0';
    ckbd_sanitize_name(ckbd_name, sizeof(ckbd_name), tmp);
    if (ckbd_name[0]) {
        ckbd_save_state();
        char msg[128];
        snprintf(msg, sizeof(msg), "Classic HID keyboard: SDP service name '%s'", ckbd_name);
        log_msg(msg);
        ckbd_status_changed();
    }
}

static void ckbd_sdp_cb(uint8_t packet_type, uint16_t channel, uint8_t *packet, uint16_t size) {
    UNUSED(packet_type);
    UNUSED(channel);
    UNUSED(size);
    uint8_t ev = hci_event_packet_get_type(packet);
    if (ev == SDP_EVENT_QUERY_ATTRIBUTE_VALUE) {
        /* BTstack's sdp_client.c emits SDP_EVENT_QUERY_ATTRIBUTE_VALUE using the byte-stream layout. */
        uint16_t attr_id = sdp_event_query_attribute_byte_get_attribute_id(packet);
        uint16_t attr_len = sdp_event_query_attribute_byte_get_attribute_length(packet);
        uint16_t offset = sdp_event_query_attribute_byte_get_data_offset(packet);
        uint8_t data = sdp_event_query_attribute_byte_get_data(packet);
        if (offset == 0) {
            char amsg[96];
            snprintf(amsg, sizeof(amsg), "Classic HID keyboard SDP attr=0x%04x len=%u",
                     (unsigned)attr_id, (unsigned)attr_len);
            hub_bt_log_debug(amsg);
        }
        if (attr_id == BLUETOOTH_ATTRIBUTE_HID_DESCRIPTOR_LIST && attr_len <= CLASSIC_KBD_SDP_ATTR_MAX) {
            if (offset == 0) {
                ckbd_sdp_attr_id = attr_id;
                ckbd_sdp_attr_len = 0;
            }
            if (offset < CLASSIC_KBD_SDP_ATTR_MAX) {
                ckbd_sdp_attr[offset] = data;
                if (offset + 1 > ckbd_sdp_attr_len) ckbd_sdp_attr_len = (uint16_t)(offset + 1);
            }
            if (offset + 1 == attr_len) {
                ckbd_extract_sdp_hid_desc(ckbd_sdp_attr, ckbd_sdp_attr_len);
            }
        } else if (attr_id == 0x0100 && attr_len <= CLASSIC_KBD_NAME_MAX) {
            if (offset == 0) ckbd_sdp_name_len = 0;
            if (offset < CLASSIC_KBD_NAME_MAX) {
                ckbd_sdp_name_buf[offset] = data;
                if (offset + 1 > ckbd_sdp_name_len) ckbd_sdp_name_len = (uint16_t)(offset + 1);
            }
            if (offset + 1 == attr_len) {
                ckbd_extract_sdp_service_name(ckbd_sdp_name_buf, ckbd_sdp_name_len);
            }
        }
    } else if (ev == SDP_EVENT_QUERY_COMPLETE) {
        uint8_t status = sdp_event_query_complete_get_status(packet);
        ckbd_sdp_active = false;
        if (ckbd_desc_len == 0) {
            char msg[128];
            snprintf(msg, sizeof(msg),
                     "Classic HID keyboard: SDP query finished (status=0x%02x, no HID descriptor)",
                     status);
            log_msg(msg);
        }
    } else {
        char emsg[96];
        snprintf(emsg, sizeof(emsg), "Classic HID keyboard: SDP event 0x%02x", (unsigned)ev);
        log_msg(emsg);
    }
}

static void ckbd_sdp_cancel_timer(void) {
    if (ckbd_sdp_timer_armed) {
        btstack_run_loop_remove_timer(&ckbd_sdp_timer);
        ckbd_sdp_timer_armed = false;
    }
}

static void ckbd_start_sdp_now(void) {
    if (!ckbd_have || !ckbd_cid || ckbd_sdp_active) return;
    ckbd_sdp_active = true;
    ckbd_sdp_attr_len = 0;
    ckbd_sdp_name_len = 0;
    uint8_t err = sdp_client_query(&ckbd_sdp_cb, ckbd_addr, ckbd_sdp_pattern, ckbd_sdp_attrs);
    if (err != ERROR_CODE_SUCCESS) {
        ckbd_sdp_active = false;
        char msg[96];
        snprintf(msg, sizeof(msg), "Classic HID keyboard: SDP query start failed (0x%02x)", err);
        log_msg(msg);
    }
}

static void ckbd_sdp_timer_cb(btstack_timer_source_t *ts) {
    UNUSED(ts);
    ckbd_sdp_timer_armed = false;
    if (ckbd_desc_len == 0) ckbd_start_sdp_now();
}

static void ckbd_start_metadata_queries(void) {
    if (!ckbd_have) return;
    if (!ckbd_name[0]) {
        gap_remote_name_request(ckbd_addr, 0x01, 0);
    }
    if (ckbd_desc_len == 0 && !ckbd_sdp_active) {
        ckbd_sdp_cancel_timer();
        btstack_run_loop_set_timer_handler(&ckbd_sdp_timer, ckbd_sdp_timer_cb);
        btstack_run_loop_set_timer(&ckbd_sdp_timer, 500);
        btstack_run_loop_add_timer(&ckbd_sdp_timer);
        ckbd_sdp_timer_armed = true;
    }
}
#endif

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
        char msg[160];
        snprintf(msg, sizeof(msg),
                 "Classic HID keyboard: %s%s%s registered (desc=%u bytes, %d consumer fields)",
                 bd_addr_to_str(ckbd_addr), ckbd_name[0] ? " (" : "", ckbd_name[0] ? ckbd_name : "",
                 (unsigned)ckbd_desc_len, ckbd_hid_map.nfields);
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
    if (!ckbd_have || ckbd_cid || ckbd_pairing || g_host_connecting) return;
    uint16_t cid = 0;
    uint8_t status = hid_device_connect(ckbd_addr, &cid);
    char msg[96];
    snprintf(msg, sizeof(msg), "Classic HID keyboard: reconnect to %s status=0x%02x cid=0x%04x",
             bd_addr_to_str(ckbd_addr), status, cid);
    log_msg(msg);
}

void bt_classic_keyboard_query_sdp(void) {
    if (!ckbd_have || !ckbd_cid) {
        log_msg("Classic HID keyboard: SDP query skipped (not connected)");
        return;
    }
    ckbd_desc_len = 0;
    memset(&ckbd_hid_map, 0, sizeof(ckbd_hid_map));
    unlink(CLASSIC_KEYBOARD_HID_FILE);
#ifndef BT_FAKE_BTSTACK
    ckbd_sdp_cancel_timer();
    ckbd_start_sdp_now();
#endif
}

void bt_classic_keyboard_forget(void) {
#ifndef BT_FAKE_BTSTACK
    ckbd_sdp_cancel_timer();
#endif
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
    ckbd_has_battery = false;
    ckbd_battery = -1;
    ckbd_desc_len = 0;
    memset(&ckbd_hid_map, 0, sizeof(ckbd_hid_map));
    memset(ckbd_addr, 0, sizeof(ckbd_addr));
    ckbd_save_state();
    unlink(CLASSIC_KEYBOARD_HID_FILE);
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

void bt_classic_keyboard_on_remote_name(const bd_addr_t addr, const char *name) {
    if (!ckbd_is_registered(addr) || !name || !name[0]) return;
    char clean[CLASSIC_KBD_NAME_MAX];
    ckbd_sanitize_name(clean, sizeof(clean), name);
    if (!clean[0] || strcmp(clean, ckbd_name) == 0) return;
    snprintf(ckbd_name, sizeof(ckbd_name), "%s", clean);
    ckbd_save_state();
    char msg[128];
    snprintf(msg, sizeof(msg), "Classic HID keyboard: resolved name '%s'", ckbd_name);
    log_msg(msg);
    ckbd_status_changed();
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
        if (memcmp(ckbd_addr, addr, 6) != 0) {
            ckbd_desc_len = 0;
            memset(&ckbd_hid_map, 0, sizeof(ckbd_hid_map));
            unlink(CLASSIC_KEYBOARD_HID_FILE);
        }
        memcpy(ckbd_addr, addr, 6);
        snprintf(ckbd_name, sizeof(ckbd_name), "%s", ckbd_pair_name);
        ckbd_have = true;
        ckbd_save_state();
        ckbd_cid = cid;
        ckbd_has_battery = false;
        ckbd_battery = -1;
        ckbd_raw_log_left = CLASSIC_KBD_LOG_FIRST_N;
        snprintf(msg, sizeof(msg), "Classic HID keyboard: paired %s%s%s",
                 bd_addr_to_str(addr), ckbd_name[0] ? " (" : "", ckbd_name[0] ? ckbd_name : "");
        if (ckbd_name[0]) strncat(msg, ")", sizeof(msg) - strlen(msg) - 1);
        log_msg(msg);
        ckbd_pairing_end("paired");
#ifndef BT_FAKE_BTSTACK
        ckbd_start_metadata_queries();
#endif
        return true;
    }
    ckbd_cid = cid;
    ckbd_has_battery = false;
    ckbd_battery = -1;
    ckbd_raw_log_left = CLASSIC_KBD_LOG_FIRST_N;
    snprintf(msg, sizeof(msg), "Classic HID keyboard: %s connected (cid=0x%04x)",
             bd_addr_to_str(addr), cid);
    log_msg(msg);
    ckbd_status_changed();
#ifndef BT_FAKE_BTSTACK
    ckbd_start_metadata_queries();
#endif
    return true;
}

bool bt_classic_keyboard_on_closed(uint16_t cid) {
    if (cid == 0 || cid != ckbd_cid) return false;
#ifndef BT_FAKE_BTSTACK
    ckbd_sdp_cancel_timer();
#endif
    ckbd_cid = 0;
    /* Release any key or Consumer/media button that might have been held when the keyboard slept. */
    static const uint8_t up[9] = {0x01, 0, 0, 0, 0, 0, 0, 0, 0};
    bt_remote_keyboard_report(ckbd_addr, up, sizeof(up), true);
    bt_remote_keyboard_consumer(ckbd_addr, 0);
    log_msg("Classic HID keyboard: disconnected");
    ckbd_status_changed();
    return true;
}

bool bt_classic_keyboard_report(uint16_t hid_cid, const uint8_t *packet, uint16_t size) {
    if (hid_cid == 0 || hid_cid != ckbd_cid || !packet || size == 0) return false;
    if (ckbd_raw_log_left > 0 || access(BT_DEBUG_FLAG, F_OK) == 0) {
        if (ckbd_raw_log_left > 0) ckbd_raw_log_left--;
        char hex[96];
        int p = snprintf(hex, sizeof(hex), "Classic HID keyboard raw len=%u:", (unsigned)size);
        for (uint16_t i = 0; i < size && i < 16 && p < (int)sizeof(hex) - 4; i++)
            p += snprintf(hex + p, sizeof(hex) - (size_t)p, " %02X", packet[i]);
        log_msg(hex);
    }
    if (packet[0] != 0xA1) return true;

    /* Battery packet observed on Hangshi/Arteck HB342: A1 03 <pct> <bd_addr[6]> */
    if (size == 9 && packet[1] == 0x03 && memcmp(packet + 3, ckbd_addr, 6) == 0) {
        if (packet[2] <= 100) {
            if (!ckbd_has_battery || ckbd_battery != (int)packet[2]) {
                ckbd_has_battery = true;
                ckbd_battery = (int)packet[2];
                char msg[64];
                snprintf(msg, sizeof(msg), "Classic HID keyboard: battery %d%%", ckbd_battery);
                log_msg(msg);
                ckbd_status_changed();
            }
        }
        return true;
    }

    if (size == 10 && packet[1] == 0x01) {
        bt_remote_keyboard_report(ckbd_addr, packet + 1, 9, true);
        return true;
    }
    if (size == 9 && packet[1] != 0x03) {
        bt_remote_keyboard_report(ckbd_addr, packet + 1, 8, false);
        return true;
    }

    /* Consumer / System Control reports decoded via cached SDP HID descriptor. */
    uint16_t usage = 0;
    if (size >= 3 && ckbd_hid_map_decode(&ckbd_hid_map, packet + 1, (uint16_t)(size - 1), &usage)) {
        bt_remote_keyboard_consumer(ckbd_addr, usage);
    } else if (ckbd_desc_len == 0 && size >= 4 && packet[1] == 0x02) {
        usage = (uint16_t)(packet[2] | ((uint16_t)packet[3] << 8));
        bt_remote_keyboard_consumer(ckbd_addr, usage);
    } else {
        hub_bt_log_debug("Classic HID keyboard: non-boot report ignored");
    }
    return true;
}
