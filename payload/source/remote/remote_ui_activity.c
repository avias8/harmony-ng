/* The activity screen's hero card: shown when the running activity has no screen
 * buttons, it confirms what is running and which devices it uses. The carousel home layout
 * draws the same card for each activity. */
#include "remote_ui.h"
#include "remote_fb.h"
#include "remote_config.h"

#include <stdio.h>
#include <string.h>
#include <unistd.h>

#define HERO_ICON 70  /* the largest stock activity image */
#define HERO_DEVICE_ROWS 4
#define HERO_DEVICE_ICON 28  /* the stock device images are 45 px */
#define HERO_ROW_H 30

/* The stock firmware keeps a 70 px image next to each *_small.png list icon */
static void large_icon_path(const char *small, char *out, size_t len) {
    snprintf(out, len, "%s", small);
    size_t n = strlen(out);
    const char *suffix = "_small.png";
    size_t sn = strlen(suffix);
    if (n <= sn || strcmp(out + n - sn, suffix) != 0) return;
    char large[160], fs[256];
    snprintf(large, sizeof(large), "%.*s.png", (int)(n - sn), out);
    if (access(remote_fs_path(large, fs, sizeof(fs)), R_OK) == 0) snprintf(out, len, "%s", large);
}

static void draw_centered(int x, int y, const char *text, uint16_t color, const font_aa_t *font) {
    char fit[64];
    fb_fit_text_aa(fit, sizeof(fit), text, font, FB_WIDTH - 16);
    fb_draw_text_aa(x + (FB_WIDTH - fb_text_width_aa(fit, font)) / 2, y, fit, color, font);
}

const rf_activity_t *rf_activity_by_id(const char *id) {
    for (int i = 0; i < g_rf_activity_count; i++) {
        if (strcmp(g_rf_activities[i].id, id) == 0) return &g_rf_activities[i];
    }
    return NULL;
}

/* The device rows sit at the bottom, the last device nearest the edge */
static int device_rows_y(const rf_activity_t *act, int bottom) {
    int rows = act->dev_count > HERO_DEVICE_ROWS ? HERO_DEVICE_ROWS + 1 : act->dev_count;
    return bottom - 8 - rows * HERO_ROW_H;
}

int activity_card_device_at(const rf_activity_t *act, int bottom, int y) {
    int ry = device_rows_y(act, bottom);
    if (y < ry) return -1;
    int i = (y - ry) / HERO_ROW_H;
    if (i >= act->dev_count || i >= HERO_DEVICE_ROWS || act->devs[i] >= g_rf_device_count) return -1;
    return act->devs[i];
}

void draw_activity_card(const rf_activity_t *act, int x, int bottom, const char *state, uint16_t state_color) {
    int rows = act->dev_count > HERO_DEVICE_ROWS ? HERO_DEVICE_ROWS + 1 : act->dev_count;
    int ry = device_rows_y(act, bottom);

    bool running = !strcmp(act->id, g_active_activity_id);
    const font_aa_t *detail = g_theme.font_main_base;
    int space = (rows ? ry - 8 : bottom) - UI_CONTENT_Y;
    int labels = g_font_title.height + (state ? detail->height + 4 : 0);
    int size = space - labels - 16;
    if (size > HERO_ICON) size = HERO_ICON;
    if (size < 24) size = 24;
    int y = UI_CONTENT_Y + (space - size - 6 - labels) / 2;

    char icon[128] = {0}, large[160];
    resolve_activity_icon_for_id(act->id, act->icon_id, act->icon, act->name, icon, sizeof(icon));
    large_icon_path(icon, large, sizeof(large));
    if (!blit_png_file(x + (FB_WIDTH - size) / 2, y, size, size, large)) {
        fb_draw_rect(x + FB_WIDTH / 2 - 16, y + size / 2 - 11, 32, 21, RGB_TEXT_MUTED);
        fb_fill_rect(x + FB_WIDTH / 2 - 6, y + size / 2 + 12, 12, 2, RGB_TEXT_MUTED);
    }
    y += size + 6;
    const font_aa_t *name_font = &g_font_title;
    if (fb_text_width_aa(act->name, name_font) > FB_WIDTH - 16) name_font = &g_font_main;
    draw_centered(x, y, act->name, RGB_WHITE, name_font);
    if (state) {
        y += g_font_title.height + 4;
        int w = fb_text_width_aa(state, detail);
        if (w > FB_WIDTH - 36) w = FB_WIDTH - 36;
        int sx = x + (FB_WIDTH - w - 13) / 2;
        fb_round(sx, y + (detail->height - 7) / 2, 7, 7, 4, state_color, state_color);
        ui_label(sx + 13, y, w, detail->height, state, detail, state_color, false);
    }

    if (act->dev_count > 0) {
        fb_fill_rect(x + 12, ry - 6, FB_WIDTH - 24, 1, RGB_DIVIDER);
        for (int i = 0; i < act->dev_count && i < HERO_DEVICE_ROWS; i++, ry += HERO_ROW_H) {
            if (act->devs[i] >= g_rf_device_count) continue;
            const rf_device_t *d = &g_rf_devices[act->devs[i]];
            if (running && ui_pressed(x, ry, FB_WIDTH, HERO_ROW_H))
                ui_row(x + 8, ry, FB_WIDTH - 16, HERO_ROW_H, false, true, false);
            char dpath[128] = {0};
            bool has_icon = resolve_device_icon(d->icon_id, d->icon, d->name, d->id, dpath, sizeof(dpath)) &&
                            blit_png_file(x + 16, ry + 1, HERO_DEVICE_ICON, HERO_DEVICE_ICON, dpath);
            int tx = x + (has_icon ? 16 + HERO_DEVICE_ICON + 10 : 16);
            char fit[sizeof(d->name)];
            fb_draw_text_aa(tx, ry + (HERO_ROW_H - g_font_main.height) / 2, fb_fit_text_aa(fit, sizeof(fit), d->name, &g_font_main, x + FB_WIDTH - (running ? 30 : 16) - tx), running ? RGB_WHITE : RGB_TEXT_MUTED, &g_font_main);
            if (running) fb_chevron(x + FB_WIDTH - 20, ry + HERO_ROW_H / 2, false, RGB_TEXT_MUTED);
        }
        if (act->dev_count > HERO_DEVICE_ROWS) {
            char more[24];
            snprintf(more, sizeof(more), "+%d", act->dev_count - HERO_DEVICE_ROWS);
            fb_draw_text_aa(x + 16 + HERO_DEVICE_ICON + 10, ry + (HERO_ROW_H - g_font_main.height) / 2, more, RGB_TEXT_MUTED, &g_font_main);
        }
    }
}

/* Returns false when no activity is running, so the caller can show its empty state */
bool render_activity_hero(void) {
    const rf_activity_t *act = remote_activity_running() ? rf_activity_by_id(g_active_activity_id) : NULL;
    if (!act) return false;
    draw_activity_card(act, 0, activity_screen_bottom(), tr(STR_ACTIVE), RGB_GREEN);
    return true;
}
