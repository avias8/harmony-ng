#ifndef HARMONY_BT_CLASSIC_KBD_DESC_H
#define HARMONY_BT_CLASSIC_KBD_DESC_H

/* Pure-C HID Report Descriptor parser for Classic Bluetooth keyboards (no BTstack dependency).
 * Extracts Consumer Control (usage page 0x0C) and System Control (usage page 0x01, 0x81/0x82 ->
 * Consumer 0x0030) input fields per Report ID, supporting both Variable bitfields (common on
 * Hangshi/Broadcom/Arteck iPad keyboards, e.g. A1 02 xx yy zz) and Array fields (16-bit LE usage
 * IDs, e.g. A1 02 23 02). */

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <string.h>

#define CKBD_MAX_FIELDS    64
#define CKBD_MAX_USAGES    64
#define CKBD_MAX_REP_IDS   8
#define CKBD_STATE_STACK   4

typedef struct {
    uint8_t report_id;
    uint16_t bit_offset;   /* offset in bits after the report_id byte */
    uint16_t bit_size;     /* size of one value in bits */
    uint8_t is_array;      /* 1 = array (value is usage), 0 = variable (1 bit per usage) */
    uint8_t is_system;     /* 1 = System Control page (0x01, 0x81/0x82 -> 0x0030) */
    uint16_t usage;        /* for variable fields: Consumer/System usage ID */
    uint32_t usage_min;    /* for array fields: optional Usage Minimum */
    uint32_t usage_max;    /* for array fields: optional Usage Maximum */
} ckbd_hid_field_t;

typedef struct {
    uint8_t report_id;
    uint16_t bit_pos;
} ckbd_rep_pos_t;

typedef struct {
    ckbd_hid_field_t fields[CKBD_MAX_FIELDS];
    int nfields;
    uint8_t known_ids[CKBD_MAX_REP_IDS];
    int nids;
} ckbd_hid_map_t;

typedef struct {
    uint16_t usage_page;
    uint16_t report_size;
    uint16_t report_count;
    uint8_t report_id;
} ckbd_global_state_t;

static inline uint32_t ckbd_read_le(const uint8_t *p, uint8_t n) {
    uint32_t v = 0;
    for (uint8_t i = 0; i < n; i++) v |= ((uint32_t)p[i]) << (8u * i);
    return v;
}

static inline uint16_t ckbd_get_rep_pos(const ckbd_rep_pos_t *pos, int npos, uint8_t rid) {
    for (int i = 0; i < npos; i++) {
        if (pos[i].report_id == rid) return pos[i].bit_pos;
    }
    return 0;
}

static inline void ckbd_set_rep_pos(ckbd_rep_pos_t *pos, int *npos, uint8_t rid, uint16_t bits) {
    for (int i = 0; i < *npos; i++) {
        if (pos[i].report_id == rid) { pos[i].bit_pos = bits; return; }
    }
    if (*npos < CKBD_MAX_REP_IDS) {
        pos[*npos].report_id = rid;
        pos[*npos].bit_pos = bits;
        (*npos)++;
    }
}

static inline void ckbd_add_known_id(ckbd_hid_map_t *m, uint8_t rid) {
    for (int i = 0; i < m->nids; i++) {
        if (m->known_ids[i] == rid) return;
    }
    if (m->nids < CKBD_MAX_REP_IDS) m->known_ids[m->nids++] = rid;
}

static inline uint16_t ckbd_map_usage(uint16_t page, uint32_t raw_usage, uint8_t *is_sys) {
    uint16_t u_page = page;
    uint16_t u_id = (uint16_t)(raw_usage & 0xFFFFu);
    if (raw_usage > 0xFFFFu) u_page = (uint16_t)(raw_usage >> 16);
    if (u_page == 0x0Cu) {
        if (is_sys) *is_sys = 0;
        return u_id;
    }
    if (u_page == 0x01u && (u_id == 0x81u || u_id == 0x82u)) {
        if (is_sys) *is_sys = 1;
        return 0x0030u; /* System Power Down / Sleep -> Consumer Power */
    }
    return 0;
}

