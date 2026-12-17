/* The real compositor with a controlled clock and a fake page flip. */
#include <assert.h>
#include <stdio.h>
#include <string.h>

#include "remote/remote_fb.h"
#include "remote/remote_transition.h"
#include "remote/remote_ui.h"

enum { PIXELS = FB_WIDTH * FB_HEIGHT, TOP = 35 * FB_WIDTH };
static uint16_t a[PIXELS], b[PIXELS], out[PIXELS], other[PIXELS], shown[PIXELS];
static uint64_t now = 1000;
static int presents;
static bool can_flip = true, fail_next;

uint64_t __wrap_get_monotonic_ms(void) { return now; }
bool __wrap_fb_can_animate(void) { return can_flip; }

bool __wrap_fb_present(const uint16_t *frame, bool pace) {
    assert(g_screen_on && g_fb_mem);
    assert(pace == can_flip);
    memcpy(shown, frame, FB_SIZE);
    presents++;
    if (fail_next) {
        fail_next = false;
        can_flip = false;
    }
    return can_flip;
}

static void compositor(void) {
    for (int i = 0; i < PIXELS; i++) {
        a[i] = (uint16_t)(i * 7);
        b[i] = (uint16_t)(i * 19);
    }
    for (int t = TRANSITION_PUSH; t <= TRANSITION_LOWER; t++) {
        int previous = 0;
        for (int ms = 0; ms <= 240; ms++) {
            int p = transition_progress(t, ms);
            assert(p >= previous && p <= 256);
            previous = p;
        }
        assert(previous == 256 && transition_progress(t, 0) == 0);
        transition_compose(t, a, b, out, -1);
        assert(!memcmp(out, b, 2 * TOP) && !memcmp(out + TOP, a + TOP, FB_SIZE - 2 * TOP));
        transition_compose(t, a, b, out, 257);
        assert(!memcmp(out, b, FB_SIZE));
    }
    for (int p = 0; p <= 256; p++) {
        transition_compose(TRANSITION_PUSH, a, b, out, p);
        transition_compose(TRANSITION_POP, b, a, other, 256 - p);
        assert(!memcmp(out + TOP, other + TOP, FB_SIZE - 2 * TOP));
        transition_compose(TRANSITION_RISE, a, b, out, p);
        transition_compose(TRANSITION_LOWER, b, a, other, 256 - p);
        assert(!memcmp(out + TOP, other + TOP, FB_SIZE - 2 * TOP));
        assert(!memcmp(out, b, 2 * TOP));
    }
    transition_compose(TRANSITION_RISE, a, b, out, 128);
    assert(out[177 * FB_WIDTH + 3] == b[TOP + 3]);
    assert(out[TOP + 8] == a[TOP + 28 * FB_WIDTH + 8]);
}

static void paint(transition_t want, const uint16_t *target) {
    transition_t t = transition_prepare(screen_place());
    assert(t == want);
    memcpy(g_backbuffer, target, FB_SIZE);
    if (t != TRANSITION_NONE) transition_play(t);
}

static void playback(void) {
    g_key_hint_pending = false;
    g_screen_dirty = false;
    g_fb_mem = shown;
    g_fb_size = FB_SIZE;
    g_screen_on = true;
    g_current_view = VIEW_ACTIVITIES;
    transition_reset();
    paint(TRANSITION_NONE, a);
    g_current_view = VIEW_DEVICES;
    paint(TRANSITION_PUSH, b);
    assert(presents == 1 && transition_active() && memcmp(shown, b, FB_SIZE));
    now += 28;
    transition_tick();
    assert(presents == 2 && transition_active());

    /* Interrupt from the pixels on the LCD, without skipping ahead to b. */
    memcpy(other, shown, FB_SIZE);
    g_current_view = VIEW_ACTIVITIES;
    paint(TRANSITION_POP, a);
    transition_compose(TRANSITION_POP, other, a, out, transition_progress(TRANSITION_POP, 12));
    assert(!memcmp(out, shown, FB_SIZE));
    now += 110;
    paint(TRANSITION_POP, a); /* clock repaint does not restart the slide */
    now += 90;
    transition_tick();
    assert(!transition_active() && !memcmp(shown, a, FB_SIZE));
    int done = presents;
    transition_tick();
    assert(presents == done);

    g_current_view = VIEW_DEVICE_BROWSER;
    transition_hint_forward();
    paint(TRANSITION_PUSH, b);
    g_touch_is_down = true;
    paint(TRANSITION_NONE, b);
    assert(!transition_active());
    g_touch_is_down = false;
    g_current_view = VIEW_DEVICES;
    transition_hint_back();
    paint(TRANSITION_POP, a);
    g_is_syncing_config = true;
    paint(TRANSITION_NONE, b);
    assert(!transition_active());
    g_is_syncing_config = false;
    paint(TRANSITION_NONE, a);

    g_current_view = VIEW_GESTURES;
    paint(TRANSITION_RISE, b);
    g_current_view = VIEW_DEVICES;
    transition_hint_back();
    paint(TRANSITION_LOWER, a);
    g_menu_open = true;
    paint(TRANSITION_FADE, b);
    done = presents;
    transition_reset();
    g_screen_on = false;
    transition_tick();
    assert(!transition_active() && presents == done);
    g_menu_open = false;
    g_screen_on = true;
    paint(TRANSITION_NONE, a); /* wake with the complete destination */
    g_current_view = VIEW_SETTINGS;
    fail_next = true;
    paint(TRANSITION_FADE, b);
    assert(!transition_active() && !memcmp(shown, b, FB_SIZE));
    g_current_view = VIEW_ACTIVITIES;
    paint(TRANSITION_NONE, a); /* single-page LCD */
}

static void presses(void) {
    g_touch_enabled = true;
    g_physical_nav_enabled = false;
    assert(!ui_key_focus());
    g_touch_is_down = true;
    g_touch_down_x = 12;
    g_touch_down_y = 38;
    assert(!ui_pressed(12, 38, 100, 48)); /* no SYN yet */
    ui_press_begin();
    assert(ui_pressed(12, 38, 100, 48) && !ui_pressed(12, 86, 100, 48));
    g_current_view = VIEW_DEVICE_BROWSER;
    assert(!ui_pressed(12, 38, 100, 48));
    g_current_view = VIEW_ACTIVITIES;
    ui_press_cancel();
    assert(!ui_pressed(12, 38, 100, 48));
    g_touch_enabled = false;
    assert(ui_key_focus());
}

int main(void) {
    compositor();
    playback();
    presses();
    puts("[+] Remote motion: reversible slides, pad, interrupt, repaint, wake, pan failure, presses");
    return 0;
}
