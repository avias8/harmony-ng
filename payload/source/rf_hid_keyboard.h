#ifndef HARMONY_RF_HID_KEYBOARD_H
#define HARMONY_RF_HID_KEYBOARD_H

#include <stddef.h>
#include <stdint.h>

/* eQuad keyboard page only. The historical Companion handler uses byte 4.
 * The reserved-byte form in HARMONY_RF_PROTOCOL.md and test_rf_frame_fields
 * starts at byte 5. The remote dispatch queue supports one key per slot.
 * Never interpret a chord, a modifier or an arbitrary character as a command.
 * Zero also releases a previously held control. */
static inline uint8_t rf_keyboard_control(const uint8_t *pkt, size_t len) {
    if (len < 5 || pkt[2] != 0x01 || pkt[3] != 0) return 0;
    size_t first = pkt[4] ? 4 : 5;
    if (first >= len) return 0;
    for (size_t i = first + 1; i < len && i < first + 6; ++i) {
        if (pkt[i]) return 0;
    }
    uint8_t usage = pkt[first];
    if (usage >= 0x1E && usage <= 0x27) return usage; /* number row */
    switch (usage) {
        case 0x28: case 0x29: case 0x2A: case 0x2B: /* Enter, Esc, Backspace, Tab */
        /* 0x46 is Print Screen on a keyboard. Only legacy remotes use it for Back. */
        case 0x49: case 0x4A: case 0x4B: case 0x4C: case 0x4D: case 0x4E:
        case 0x4F: case 0x50: case 0x51: case 0x52: /* arrows */
        case 0x56: case 0x58: case 0x65: case 0x76: /* existing controls and Menu */
            return usage;
        default: return 0;
    }
}

/* Extra keyboard usages, separate from the consumer page and touchscreen
 * button table. Names are controls, never text or per-letter events. */
static inline const char *rf_keyboard_extra_name(uint8_t usage) {
    switch (usage) {
        case 0x29: return "Escape";
        case 0x2A: return "Backspace";
        case 0x2B: return "Tab";
        case 0x49: return "Insert";
        case 0x4A: return "Home";
        case 0x4C: return "Delete";
        case 0x4D: return "End";
        case 0x76: return "Menu";
        default: return NULL;
    }
}

#endif
