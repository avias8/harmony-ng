/* Nintendo Switch Pro Controller (profile "switch"):
 * Classic BT HID descriptor, input report 0x30 builder, and output report 0x01
 * subcommand responder. Clean-room C99, endian-independent (MIPS32 / ARM / x86_64). */
#include "bt_switch.h"

#include <string.h>
#include <strings.h>

/* Authentic Switch Pro Controller HID report descriptor (203 bytes) */
const uint8_t switch_pro_descriptor[] = {
    0x05, 0x01, 0x15, 0x00, 0x09, 0x04, 0xa1, 0x01, 0x85, 0x30, 0x05, 0x01,
    0x05, 0x09, 0x19, 0x01, 0x29, 0x0a, 0x15, 0x00, 0x25, 0x01, 0x75, 0x01,
    0x95, 0x0a, 0x55, 0x00, 0x65, 0x00, 0x81, 0x02, 0x05, 0x09, 0x19, 0x0b,
    0x29, 0x0e, 0x15, 0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x04, 0x81, 0x02,
    0x75, 0x01, 0x95, 0x02, 0x81, 0x03, 0x0b, 0x01, 0x00, 0x01, 0x00, 0xa1,
    0x00, 0x0b, 0x30, 0x00, 0x01, 0x00, 0x0b, 0x31, 0x00, 0x01, 0x00, 0x0b,
    0x32, 0x00, 0x01, 0x00, 0x0b, 0x35, 0x00, 0x01, 0x00, 0x15, 0x00, 0x27,
    0xff, 0xff, 0x00, 0x00, 0x75, 0x10, 0x95, 0x04, 0x81, 0x02, 0xc0, 0x0b,
    0x39, 0x00, 0x01, 0x00, 0x15, 0x00, 0x25, 0x07, 0x35, 0x00, 0x46, 0x3b,
    0x01, 0x65, 0x14, 0x75, 0x04, 0x95, 0x01, 0x81, 0x02, 0x05, 0x09, 0x19,
    0x0f, 0x29, 0x12, 0x15, 0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x04, 0x81,
    0x02, 0x75, 0x08, 0x95, 0x34, 0x81, 0x03, 0x06, 0x00, 0xff, 0x85, 0x21,
    0x09, 0x01, 0x75, 0x08, 0x95, 0x3f, 0x81, 0x03, 0x85, 0x81, 0x09, 0x02,
    0x75, 0x08, 0x95, 0x3f, 0x81, 0x03, 0x85, 0x01, 0x09, 0x03, 0x75, 0x08,
    0x95, 0x3f, 0x91, 0x83, 0x85, 0x10, 0x09, 0x04, 0x75, 0x08, 0x95, 0x3f,
    0x91, 0x83, 0x85, 0x80, 0x09, 0x05, 0x75, 0x08, 0x95, 0x3f, 0x91, 0x83,
    0x85, 0x82, 0x09, 0x06, 0x75, 0x08, 0x95, 0x3f, 0x91, 0x83, 0xc0
};
const size_t switch_pro_descriptor_len = sizeof(switch_pro_descriptor);

static const switch_key_t s_switch_keys[] = {
    /* Right / upper byte */
    { "Y",       SWITCH_BTN_RIGHT,  0x01 },
    { "X",       SWITCH_BTN_RIGHT,  0x02 },
    { "B",       SWITCH_BTN_RIGHT,  0x04 },
    { "A",       SWITCH_BTN_RIGHT,  0x08 },
    { "RSR",     SWITCH_BTN_RIGHT,  0x10 },
    { "RSL",     SWITCH_BTN_RIGHT,  0x20 },
    { "R",       SWITCH_BTN_RIGHT,  0x40 },
    { "ZR",      SWITCH_BTN_RIGHT,  0x80 },
    /* Shared byte */
    { "Minus",   SWITCH_BTN_SHARED, 0x01 },
    { "Plus",    SWITCH_BTN_SHARED, 0x02 },
    { "RStick",  SWITCH_BTN_SHARED, 0x04 },
    { "LStick",  SWITCH_BTN_SHARED, 0x08 },
    { "Home",    SWITCH_BTN_SHARED, 0x10 },
    { "Capture", SWITCH_BTN_SHARED, 0x20 },
    /* Left / lower byte */
    { "Down",    SWITCH_BTN_LEFT,   0x01 },
    { "Up",      SWITCH_BTN_LEFT,   0x02 },
    { "Right",   SWITCH_BTN_LEFT,   0x04 },
    { "Left",    SWITCH_BTN_LEFT,   0x08 },
    { "LSR",     SWITCH_BTN_LEFT,   0x10 },
    { "LSL",     SWITCH_BTN_LEFT,   0x20 },
    { "L",       SWITCH_BTN_LEFT,   0x40 },
    { "ZL",      SWITCH_BTN_LEFT,   0x80 },
};
#define NSWKEYS (sizeof(s_switch_keys) / sizeof(s_switch_keys[0]))