static inline void ckbd_hid_map_parse(ckbd_hid_map_t *m, const uint8_t *desc, size_t len) {
    memset(m, 0, sizeof(*m));
    if (!desc || len == 0) return;

    ckbd_global_state_t g = {0};
    ckbd_global_state_t stack[CKBD_STATE_STACK];
    int sp = 0;

    ckbd_rep_pos_t pos[CKBD_MAX_REP_IDS];
    int npos = 0;

    uint32_t usages[CKBD_MAX_USAGES];
    int nusages = 0;
    uint32_t usage_min = 0, usage_max = 0;
    bool has_range = false;
    bool in_consumer_or_sys = false;
    uint16_t col_page = 0;
    uint16_t col_usage = 0;
    int col_depth = 0;
    int app_depth = -1;

    size_t i = 0;
    while (i < len) {
        uint8_t prefix = desc[i++];
        if (prefix == 0xFEu) {
            /* Long item: skip data_size + tag + data */
            if (i + 2 > len) break;
            uint8_t dlen = desc[i];
            i += 2 + dlen;
            continue;
        }
        uint8_t size_code = prefix & 0x03u;
        uint8_t dlen = (size_code == 3u) ? 4u : size_code;
        if (i + dlen > len) break;
        uint8_t type = (prefix >> 2) & 0x03u;
        uint8_t tag = (prefix >> 4) & 0x0Fu;
        uint32_t val = ckbd_read_le(desc + i, dlen);
        i += dlen;

        if (type == 1u) { /* Global */
            switch (tag) {
                case 0x0: g.usage_page = (uint16_t)val; break;
                case 0x7: g.report_size = (uint16_t)val; break;
                case 0x8: g.report_id = (uint8_t)val; break;
                case 0x9: g.report_count = (uint16_t)val; break;
                case 0xA:
                    if (sp < CKBD_STATE_STACK) stack[sp++] = g;
                    break;
                case 0xB:
                    if (sp > 0) g = stack[--sp];
                    break;
                default: break;
            }
        } else if (type == 2u) { /* Local */
            switch (tag) {
                case 0x0:
                    if (nusages < CKBD_MAX_USAGES) usages[nusages++] = val;
                    break;
                case 0x1:
                    usage_min = val;
                    has_range = true;
                    break;
                case 0x2:
                    usage_max = val;
                    has_range = true;
                    break;
                default: break;
            }
        } else if (type == 0u) { /* Main */
            if (tag == 0xA) { /* Collection */
                if (val == 0x01 && app_depth < 0) {
                    app_depth = col_depth;
                    col_page = g.usage_page;
                    col_usage = (nusages > 0) ? (uint16_t)(usages[0] & 0xFFFFu) : 0;
                    in_consumer_or_sys = (col_page == 0x0Cu && col_usage == 0x01u) ||
                                         (col_page == 0x01u && col_usage == 0x80u);
                }
                col_depth++;
            } else if (tag == 0xC) { /* End Collection */
                if (col_depth > 0) col_depth--;
                if (col_depth == app_depth) {
                    app_depth = -1;
                    in_consumer_or_sys = false;
                }
            } else if (tag == 0x8) { /* Input */
                uint16_t bit_off = ckbd_get_rep_pos(pos, npos, g.report_id);
                uint32_t total_bits = (uint32_t)g.report_size * (uint32_t)g.report_count;
                bool is_const = (val & 0x01u) != 0;
                bool is_var = (val & 0x02u) != 0;
                bool page_ok = (g.usage_page == 0x0Cu) ||
                               (g.usage_page == 0x01u && in_consumer_or_sys);

                if (!is_const && page_ok && g.report_size > 0 && g.report_count > 0) {
                    if (is_var) {
                        for (uint16_t idx = 0; idx < g.report_count; idx++) {
                            uint32_t raw_u = 0;
                            bool have_u = false;
                            if (has_range && usage_min + idx <= usage_max) {
                                raw_u = usage_min + idx;
                                have_u = true;
                            } else if (idx < nusages) {
                                raw_u = usages[idx];
                                have_u = true;
                            }
                            if (!have_u) continue;
                            uint8_t is_sys = 0;
                            uint16_t mapped = ckbd_map_usage(g.usage_page, raw_u, &is_sys);
                            if (mapped != 0 && m->nfields < CKBD_MAX_FIELDS) {
                                ckbd_hid_field_t *f = &m->fields[m->nfields++];
                                f->report_id = g.report_id;
                                f->bit_offset = (uint16_t)(bit_off + idx * g.report_size);
                                f->bit_size = g.report_size;
                                f->is_array = 0;
                                f->is_system = is_sys;
                                f->usage = mapped;
                                f->usage_min = 0;
                                f->usage_max = 0;
                                ckbd_add_known_id(m, g.report_id);
                            }
                        }
                    } else if (g.usage_page == 0x0Cu && g.report_size <= 16) {
                        /* Array input: each slot holds a Consumer usage ID directly */
                        for (uint16_t idx = 0; idx < g.report_count; idx++) {
                            if (m->nfields < CKBD_MAX_FIELDS) {
                                ckbd_hid_field_t *f = &m->fields[m->nfields++];
                                f->report_id = g.report_id;
                                f->bit_offset = (uint16_t)(bit_off + idx * g.report_size);
                                f->bit_size = g.report_size;
                                f->is_array = 1;
                                f->is_system = 0;
                                f->usage = 0;
                                f->usage_min = has_range ? usage_min : 0;
                                f->usage_max = has_range ? usage_max : 0xFFFFu;
                                ckbd_add_known_id(m, g.report_id);
                            }
                        }
                    }
                }
                if (bit_off + total_bits <= 0xFFFFu) {
                    ckbd_set_rep_pos(pos, &npos, g.report_id, (uint16_t)(bit_off + total_bits));
                }
            }
            /* Main item resets local state */
            nusages = 0;
            usage_min = 0;
            usage_max = 0;
            has_range = false;
        }
    }
}

