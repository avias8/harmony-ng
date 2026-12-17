/* The LCD gets one frame per call. The two snapshots are reused even if a
 * navigation key interrupts a slide. No animation work runs on an idle UI. */
#include "remote_transition.h"
#include "remote_fb.h"
#include "remote_present.h"
#include "remote_ui.h"
#include "remote_ui_scroll.h"
#include <pthread.h>

#include <string.h>

#define TRANSITION_TOP   35  /* preserve the status strip and its hairline */
#define SLIDE_MS         192
#define FADE_MS          136
#define PAD_MS           208
#define SHADOW           10

enum { SECTION_HOME = 0, SECTION_DEVICES, SECTION_SETTINGS, SECTION_OTHER };

static uint16_t s_from[FB_WIDTH * FB_HEIGHT];
static uint16_t s_to[FB_WIDTH * FB_HEIGHT];
static screen_place_t s_last;
static bool s_have_last = false;
static transition_t s_hint, s_motion;
static uint64_t s_start;
static uint32_t s_elapsed;

screen_place_t screen_place(void) {
    screen_place_t p = { .section = SECTION_OTHER, .id = (int)g_current_view, .menu = g_menu_open };
    p.overlay = g_is_switching_activity || g_is_syncing_config || g_is_ota_updating || ui_help_active() || ui_netpair_active() || ui_sleep_active() || ui_btpair_active() ||
                g_key_hint_pending || g_link_panel_open || ui_charging_page_active();
    switch (g_current_view) {
        case VIEW_ACTIVITIES: p.section = SECTION_HOME; p.depth = 0; break;
        case VIEW_DEVICES:    p.section = SECTION_HOME; p.depth = 1; break;
        case VIEW_NUMPAD:     p.section = SECTION_HOME; p.depth = 2; break;
        case VIEW_GESTURES:   p.section = SECTION_HOME; p.depth = 2; break;
        case VIEW_FAVORITES:  p.section = SECTION_HOME; p.depth = 3; break; /* after the number pad */
        case VIEW_DEVICE_BROWSER:
            p.section = SECTION_DEVICES;
            p.depth = g_browse_dev >= 0 ? 1 : 0;
            p.id = g_browse_dev;
            break;
        case VIEW_SETTINGS:
            p.section = SECTION_SETTINGS;
            p.id = (int)g_settings_subview;
            p.depth = g_settings_subview == SETTINGS_VIEW_CATEGORIES ? 0
                    : (g_settings_subview == SETTINGS_VIEW_THEME_SCHEDULE || g_settings_subview == SETTINGS_VIEW_REBOOT || g_settings_subview == SETTINGS_VIEW_FACTORY_RESET ||
                       g_settings_subview == SETTINGS_VIEW_SUSPEND) ? 2 : 1;
            break;
        case VIEW_PAIRING:    p.section = SECTION_SETTINGS; p.depth = 2; p.id = 100; break;
        default: break;
    }
    return p;
}

static bool same_page(screen_place_t a, screen_place_t b) {
    return a.section == b.section && a.depth == b.depth && a.id == b.id &&
           a.menu == b.menu && a.overlay == b.overlay;
}

transition_t transition_between(screen_place_t from, screen_place_t to) {
    if (from.overlay || to.overlay || same_page(from, to)) return TRANSITION_NONE;
    if (from.menu != to.menu) return TRANSITION_FADE;
    if (from.section == SECTION_HOME && to.section == SECTION_HOME) {
        if (to.id == VIEW_GESTURES) return TRANSITION_RISE;
        if (from.id == VIEW_GESTURES) return TRANSITION_LOWER;
    }
    if (from.section != to.section || from.depth == to.depth) return TRANSITION_FADE;
    return to.depth > from.depth ? TRANSITION_PUSH : TRANSITION_POP;
}

static void set_hint(transition_t hint) {
    pthread_mutex_lock(&g_render_mutex);
    s_hint = hint;
    pthread_mutex_unlock(&g_render_mutex);
}

void transition_hint_back(void) { set_hint(TRANSITION_POP); }
void transition_hint_forward(void) { set_hint(TRANSITION_PUSH); }

void transition_reset(void) {
    s_have_last = false;
    s_hint = s_motion = TRANSITION_NONE;
}

/* A small penumbra on the exposed page gives depth without shading a
 * full frame. Push and pop are exact spatial reversals of each other. */
static void slide(const uint16_t *base, const uint16_t *page, uint16_t *out, int progress) {
    int travel = (FB_WIDTH * progress + 128) >> 8;
    int edge = FB_WIDTH - travel;
    for (int y = TRANSITION_TOP; y < FB_HEIGHT; y++) {
        int off = y * FB_WIDTH;
        uint16_t *row = out + off;
        memcpy(row, base + off + travel / 3, edge * sizeof(*row));
        memcpy(row + edge, page + off, travel * sizeof(*row));
        if (travel)
            for (int d = 1; d <= SHADOW && d <= edge; d++)
                row[edge-d] = fb_mix(row[edge-d], 0, SHADOW + 1 - d);
    }
}