static const struct { const char *alias; const char *name; } s_switch_aliases[] = {
    { "Select",         "A" },
    { "Enter",          "A" },
    { "OK",             "A" },
    { "Cross",          "A" },
    { "Back",           "B" },
    { "Return",         "B" },
    { "Exit",           "B" },
    { "DirectionUp",    "Up" },
    { "DirectionDown",  "Down" },
    { "DirectionLeft",  "Left" },
    { "DirectionRight", "Right" },
    { "Menu",           "Home" },
    { "Guide",          "Home" },
    { "Options",        "Plus" },
    { "Start",          "Plus" },
    { "Info",           "Minus" },
    { "Screenshot",     "Capture" },
    { "L1",             "L" },
    { "R1",             "R" },
    { "L2",             "ZL" },
    { "R2",             "ZR" },
    { "L3",             "LStick" },
    { "R3",             "RStick" },
    { "ChannelUp",      "R" },
    { "ChannelDown",    "L" },
    { "SkipForward",    "R" },
    { "SkipBack",       "L" },
    { "Next",           "R" },
    { "Previous",       "L" },
};

static const switch_key_t *switch_find(const char *name) {
    for (size_t i = 0; i < NSWKEYS; i++) {
        if (strcasecmp(s_switch_keys[i].name, name) == 0) return &s_switch_keys[i];
    }
    return NULL;
}

const switch_key_t *switch_key_by_name(const char *name) {
    if (!name || !name[0]) return NULL;
    const switch_key_t *k = switch_find(name);
    if (k) return k;
    for (size_t i = 0; i < sizeof(s_switch_aliases) / sizeof(s_switch_aliases[0]); i++) {
        if (strcasecmp(s_switch_aliases[i].alias, name) == 0) return switch_find(s_switch_aliases[i].name);
    }
    return NULL;
}

const switch_key_t *switch_key_from_keyboard(uint8_t usage) {
    switch (usage) {
        case 0x28: return switch_find("A");       /* Enter */
        case 0x29: return switch_find("B");       /* Escape */
        case 0x2a: return switch_find("B");       /* Backspace */
        case 0x2b: return switch_find("Plus");    /* Tab */
        case 0x2c: return switch_find("A");       /* Space */
        case 0x4a: return switch_find("Home");    /* Home */
        case 0x4b: return switch_find("R");       /* Page Up */
        case 0x4e: return switch_find("L");       /* Page Down */
        case 0x4f: return switch_find("Right");
        case 0x50: return switch_find("Left");
        case 0x51: return switch_find("Down");
        case 0x52: return switch_find("Up");
        case 0x65: return switch_find("Plus");    /* Application */
        case 0x76: return switch_find("Home");    /* Menu */
        default: return NULL;
    }
}

const switch_key_t *switch_key_from_consumer(uint16_t usage) {
    switch (usage) {
        case 0x0040: return switch_find("Home");    /* Menu */
        case 0x0041: return switch_find("A");       /* Menu Pick */
        case 0x0042: return switch_find("Up");
        case 0x0043: return switch_find("Down");
        case 0x0044: return switch_find("Left");
        case 0x0045: return switch_find("Right");
        case 0x0046: return switch_find("B");       /* Menu Escape */
        case 0x008d: return switch_find("Plus");    /* Guide */
        case 0x00b0: return switch_find("A");       /* Play */
        case 0x00b1: return switch_find("B");       /* Pause */
        case 0x00b5: return switch_find("R");       /* Next */
        case 0x00b6: return switch_find("L");       /* Prev */
        case 0x00cd: return switch_find("A");       /* Play/Pause */
        case 0x01bd: return switch_find("Minus");   /* Info */
        case 0x0223: return switch_find("Home");    /* AC Home */
        case 0x0224: return switch_find("B");       /* AC Back */
        default: return NULL;
    }
}

/* Neutral 12-bit stick axes: X = 0x800, Y = 0x800 -> [0x00, 0x08, 0x80] */
static void write_neutral_sticks(uint8_t out[SWITCH_REPORT_LEN]) {
    out[7]  = 0x00;
    out[8]  = 0x08;
    out[9]  = 0x80;
    out[10] = 0x00;
    out[11] = 0x08;
    out[12] = 0x80;
}