static inline uint32_t ckbd_read_bits(const uint8_t *data, uint16_t len,
                                      uint16_t bit_off, uint16_t bit_size) {
    if (bit_size == 0 || bit_size > 16) return 0;
    uint32_t val = 0;
    for (uint16_t b = 0; b < bit_size; b++) {
        uint16_t bit = (uint16_t)(bit_off + b);
        uint16_t byte_idx = (uint16_t)(bit / 8u);
        if (byte_idx >= len) break;
        if ((data[byte_idx] >> (bit % 8u)) & 1u) val |= (1u << b);
    }
    return val;
}

/* report starts at Report ID (packet + 1, size - 1).
 * Returns true if report[0] is a known Consumer/System report ID (setting *usage_out to the first
 * active 16-bit Consumer usage, or 0 on release). */
static inline bool ckbd_hid_map_decode(const ckbd_hid_map_t *m, const uint8_t *report,
                                       uint16_t len, uint16_t *usage_out) {
    if (usage_out) *usage_out = 0;
    if (!m || !report || len < 2) return false;
    uint8_t rid = report[0];
    bool known = false;
    for (int i = 0; i < m->nids; i++) {
        if (m->known_ids[i] == rid) { known = true; break; }
    }
    if (!known) return false;

    const uint8_t *data = report + 1;
    uint16_t dlen = (uint16_t)(len - 1);
    uint16_t found = 0;
    for (int i = 0; i < m->nfields; i++) {
        const ckbd_hid_field_t *f = &m->fields[i];
        if (f->report_id != rid) continue;
        uint32_t v = ckbd_read_bits(data, dlen, f->bit_offset, f->bit_size);
        if (v == 0) continue;
        if (f->is_array) {
            if (v <= 0xFFFFu && v >= f->usage_min && v <= f->usage_max) {
                found = (uint16_t)v;
                break;
            }
        } else {
            found = f->usage;
            break;
        }
    }
    if (usage_out) *usage_out = found;
    return true;
}

#endif /* HARMONY_BT_CLASSIC_KBD_DESC_H */
