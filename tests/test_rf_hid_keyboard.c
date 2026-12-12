/* Synthetic only. No Hub, listener, raw report dump or typed string. */
#include <assert.h>
#include <string.h>
#include "rf_hid_keyboard.h"

int main(void) {
    uint8_t p[11] = {0x20, 0x21, 0x01, 0, 0x52};
    assert(rf_keyboard_control(p, 4) == 0);
    assert(rf_keyboard_control(p, 5) == 0x52);
    p[4] = 0;
    assert(rf_keyboard_control(p, 5) == 0);
    p[5] = 0x52;
    assert(rf_keyboard_control(p, 8) == 0x52);
    p[5] = 0x28;
    assert(rf_keyboard_control(p, sizeof(p)) == 0x28);
    p[5] = 0x1e;
    assert(rf_keyboard_control(p, sizeof(p)) == 0x1e);
    p[3] = 2;
    assert(rf_keyboard_control(p, sizeof(p)) == 0);
    p[3] = 0;
    p[10] = 0x52;
    assert(rf_keyboard_control(p, sizeof(p)) == 0);
    p[10] = 0;
    for (uint8_t i = 4; i <= 0x1d; ++i) {
        p[5] = i;
        assert(rf_keyboard_control(p, sizeof(p)) == 0);
        assert(!rf_keyboard_extra_name(i));
    }
    p[5] = 0x2c;
    assert(!rf_keyboard_control(p, sizeof(p)));
    p[5] = 0x46;
    assert(!rf_keyboard_control(p, sizeof(p))); /* not Companion Back */
    p[5] = 0xe9;
    assert(!rf_keyboard_control(p, sizeof(p))); /* no consumer collision */
    p[5] = 0x29;
    assert(!strcmp(rf_keyboard_extra_name(rf_keyboard_control(p, sizeof(p))), "Escape"));
    p[2] = 0x03;
    assert(!rf_keyboard_control(p, sizeof(p)));
    return 0;
}