static void fill_header(switch_state_t *st, uint8_t report_id, uint8_t out[SWITCH_REPORT_LEN]) {
    memset(out, 0, SWITCH_REPORT_LEN);
    out[0] = 0xa1;
    out[1] = report_id;
    out[2] = st->timer++;
    out[3] = 0x90; /* battery level full (0x80 + 0x10) | Pro Controller connection info (0x00) */
    out[4] = st->buttons[0];
    out[5] = st->buttons[1];
    out[6] = st->buttons[2];
    write_neutral_sticks(out);
    out[13] = 0x00; /* vibrator */
}

void switch_state_init(switch_state_t *st, const uint8_t local_addr[6]) {
    if (!st) return;
    memset(st, 0, sizeof(*st));
    st->report_mode = 0x30;
    if (local_addr) memcpy(st->local_addr, local_addr, 6);
}

void switch_state_set_key(switch_state_t *st, const switch_key_t *key, bool down) {
    if (!st) return;
    if (!key) {
        memset(st->buttons, 0, sizeof(st->buttons));
        return;
    }
    if (key->byte >= 3) return;
    if (down) st->buttons[key->byte] |= key->mask;
    else st->buttons[key->byte] &= (uint8_t)~key->mask;
}

void switch_build_report_30(switch_state_t *st, uint8_t out[SWITCH_REPORT_LEN]) {
    fill_header(st, 0x30, out);
    if (st->imu_enabled) {
        /* Resting 1g gravity along Z, zero gyro */
        static const uint8_t rest_imu[36] = {
            0x75, 0xfd, 0xfd, 0xff, 0x09, 0x10, 0x21, 0x00, 0xd5, 0xff, 0xe0, 0xff,
            0x72, 0xfd, 0xf9, 0xff, 0x0a, 0x10, 0x22, 0x00, 0xd5, 0xff, 0xe0, 0xff,
            0x76, 0xfd, 0xfc, 0xff, 0x09, 0x10, 0x23, 0x00, 0xd5, 0xff, 0xe0, 0xff,
        };
        memcpy(out + 14, rest_imu, sizeof(rest_imu));
    }
}

/* Factory SPI flash values for a standard Nintendo Switch Pro Controller */
static uint8_t spi_byte(uint32_t addr) {
    /* 0x6020..0x6037: 6-axis sensor calibration (zero offsets, default sensitivity) */
    static const uint8_t imu_cal[24] = {
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x00, 0x40, 0x00, 0x40, 0x00, 0x40,
        0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x3b, 0x34, 0x3b, 0x34, 0x3b, 0x34,
    };
    /* 0x603D..0x604E: factory left & right stick calibration (neutral 2048) */
    static const uint8_t stick_cal[18] = {
        0xba, 0xf5, 0x62, 0x6f, 0xc8, 0x77, 0xed, 0x95, 0x5b, /* L stick */
        0x16, 0xd8, 0x7d, 0xf2, 0xb5, 0x5f, 0x86, 0x65, 0x5e, /* R stick */
    };
    /* 0x6050..0x605B: Pro Controller colors (charcoal body, dark buttons, grey grips) */
    static const uint8_t colors[12] = {
        0x32, 0x32, 0x32, /* body */
        0xe6, 0xe6, 0xe6, /* buttons */
        0x32, 0x32, 0x32, /* left grip */
        0x32, 0x32, 0x32, /* right grip */
    };
    /* 0x6080..0x6085: 6-axis horizontal offsets */
    static const uint8_t six_axis[6] = { 0x50, 0xfd, 0x00, 0x00, 0xc6, 0x0f };
    /* 0x6086..0x6097 & 0x6098..0x60A9: stick parameters (15% Pro Controller deadzone) */
    static const uint8_t stick_params[18] = {
        0x0f, 0x30, 0x61, 0x96, 0x30, 0xf3, 0xd4, 0x14, 0x54,
        0x41, 0x15, 0x54, 0xc7, 0x79, 0x9c, 0x33, 0x36, 0x63,
    };

    if (addr >= 0x6020 && addr < 0x6020 + sizeof(imu_cal)) return imu_cal[addr - 0x6020];
    if (addr >= 0x603d && addr < 0x603d + sizeof(stick_cal)) return stick_cal[addr - 0x603d];
    if (addr >= 0x6050 && addr < 0x6050 + sizeof(colors)) return colors[addr - 0x6050];
    if (addr >= 0x6080 && addr < 0x6080 + sizeof(six_axis)) return six_axis[addr - 0x6080];
    if (addr >= 0x6086 && addr < 0x6086 + sizeof(stick_params)) return stick_params[addr - 0x6086];
    if (addr >= 0x6098 && addr < 0x6098 + sizeof(stick_params)) return stick_params[addr - 0x6098];
    /* 0x6000 serial, 0x8010 user calibration, everything else: 0xFF (unprogrammed) */
    return 0xff;
}

