/* Header clock: 24-hour by default, 12-hour from Settings > System > Clock, saved across restarts. */
#include <assert.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "remote/remote_state.h"
#include "remote/remote_ui.h"
#include "remote/remote_fb.h"
#include "remote/remote_config.h"

static time_t now_utc;
static char shown[32];
static const char *want_value;
static int value_hits;

void __real_fb_draw_text_aa(int, int, const char *, uint16_t, const font_aa_t *);
void __wrap_fb_draw_text_aa(int x, int y, const char *text, uint16_t color, const font_aa_t *font) {
    (void)y;
    if (strchr(text, ':') && strspn(text, "0123456789:") == strlen(text))
        snprintf(shown, sizeof(shown), "%s", text);
    if (want_value && !strcmp(text, want_value)) value_hits++;
    __real_fb_draw_text_aa(x, y, text, color, font);
}
void __wrap_read_remote_battery(void) {}
time_t __wrap_ui_wall_time(void) { return now_utc; }

static const char *header_at(int hour, int min) {
    now_utc = (time_t)(hour * 3600 + min * 60);   /* 1970-01-01, TZ=UTC0 */
    shown[0] = 0;
    memset(g_backbuffer, 0, FB_SIZE);
    render_header();
    return shown;
}

int main(void) {
    setenv("TZ", "UTC0", 1);
    tzset();
    g_fb_mem = calloc(1, FB_SIZE); assert(g_fb_mem); g_fb_size = FB_SIZE; g_screen_on = true; g_rf_fd = -1;
    theme_load("classic");

    assert(!g_clock_12h);   /* default stays 24-hour */
    assert(!strcmp(header_at(23, 58), "23:58"));
    assert(!strcmp(header_at(0, 5), "00:05"));

    g_clock_12h = true;
    static const struct { int h, m; const char *want; } cases[] = {
        { 0, 5, "12:05" }, { 1, 0, "1:00" }, { 11, 59, "11:59" },
        { 12, 0, "12:00" }, { 13, 7, "1:07" }, { 23, 58, "11:58" },
    };
    for (unsigned i = 0; i < sizeof(cases) / sizeof(cases[0]); i++)
        assert(!strcmp(header_at(cases[i].h, cases[i].m), cases[i].want));

    /* Settings > System, Clock row: the value shown, the toggle and its persistence */
    g_current_view = VIEW_SETTINGS;
    g_settings_subview = SETTINGS_VIEW_SYSTEM;
    assert(get_settings_sub_count() == SETTINGS_SYSTEM_COUNT);
    g_language = 0;
    g_clock_12h = false;
    for (int round = 0; round < 2; round++) {
        execute_settings_action(SETTINGS_SYSTEM_CLOCK);
        bool expect = (round == 0);
        assert(g_clock_12h == expect);
        g_clock_12h = !expect;
        load_settings_conf();
        assert(g_clock_12h == expect);
        want_value = expect ? "12-hour" : "24-hour";
        value_hits = 0;
        g_selected_sub_item = SETTINGS_SYSTEM_CLOCK;
        render_settings_screen();
        assert(value_hits == 1);
    }
    want_value = NULL;

    for (int lang = 0; lang < REMOTE_LANG_COUNT; lang++) {
        g_language = lang;
        assert(tr(STR_CLOCK_FORMAT)[0] && tr(STR_CLOCK_12H)[0] && tr(STR_CLOCK_24H)[0]);
    }
    printf("PASS: header clock 24-hour by default and 12-hour on request (midnight/noon), System setting toggles, shows and persists\n");
    free(g_fb_mem);
    return 0;
}