static void lift(const uint16_t *base, const uint16_t *pad, uint16_t *out, int progress) {
    int height = FB_HEIGHT - TRANSITION_TOP;
    int travel = (height * progress + 128) >> 8;
    int edge = height - travel;
    size_t stride = FB_WIDTH * sizeof(*out);
    memcpy(out, base + (travel / 5) * FB_WIDTH, edge * stride);
    memcpy(out + edge * FB_WIDTH, pad, travel * stride);
    if (travel)
        for (int d = 1; d <= SHADOW && d <= edge; d++) {
            uint16_t *row = out + (edge-d) * FB_WIDTH;
            for (int x = 0; x < FB_WIDTH; x++) row[x] = fb_mix(row[x], 0, SHADOW + 1 - d);
        }
}

void transition_compose(transition_t t, const uint16_t *from, const uint16_t *to, uint16_t *out, int progress) {
    const int top = FB_WIDTH * TRANSITION_TOP;
    if (progress >= 256 || t == TRANSITION_NONE) {
        memcpy(out, to, FB_SIZE);
        return;
    }
    memcpy(out, to, top * sizeof(*out));
    if (progress <= 0) {
        memcpy(out + top, from + top, FB_SIZE - top * sizeof(*out));
    } else if (t == TRANSITION_PUSH) {
        slide(from, to, out, progress);
    } else if (t == TRANSITION_POP) {
        slide(to, from, out, 256 - progress);
    } else if (t == TRANSITION_RISE) {
        lift(from + top, to + top, out + top, progress);
    } else if (t == TRANSITION_LOWER) {
        lift(to + top, from + top, out + top, 256 - progress);
    } else {
        unsigned a = (progress + 4) >> 3;
        for (int i = top; i < FB_WIDTH * FB_HEIGHT; i++) out[i] = fb_mix(from[i], to[i], a);
    }
}

/* Smoothstep for opacity. Translation starts with the swipe's momentum
 * and comes to rest with zero velocity. The ARMv5 has no hardware FPU. */
int transition_progress(transition_t t, uint32_t elapsed_ms) {
    unsigned duration = t == TRANSITION_FADE ? FADE_MS :
                         t == TRANSITION_RISE || t == TRANSITION_LOWER ? PAD_MS : SLIDE_MS;
    if (elapsed_ms >= duration || t == TRANSITION_NONE) return 256;
    int u = (int)(elapsed_ms * 256 / duration);
    if (t == TRANSITION_FADE) return (u * u * (768 - 2 * u) + 32768) >> 16;
    return u + ((u * u * (256 - u) + 32768) >> 16);
}

transition_t transition_prepare(screen_place_t place) {
    transition_t t = TRANSITION_NONE;
    bool same = s_have_last && same_page(s_last, place);
    if (s_have_last && !place.overlay && !g_touch_is_down && !ui_scroll_active() && fb_can_animate()) {
        if (same) {
            /* Battery, link, clock etc. can repaint the target during a slide. */
            t = s_motion;
        } else {
            t = transition_between(s_last, place);
            if (s_hint && (t == TRANSITION_FADE || t == TRANSITION_PUSH || t == TRANSITION_POP))
                t = s_hint;
            if (t != TRANSITION_NONE) memcpy(s_from, g_backbuffer, sizeof(s_from));
        }
    }
    if (!same || t == TRANSITION_NONE) s_motion = TRANSITION_NONE;
    s_hint = TRANSITION_NONE;
    s_last = place;
    s_have_last = true;
    return t;
}

/* A half-frame lead shows motion immediately. On a fresh page flip the
 * first wait may be very short. Avoid showing the same frame twice. */
static bool step(void) {
    uint64_t elapsed = get_monotonic_ms() - s_start + 12;
    if (elapsed < s_elapsed + 12) elapsed = s_elapsed + 12;
    s_elapsed = elapsed > PAD_MS ? PAD_MS : (uint32_t)elapsed;
    int progress = transition_progress(s_motion, s_elapsed);
    uint64_t t0 = get_monotonic_us();
    transition_compose(s_motion, s_from, s_to, g_backbuffer, progress);
    uint64_t t1 = get_monotonic_us();
    bool flipped = fb_present(g_backbuffer, true);
    if (!flipped && progress < 256) {
        /* A failed pan permanently switches fb_present to copying. Do not
         * strand a partial frame or busy-loop without refresh pacing. */
        memcpy(g_backbuffer, s_to, sizeof(s_to));
        fb_present(g_backbuffer, false);
    }
    if (progress >= 256 || !flipped) s_motion = TRANSITION_NONE;
    if (frame_timing_enabled()) {
        frame_timing_t ft = { "transition", g_theme.name, home_layout_name(),
                              (uint32_t)(t1 - t0), (uint32_t)(get_monotonic_us() - t1), flipped, 0, 0 };
        frame_timing_record(&ft);
    }
    return flipped;
}

bool transition_play(transition_t t) {
    memcpy(s_to, g_backbuffer, sizeof(s_to));
    if (s_motion == TRANSITION_NONE) {
        s_start = get_monotonic_ms();
        s_elapsed = 0;
    }
    s_motion = t;
    return step();
}

bool transition_active(void) {
    pthread_mutex_lock(&g_render_mutex);
    bool active = s_motion != TRANSITION_NONE;
    pthread_mutex_unlock(&g_render_mutex);
    return active;
}

void transition_tick(void) {
    pthread_mutex_lock(&g_render_mutex);
    if (s_motion != TRANSITION_NONE && g_screen_on && g_fb_mem && !g_screen_dirty)
        step();
    pthread_mutex_unlock(&g_render_mutex);
}