bool switch_handle_output(switch_state_t *st, const uint8_t *pkt, size_t len,
                          uint8_t reply_out[SWITCH_REPORT_LEN]) {
    if (!st || !pkt || !reply_out || len < 2 || pkt[0] != 0xa2) return false;
    uint8_t report_id = pkt[1];
    /* 0x10 is rumble-only; 0x01 carries timer (byte 2) + rumble (bytes 3..10) + subcommand (byte 11) + args (12..) */
    if (report_id != 0x01 || len < 12) return false;

    uint8_t subcmd = pkt[11];
    const uint8_t *args = pkt + 12;
    size_t args_len = len - 12;

    fill_header(st, 0x21, reply_out);
    reply_out[14] = 0x80; /* default simple ACK */
    reply_out[15] = subcmd;

    switch (subcmd) {
        case 0x01: /* Bluetooth manual pairing */
            reply_out[14] = 0x81;
            reply_out[16] = 0x03; /* pairing step complete */
            break;

        case 0x02: /* Request device info */
            st->device_info_seen = true;
            reply_out[14] = 0x82;
            reply_out[16] = 0x03; /* firmware 3.8B */
            reply_out[17] = 0x8b;
            reply_out[18] = 0x03; /* Pro Controller */
            reply_out[19] = 0x02; /* unknown, always 2 */
            memcpy(reply_out + 20, st->local_addr, 6);
            reply_out[26] = 0x01; /* unknown, always 1 */
            reply_out[27] = 0x01; /* use SPI colors */
            break;

        case 0x03: /* Set input report mode */
            if (args_len >= 1) st->report_mode = args[0];
            reply_out[14] = 0x80;
            break;

        case 0x04: /* Trigger buttons elapsed time */
            reply_out[14] = 0x83;
            /* bytes 16..29 left zeroed */
            break;

        case 0x08: /* Set shipment low power state */
            reply_out[14] = 0x80;
            break;

        case 0x10: { /* SPI flash read */
            if (args_len < 5) {
                reply_out[14] = 0x80;
                break;
            }
            uint32_t addr = (uint32_t)args[0] |
                            ((uint32_t)args[1] << 8) |
                            ((uint32_t)args[2] << 16) |
                            ((uint32_t)args[3] << 24);
            uint8_t rlen = args[4];
            if (rlen > 0x1d) rlen = 0x1d; /* fits inside bytes 21..49 */
            reply_out[14] = 0x90;
            reply_out[16] = args[0];
            reply_out[17] = args[1];
            reply_out[18] = args[2];
            reply_out[19] = args[3];
            reply_out[20] = rlen;
            for (uint8_t i = 0; i < rlen; i++) {
                reply_out[21 + i] = spi_byte(addr + i);
            }
            break;
        }

        case 0x11: /* SPI flash write (accept without storing) */
            reply_out[14] = 0x80;
            break;

        case 0x21: { /* Set NFC/IR MCU config (with CRC-8 poly 0x07 over bytes 16..48) */
            reply_out[14] = 0xa0;
            reply_out[16] = 0x01; /* MCU state reply */
            reply_out[20] = 0x01; /* FW major */
            reply_out[22] = 0x04; /* FW minor */
            reply_out[24] = 0x01; /* state: stand-by */
            uint8_t crc = 0;
            for (int i = 16; i < 49; i++) {
                crc ^= reply_out[i];
                for (int b = 0; b < 8; b++) {
                    crc = (crc & 0x80) ? (uint8_t)((crc << 1) ^ 0x07) : (uint8_t)(crc << 1);
                }
            }
            reply_out[49] = crc;
            break;
        }

        case 0x22: /* Set NFC/IR MCU state */
            reply_out[14] = 0x80;
            break;

        case 0x30: /* Set player lights */
            if (args_len >= 1) st->player_leds = args[0];
            reply_out[14] = 0x80;
            break;

        case 0x38: /* Set HOME light */
            reply_out[14] = 0x80;
            break;

        case 0x40: /* Enable IMU */
            if (args_len >= 1) st->imu_enabled = (args[0] != 0);
            reply_out[14] = 0x80;
            break;

        case 0x48: /* Enable vibration */
            if (args_len >= 1) st->rumble_enabled = (args[0] != 0);
            reply_out[14] = 0x80;
            break;

        case 0x50: /* Get regulated voltage */
            reply_out[14] = 0xd0;
            reply_out[16] = 0x00;
            reply_out[17] = 0x10; /* ~4.0V */
            break;

        default: /* Acknowledge unknown subcommands cleanly so handshake never stalls */
            reply_out[14] = 0x80;
            break;
    }

    return true;
}
