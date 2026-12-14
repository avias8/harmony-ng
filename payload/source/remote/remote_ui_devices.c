#include "remote_ui.h"
#include "remote_fb.h"
#include "remote_config.h"
#include "remote_rf.h"
#include "remote_input.h"
#include "remote_ui_scroll.h"

#include <stdio.h>
#include <stdlib.h>
#include <ctype.h>
#include <string.h>

static bool label_is_rtl(const char *text) {
    const unsigned char *p = (const unsigned char *)text;
    for (; *p; ++p) {
        if ((*p == 0xd7 && p[1] >= 0x90 && p[1] <= 0xbf) ||
            (*p == 0xd6 && p[1] >= 0x90 && p[1] <= 0xbf)) return true;
        if ((*p >= 'A' && *p <= 'Z') || (*p >= 'a' && *p <= 'z')) return false;
    }
    return false;
}

typedef struct {
    int x, y, w, h;
    uint8_t width_enum;
} screen_btn_rect_t;

static int compute_screen_btn_rects(screen_btn_rect_t *rects, int max, int *out_total_h) {
    int total = get_active_btn_count(RF_CTYPE_SCREEN_BTN);
    int row_h = ui_screen_btn_row_h();
    const int gap = 6;
    const int avail_w = FB_WIDTH - 20; /* 8 px left, 12 px right (clears scrollbar) */
    int cur_x = 8, cur_y = UI_CONTENT_Y;
    bool row_has = false;
    int written = 0;

    for (int i = 0; i < total; i++) {
        uint8_t w_enum = RF_BTN_WIDTH_FULL;
        get_active_btn_item(RF_CTYPE_SCREEN_BTN, i, NULL, 0, NULL, NULL, NULL, 0, NULL, &w_enum, NULL, NULL);
        int bw = avail_w;
        if (w_enum == RF_BTN_WIDTH_HALF) bw = (avail_w - gap) / 2;
        else if (w_enum == RF_BTN_WIDTH_THIRD) bw = (avail_w - 2 * gap) / 3;

        if (row_has && (w_enum == RF_BTN_WIDTH_FULL || cur_x + bw > 8 + avail_w + 1)) {
            cur_x = 8;
            cur_y += row_h + gap;
            row_has = false;
        }
        if (rects && written < max) {
            rects[written] = (screen_btn_rect_t){ cur_x, cur_y, bw, row_h, w_enum };
        }
        written++;
        cur_x += bw + gap;
        row_has = true;
        if (w_enum == RF_BTN_WIDTH_FULL) {
            cur_x = 8;
            cur_y += row_h + gap;
            row_has = false;
        }
    }
    if (row_has) cur_y += row_h + gap;
    if (out_total_h) *out_total_h = cur_y > UI_CONTENT_Y ? (cur_y - UI_CONTENT_Y - gap) : 0;
    return total;
}

void screen_btns_item_y(int idx, int *top_rel, int *bot_rel, int *total_h) {
    screen_btn_rect_t rects[MAX_RF_BUTTONS];
    int n = compute_screen_btn_rects(rects, MAX_RF_BUTTONS, total_h);
    if (n > MAX_RF_BUTTONS) n = MAX_RF_BUTTONS;
    if (idx >= 0 && idx < n) {
        if (top_rel) *top_rel = rects[idx].y - UI_CONTENT_Y;
        if (bot_rel) *bot_rel = rects[idx].y - UI_CONTENT_Y + rects[idx].h;
    } else {
        if (top_rel) *top_rel = 0;
        if (bot_rel) *bot_rel = 0;
    }
}

int screen_btns_hit(int x, int y, int scroll) {
    int bottom = activity_screen_bottom();
    if (y < UI_CONTENT_Y || y >= bottom) return -1;
    screen_btn_rect_t rects[MAX_RF_BUTTONS];
    int n = compute_screen_btn_rects(rects, MAX_RF_BUTTONS, NULL);
    if (n > MAX_RF_BUTTONS) n = MAX_RF_BUTTONS;
    for (int i = 0; i < n; i++) {
        int sy = rects[i].y - scroll;
        if (x >= rects[i].x && x < rects[i].x + rects[i].w &&
            y >= sy && y < sy + rects[i].h) return i;
    }
    return -1;
}

bool execute_confirmable_btn(uint8_t ctype, int filtered_idx) {
    char label[RF_BUTTON_LABEL_SIZE] = {0};
    uint8_t btn_idx = 0, atype = 1, confirm = 0;
    if (get_active_btn_item(ctype, filtered_idx, label, sizeof(label), &btn_idx, &atype,
                            NULL, 0, NULL, NULL, NULL, &confirm) != 0) {
        return false;
    }
    if (confirm) {
        uint64_t now = get_monotonic_ms();
        if (g_confirm_pending_btn_ctype == ctype &&
            g_confirm_pending_btn_idx == filtered_idx &&
            now < g_confirm_pending_btn_deadline_ms) {
            g_confirm_pending_btn_ctype = 0;
            g_confirm_pending_btn_idx = -1;
            g_confirm_pending_btn_deadline_ms = 0;
            show_notice(NULL, 0);
        } else {
            g_confirm_pending_btn_ctype = ctype;
            g_confirm_pending_btn_idx = filtered_idx;
            g_confirm_pending_btn_deadline_ms = now + 4000;
            show_notice(tr(STR_PRESS_AGAIN_TO_CONFIRM), 3000);
            g_screen_dirty = true;
            return false;
        }
    }
    if (atype == 2) {
        trigger_activity_switch(g_switching_target_id, label);
    } else if (atype == 3) {
        trigger_activity_switch("-1", "PowerOff");
    } else if (atype == RF_ATYPE_SLEEP_MENU) {
        ui_sleep_open();
    } else {
        uint8_t has_ld = 0;
        for (int i = 0; i < g_rf_button_count; i++) {
            if (g_rf_buttons[i].context_type == ctype &&
                g_rf_buttons[i].btn_index == btn_idx &&
                strcmp(g_rf_buttons[i].context_id, g_active_activity_id) == 0) {
                has_ld = (g_rf_buttons[i].has_long || g_rf_buttons[i].has_double) ? 1 : 0;
                break;
            }
        }
        if (has_ld) {
            rf_send_screen_button_action(g_active_activity_id, btn_idx, label, ctype == RF_CTYPE_FAVORITE, RF_CMD_FLAG_PRESS);
            rf_send_screen_button_action(g_active_activity_id, btn_idx, label, ctype == RF_CTYPE_FAVORITE, RF_CMD_FLAG_RELEASE);
        } else if (ctype == RF_CTYPE_FAVORITE) {
            rf_send_favorite_button_press(g_active_activity_id, btn_idx, label);
        } else {
            rf_send_screen_button_press(g_active_activity_id, btn_idx, label);
        }
    }
    return true;
}

static struct {
    bool pending;
    bool hold_sent;
    uint8_t ctype;
    uint8_t btn_idx;
    char label[RF_BUTTON_LABEL_SIZE];
    int down_x;
    int down_y;
    uint64_t down_ms;
    uint64_t last_repeat_ms;
} s_touch_btn;

void screen_btn_touch_down(int x, int y, uint64_t now_ms) {
    s_touch_btn.pending = false;
    s_touch_btn.hold_sent = false;
    if (g_menu_open || ui_help_active() || ui_sleep_active() || g_link_panel_open ||
        g_key_hint_pending || g_charging_page_until_ms || y < UI_CONTENT_Y || y >= FB_HEIGHT) return;
    if (g_current_view != VIEW_DEVICES && g_current_view != VIEW_FAVORITES) return;
    int idx = list_item_at(x, y);
    if (idx < 0) return;
    uint8_t ctype = (g_current_view == VIEW_FAVORITES) ? RF_CTYPE_FAVORITE : RF_CTYPE_SCREEN_BTN;
    char label[RF_BUTTON_LABEL_SIZE] = {0};
    uint8_t btn_idx = 0, atype = 1, confirm = 0;
    if (get_active_btn_item(ctype, idx, label, sizeof(label), &btn_idx, &atype,
                            NULL, 0, NULL, NULL, NULL, &confirm) != 0) return;
    if (atype != 1 || confirm) return;
    s_touch_btn.pending = true;
    s_touch_btn.hold_sent = false;
    s_touch_btn.ctype = ctype;
    s_touch_btn.btn_idx = btn_idx;
    rf_label_copy(s_touch_btn.label, sizeof(s_touch_btn.label), label);
    s_touch_btn.down_x = x;
    s_touch_btn.down_y = y;
    s_touch_btn.down_ms = now_ms;
    s_touch_btn.last_repeat_ms = now_ms;
}

void screen_btn_touch_move(int x, int y) {
    if (!s_touch_btn.pending || s_touch_btn.hold_sent) return;
    int slop = (g_touch_sensitivity == 1) ? 16 : ((g_touch_sensitivity == 3) ? 25 : 20);
    if (abs(x - s_touch_btn.down_x) > slop || abs(y - s_touch_btn.down_y) > slop) {
        s_touch_btn.pending = false;
    }
}

void screen_btn_touch_tick(uint64_t now_ms) {
    if (!s_touch_btn.pending) return;
    if (!s_touch_btn.hold_sent) {
        if (now_ms >= s_touch_btn.down_ms + 150) {
            s_touch_btn.hold_sent = true;
            s_touch_btn.last_repeat_ms = now_ms;
            remote_haptic_tap();
            rf_send_screen_button_action(g_active_activity_id, s_touch_btn.btn_idx, s_touch_btn.label,
                                         s_touch_btn.ctype == RF_CTYPE_FAVORITE, RF_CMD_FLAG_PRESS);
        }
    } else if (now_ms >= s_touch_btn.last_repeat_ms + KEY_HOLD_INTERVAL_MS) {
        s_touch_btn.last_repeat_ms = now_ms;
        rf_send_screen_button_action(g_active_activity_id, s_touch_btn.btn_idx, s_touch_btn.label,
                                     s_touch_btn.ctype == RF_CTYPE_FAVORITE, RF_CMD_FLAG_HOLD);
    }
}

bool screen_btn_touch_up(void) {
    if (!s_touch_btn.pending) return false;
    bool was_held = s_touch_btn.hold_sent;
    s_touch_btn.pending = false;
    s_touch_btn.hold_sent = false;
    if (was_held) {
        rf_send_screen_button_action(g_active_activity_id, s_touch_btn.btn_idx, s_touch_btn.label,
                                     s_touch_btn.ctype == RF_CTYPE_FAVORITE, RF_CMD_FLAG_RELEASE);
        return true;
    }
    return false;
}

void execute_active_dev_cmd(int filtered_idx) {
    execute_confirmable_btn(RF_CTYPE_SCREEN_BTN, filtered_idx);
}

void render_devices_screen(void) {
    int start_y = UI_CONTENT_Y;
    int total = get_active_btn_count(RF_CTYPE_SCREEN_BTN);

    if (total <= 0) {
        if (render_activity_hero()) {
            render_gestures_pull_handle();
            return;
        }
        fb_draw_text_aa(8, start_y + 20, tr(STR_NO_COMMANDS), RGB_WHITE, &g_font_title);
        fb_draw_text_aa(8, start_y + 45, tr(STR_CONFIGURE_IN_WEBUI), RGB_CYAN, &g_font_main);
        fb_draw_text_aa(8, start_y + 65, tr(STR_FOR_THIS_ACTIVITY), RGB_TEXT_MUTED, &g_font_main);
        return;
    }

    screen_btn_rect_t rects[MAX_RF_BUTTONS];
    int n = compute_screen_btn_rects(rects, MAX_RF_BUTTONS, NULL);
    if (n > MAX_RF_BUTTONS) n = MAX_RF_BUTTONS;

    list_geom_t g;
    list_geometry(&g);
    int scroll = list_scroll_offset();
    int clip_bot = g.y + g.view_h;
    uint64_t now = get_monotonic_ms();

    fb_clip_rows(g.y, clip_bot);
    for (int idx = 0; idx < n; idx++) {
        int x = rects[idx].x;
        int y = rects[idx].y - scroll;
        int w = rects[idx].w;
        int h = rects[idx].h;
        if (y + h <= g.y || y >= clip_bot) continue;

        bool confirming = (g_confirm_pending_btn_ctype == RF_CTYPE_SCREEN_BTN &&
                           g_confirm_pending_btn_idx == idx &&
                           now < g_confirm_pending_btn_deadline_ms);
        bool is_sel = (idx == g_selected_device_cmd);
        uint16_t bg = confirming ? g_theme.pal.warning_bg : (is_sel ? RGB_CARD_SEL : RGB_CARD);
        uint16_t border = confirming ? RGB_YELLOW : (is_sel ? RGB_TEAL : g_theme.pal.outline);

        char label[RF_BUTTON_LABEL_SIZE] = {0};
        char icon_key[24] = {0};
        uint8_t bidx = 0, atype = 1, w_enum = 0, icon_only = 0, confirm = 0;
        uint16_t icon_id = 0;
        get_active_btn_item(RF_CTYPE_SCREEN_BTN, idx, label, sizeof(label), &bidx, &atype,
                            icon_key, sizeof(icon_key), &icon_id, &w_enum, &icon_only, &confirm);
        (void)bidx; (void)atype; (void)confirm;

        fb_fill_rect(x, y, w, h, bg);
        fb_draw_rect(x, y, w, h, border);

        char btn_icon_path[128] = {0};
        bool has_btn_icon = resolve_button_icon_id(icon_id, btn_icon_path, sizeof(btn_icon_path)) ||
                            resolve_button_icon(icon_key, label, btn_icon_path, sizeof(btn_icon_path));

        const char *disp = confirming ? tr(STR_CONFIRM_QUESTION) : label;
        bool rtl = label_is_rtl(disp);
        const font_aa_t *f = &g_font_main;
        uint16_t text_col = confirming ? RGB_YELLOW : (is_sel ? RGB_WHITE : RGB_CYAN);

        if (!confirming && icon_only && has_btn_icon) {
            int isz = h - 12;
            if (isz > 28) isz = 28;
            if (blit_png_file(x + (w - isz) / 2, y + (h - isz) / 2, isz, isz, btn_icon_path)) {
                continue;
            }
        }

        if (w_enum == RF_BTN_WIDTH_THIRD) {
            char fit[RF_BUTTON_LABEL_SIZE];
            fb_fit_text_aa(fit, sizeof(fit), disp, f, w - 6);
            int tw = fb_text_width_aa(fit, f);
            if (!confirming && has_btn_icon) {
                int max_isz = h - 6 - f->height;
                int isz = max_isz > 20 ? 20 : (max_isz < 14 ? 14 : max_isz);
                if (blit_png_file(x + (w - isz) / 2, y + 3, isz, isz, btn_icon_path)) {
                    fb_draw_text_aa(x + (w - tw) / 2, y + h - f->height - 3, fit, text_col, f);
                    continue;
                }
            }
            fb_draw_text_aa(x + (w - tw) / 2, y + (h - f->height) / 2, fit, text_col, f);
        } else {
            bool icon_drawn = false;
            if (!confirming && has_btn_icon) {
                icon_drawn = blit_png_file(rtl ? x+w-30 : x+8, y + (h - 22) / 2, 22, 22, btn_icon_path);
            }
            int tx = icon_drawn ? (x + 36) : (x + 10);
            int max_tw = (x + w - 8) - tx;
            if (rtl) max_tw -= 2; /* match the mirrored 10px text inset */
            if (w_enum == RF_BTN_WIDTH_FULL && is_sel) max_tw -= 14;
            char fit[RF_BUTTON_LABEL_SIZE];
            fb_fit_text_aa(fit, sizeof(fit), disp, f, max_tw > 12 ? max_tw : 12);
            int ty = y + (h - f->height) / 2;
            if (rtl) {
                int right = icon_drawn ? x+w-36 : x+w-10;
                fb_draw_text_aa(right-fb_text_width_aa(fit,f),ty,fit,text_col,f);
            } else if (w_enum == RF_BTN_WIDTH_HALF && !icon_drawn) {
                int tw = fb_text_width_aa(fit, f);
                fb_draw_text_aa(x + (w - tw) / 2, ty, fit, text_col, f);
            } else {
                fb_draw_text_aa(tx, ty, fit, text_col, f);
            }
            if (w_enum == RF_BTN_WIDTH_FULL && is_sel && !confirming) {
                fb_draw_text_aa(rtl ? x+8 : x+w-16, y + (h - g_font_title.height) / 2, rtl ? "<" : ">", RGB_CYAN, &g_font_title);
            }
        }
    }
    fb_clip_reset();
    render_list_scrollbar();
    render_gestures_pull_handle(); /* below the last row: the list ends GESTURE_PULL_H above the edge */
}

/* Inside a device the rows are its commands, below a heading with the device's name. With a layout
 * from the Hub (RF_MSG_DEVICE_CMD_META) they come in the layout's groups, each under its name, and
 * the commands a hardware nav key reaches are left out (those keys send them while the device is
 * open, unless the keys drive the screen: physical navigation). Without one: the Hub's order. */
typedef struct {
    int16_t cmd;   /* index into g_rf_dev_cmds, -1 for a group heading */
    int8_t group;  /* the heading's group */
} browser_row_t;

static browser_row_t s_rows[256 + DL_GROUP_NONE + 1];
static int s_row_count = 0;
static int s_rows_dev = -2;
static unsigned s_rows_gen = 0;
static bool s_rows_nav = false;
static bool s_layout_valid = false;

static bool cmd_hidden(const rf_dev_cmd_t *c) {
    return !g_physical_nav_enabled && (c->meta & DL_META_HIDDEN);
}

/* A number key's place on a keypad: "1".."9" first, "0" after them, any other command last */
static int keypad_rank(const char *name) {
    const char *d = name;
    while (*d && !isdigit((unsigned char)*d)) d++;
    if (!*d || d[1] || d - name > 6) return 100; /* not one digit, maybe after a word ("Number5") */
    return *d == '0' ? 10 : *d - '0';
}

static void build_rows(void) {
    if (s_rows_dev == g_browse_dev && s_rows_gen == g_rf_dev_cmds_gen && s_rows_nav == g_physical_nav_enabled) return;
    s_rows_dev = g_browse_dev;
    s_rows_gen = g_rf_dev_cmds_gen;
    s_rows_nav = g_physical_nav_enabled;
    s_row_count = 0;
    s_layout_valid = false;
    if (g_browse_dev < 0 || g_browse_dev >= MAX_RF_DEVICES) return;

    /* the device's commands in the Hub's order (by command index) */
    int16_t cmds[256];
    int n = 0;
    for (int i = 0; i < g_rf_dev_cmd_count && n < 256; i++) {
        const rf_dev_cmd_t *c = &g_rf_dev_cmds[i];
        if (c->dev_idx != g_browse_dev || cmd_hidden(c)) continue;
        int j = n++;
        while (j > 0 && g_rf_dev_cmds[cmds[j - 1]].cmd_idx > c->cmd_idx) {
            cmds[j] = cmds[j - 1];
            j--;
        }
        cmds[j] = (int16_t)i;
    }

    int layout = g_rf_dev_layout[g_browse_dev];
    if (layout == DL_KEEP_ORDER || layout >= dl_layout_count) {
        for (int k = 0; k < n; k++) s_rows[s_row_count++] = (browser_row_t){ cmds[k], -1 };
        return;
    }
    /* group by group in the layout's order; commands with no group known go with "more" */
    for (int r = 0; r < dl_group_count; r++) {
        int grp = dl_layouts[layout].order[r];
        bool keypad = strcmp(dl_groups[grp].id, "numbers") == 0;
        int first = -1;
        for (int k = 0; k < n; k++) {
            int cg = g_rf_dev_cmds[cmds[k]].meta & DL_META_GROUP_MASK;
            if (cg >= dl_group_count) cg = dl_more_group;
            if (cg != grp) continue;
            if (first < 0) {
                s_rows[s_row_count++] = (browser_row_t){ -1, (int8_t)grp };
                first = s_row_count;
            }
            s_rows[s_row_count++] = (browser_row_t){ cmds[k], (int8_t)grp };
        }
        /* the number keys as on a keypad: 1 to 9, then 0, then the rest in the Hub's order */
        for (int a = first + 1; keypad && first >= 0 && a < s_row_count; a++) {
            browser_row_t v = s_rows[a];
            int j = a;
            while (j > first && keypad_rank(g_rf_dev_cmds[s_rows[j - 1].cmd].name) > keypad_rank(g_rf_dev_cmds[v.cmd].name)) {
                s_rows[j] = s_rows[j - 1];
                j--;
            }
            s_rows[j] = v;
        }
    }
}

int browser_item_count(void) {
    if (g_browse_dev < 0) return g_rf_device_count;
    build_rows();
    return s_row_count;
}

/* The command on row n of the browsed device, NULL on a group heading */
const rf_dev_cmd_t *browser_cmd(int n) {
    if (g_browse_dev < 0) return NULL;
    build_rows();
    if (n < 0 || n >= s_row_count || s_rows[n].cmd < 0) return NULL;
    return &g_rf_dev_cmds[s_rows[n].cmd];
}

/* The group name on row n of the browsed device, NULL when the row is a command */
const char *browser_row_heading(int n) {
    if (g_browse_dev < 0) return NULL;
    build_rows();
    if (n < 0 || n >= s_row_count || s_rows[n].cmd >= 0) return NULL;
    return dl_group_label(s_rows[n].group, (int)g_language);
}

/* The first command row at or after n going by step (+1/-1, wrapping), or n when there is none */
static int browser_command_row(int n, int step) {
    int total = browser_item_count();
    if (total <= 0) return 0;
    for (int k = 0; k < total; k++) {
        int r = ((n + step * k) % total + total) % total;
        if (g_browse_dev < 0 || browser_cmd(r)) return r;
    }
    return ((n % total) + total) % total;
}

int browser_page_size(void) {
    int p = ui_list_page_size();
    return g_browse_dev >= 0 ? (p > 1 ? p - 1 : 1) : p;
}

int browser_list_y(void) {
    return g_browse_dev >= 0 ? SETTINGS_LIST_Y : UI_CONTENT_Y;
}

/* A command's name as the page shows it: words run together are spaced ("VolumeDown" "Volume Down",
 * "HDMIInput" "HDMI Input", "Input2" "Input 2"); a lone lower-case letter before capitals stays
 * ("eARC", "iPhone"), as do "3D" and "2Ch/Multi". The command sent is still the name. */
void browser_label(const char *name, char *out, size_t size) {
    size_t o = 0;
    if (!out || size == 0) return;
    for (size_t i = 0; name && name[i] && o + 2 < size; i++) {
        char c = name[i], p = i > 0 ? name[i - 1] : 0, n = name[i + 1];
        bool lower_run = i >= 2 && islower((unsigned char)p) && islower((unsigned char)name[i - 2]);
        bool space = false;
        if (c == '_') { c = ' '; }
        else if (isupper((unsigned char)c) && lower_run) space = true;                 /* volumeDown */
        else if (isupper((unsigned char)c) && isupper((unsigned char)p) && islower((unsigned char)n) &&
                 i >= 2 && isupper((unsigned char)name[i - 2])) space = true;          /* HDMIInput */
        else if (isdigit((unsigned char)c) && lower_run) space = true;                 /* Input2 */
        if (space && o > 0 && out[o - 1] != ' ') out[o++] = ' ';
        out[o++] = c;
    }
    out[o] = '\0';
}

/* Where each row of the page sits, relative to the top of the list. In a device a group's name is a
 * slim label across the page; commands whose names fit a column share a line (two columns, three for
 * the number keys), a longer one takes the whole line, and a line not filled is shared by the
 * commands on it, so no hole is left. The device list has one row per device. */
typedef struct { int16_t x, y, w, h; } browser_rect_t;
#define BROWSER_X       8
#define BROWSER_COL_GAP 6
#define BROWSER_HEAD_GAP 6 /* above a group's name, but the first */
static browser_rect_t s_rects[sizeof(s_rows) / sizeof(s_rows[0])];
static int s_rects_total_h = 0;
static int s_layout_font_h = -1, s_layout_lang = -1, s_layout_dev = -2, s_layout_count = -1;

static int browser_head_h(void) {
    return g_font_main.height + 8;
}

/* Columns of a group's lines: the number keys as a keypad, others two to a line */
static int browser_group_cols(int grp) {
    return grp >= 0 && grp < dl_group_count && strcmp(dl_groups[grp].id, "numbers") == 0 ? 3 : 2;
}

static void browser_layout(void) {
    int total = browser_item_count(); /* builds the rows, which may clear s_layout_valid */
    if (s_layout_valid && s_layout_font_h == g_font_main.height && s_layout_lang == (int)g_language &&
        s_layout_dev == g_browse_dev && s_layout_count == total) return; /* the device list has no rows to rebuild */
    s_layout_valid = true;
    s_layout_count = total;
    s_layout_font_h = g_font_main.height;
    s_layout_lang = (int)g_language;
    s_layout_dev = g_browse_dev;
    int row_h = ui_list_row_h();
    int full_w = FB_WIDTH - 2 * BROWSER_X;
    int y = 0;
    int line[3], line_n = 0, cols = 2;
    if (total > (int)(sizeof(s_rects) / sizeof(s_rects[0]))) total = (int)(sizeof(s_rects) / sizeof(s_rects[0]));
/* the commands waiting on the line share its width; one alone takes all of it */
#define FLUSH_LINE() do { \
        if (line_n > 0) { \
            int w = (full_w - (line_n - 1) * BROWSER_COL_GAP) / line_n; \
            for (int q = 0; q < line_n; q++) \
                s_rects[line[q]] = (browser_rect_t){ (int16_t)(BROWSER_X + q * (w + BROWSER_COL_GAP)), (int16_t)y, \
                                                     (int16_t)(q == line_n - 1 ? full_w - q * (w + BROWSER_COL_GAP) : w), (int16_t)row_h }; \
            y += row_h + LIST_ROW_GAP; \
            line_n = 0; \
        } \
    } while (0)
    for (int i = 0; i < total; i++) {
        browser_rect_t *r = &s_rects[i];
        if (g_browse_dev < 0) {
            *r = (browser_rect_t){ BROWSER_X, (int16_t)y, (int16_t)full_w, (int16_t)row_h };
            y += row_h + LIST_ROW_GAP;
            continue;
        }
        if (s_rows[i].cmd < 0) {
            FLUSH_LINE();
            if (i > 0) y += BROWSER_HEAD_GAP;
            *r = (browser_rect_t){ BROWSER_X, (int16_t)y, (int16_t)full_w, (int16_t)browser_head_h() };
            y += browser_head_h() + 2;
            cols = browser_group_cols(s_rows[i].group);
            continue;
        }
        char lab[RF_NAME_SIZE + 8];
        browser_label(g_rf_dev_cmds[s_rows[i].cmd].name, lab, sizeof(lab));
        int col_w = (full_w - (cols - 1) * BROWSER_COL_GAP) / cols;
        if (fb_text_width_aa(lab, &g_font_main) > col_w - 16) {
            FLUSH_LINE();
            line[line_n++] = i;
            FLUSH_LINE();
            continue;
        }
        line[line_n++] = i;
        if (line_n == cols) FLUSH_LINE();
    }
    FLUSH_LINE();
#undef FLUSH_LINE
    s_rects_total_h = y > 0 ? y - LIST_ROW_GAP : 0;
}

/* Row idx's top and bottom below the list's top, and the list's whole height */
void browser_item_y(int idx, int *top_rel, int *bot_rel, int *total_h) {
    browser_layout();
    int n = browser_item_count();
    if (n > (int)(sizeof(s_rects) / sizeof(s_rects[0]))) n = (int)(sizeof(s_rects) / sizeof(s_rects[0]));
    if (total_h) *total_h = s_rects_total_h;
    if (idx >= 0 && idx < n) {
        if (top_rel) *top_rel = s_rects[idx].y;
        if (bot_rel) *bot_rel = s_rects[idx].y + s_rects[idx].h;
    } else {
        if (top_rel) *top_rel = 0;
        if (bot_rel) *bot_rel = 0;
    }
}

/* The row at x and y_rel (pixels below the top of the whole list), or -1 */
int browser_item_at(int x, int y_rel) {
    browser_layout();
    int n = browser_item_count();
    if (n > (int)(sizeof(s_rects) / sizeof(s_rects[0]))) n = (int)(sizeof(s_rects) / sizeof(s_rects[0]));
    for (int i = 0; i < n; i++) {
        const browser_rect_t *r = &s_rects[i];
        /* a tap in the gap beside or below a row counts for it */
        if (x >= r->x - BROWSER_COL_GAP / 2 && x < r->x + r->w + BROWSER_COL_GAP / 2 &&
            y_rel >= r->y && y_rel < r->y + r->h + LIST_ROW_GAP) return i;
    }
    return -1;
}

/* The screen showing the activity card a device was opened from, or -1 */
static int s_card_view = -1;

void open_device_browser(void) {
    g_current_view = VIEW_DEVICE_BROWSER;
    g_browse_dev = -1;
    g_browse_sel = 0;
    s_card_view = -1;
}

void open_device_from_card(int dev) {
    if (dev < 0 || dev >= g_rf_device_count) return;
    s_card_view = (int)g_current_view;
    g_current_view = VIEW_DEVICE_BROWSER;
    g_browse_dev = dev;
    g_browse_sel = browser_command_row(0, 1);
}

/* From a device back to the card it was opened from, or to the device list; from the list to
   the running activity, or home */
void device_browser_back(void) {
    if (g_browse_dev >= 0 && s_card_view >= 0) {
        g_current_view = (ui_view_t)s_card_view;
        g_browse_dev = -1;
        s_card_view = -1;
    } else if (g_browse_dev >= 0) {
        g_browse_sel = g_browse_dev;
        g_browse_dev = -1;
    } else if (g_active_activity_id[0] && strcmp(g_active_activity_id, "-1") != 0) {
        g_current_view = VIEW_DEVICES;
    } else {
        g_current_view = VIEW_ACTIVITIES;
    }
}

/* The header action is outside the command table and its scroll geometry.
 * Up from the first command focuses Pair. Opening controls never starts it. */
static bool can_pair(void) {
    return g_browse_dev >= 0 && g_browse_dev < g_rf_device_count && g_rf_devices[g_browse_dev].pairable;
}

static int pair_width(void) {
    int w = fb_text_width_aa(tr(STR_NETPAIR_ACTION), &g_font_main) + 16;
    return w < 56 ? 56 : w;
}

bool device_browser_pair_tap(int x, int y) {
    if (!can_pair() || y < UI_CONTENT_Y || y >= SETTINGS_LIST_Y || x < FB_WIDTH - 8 - pair_width()) return false;
    ui_netpair_start(&g_rf_devices[g_browse_dev]);
    return true;
}

void device_browser_move(int delta) {
    int n = browser_item_count();
    if (n <= 0) return;
    int step = delta < 0 ? -1 : 1;
    if (can_pair()) {
        /* Skip group headings in both directions, but stop at Pair before wrapping. */
        if (g_browse_sel < 0) g_browse_sel = browser_command_row(step > 0 ? 0 : n - 1, step);
        else {
            int next = browser_command_row(g_browse_sel + step, step);
            g_browse_sel = (next - g_browse_sel) * step > 0 ? next : -1;
        }
        return;
    }
    g_browse_sel = browser_command_row(((g_browse_sel + delta) % n + n) % n, step);
}

/* Open a device from the list, or send the chosen command to the Hub */
void device_browser_activate(int n) {
    if (can_pair() && (n == -1 || browser_item_count() == 0)) {
        ui_netpair_start(&g_rf_devices[g_browse_dev]);
        return;
    }
    /* a Bluetooth device with no commands: OK pairs the Hub with it */
    if (g_browse_dev >= 0 && browser_item_count() <= 0 && ui_btpair_device_is_bt(g_browse_dev)) {
        ui_btpair_open_for(g_browse_dev);
        return;
    }
    if (n < 0 || n >= browser_item_count()) return;
    if (g_browse_dev >= 0 && !browser_cmd(n)) return; /* a group heading */
    g_browse_sel = n;
    if (g_browse_dev < 0) {
        g_browse_dev = n;
        g_browse_sel = browser_command_row(0, 1);
        return;
    }
    const rf_dev_cmd_t *c = browser_cmd(n);
    if (!c || g_rf_fd < 0) return;
    uint8_t payload[25] = {0};
    memcpy(payload, g_rf_devices[g_browse_dev].id, strnlen(g_rf_devices[g_browse_dev].id, 4));
    payload[4] = c->cmd_idx;
    memcpy(&payload[5], c->name, strnlen(c->name, 20));
    rf_frame_t f;
    rf_build_frame(&f, g_remote_slot, RF_MSG_DEVICE_CMD_INDEX, ++g_tx_seq, 0, payload, sizeof(payload));
    rf_send_frame(&f);
    printf("[*] RF TX DEVICE_CMD_INDEX: dev=%s idx=%d cmd=%s\n", g_rf_devices[g_browse_dev].id, c->cmd_idx, c->name);
}

/* Render the device list, or the browsed device's heading and commands */
void render_device_browser_view(void) {
    if (g_browse_dev >= g_rf_device_count) g_browse_dev = -1;
    int start_y = browser_list_y();
    int card_h = ui_list_row_h();
    int pitch = ui_list_row_pitch();
    int total = browser_item_count();
    if (!(g_browse_sel < 0 && can_pair()) &&
        (g_browse_sel >= total || (g_browse_dev >= 0 && !browser_cmd(g_browse_sel))))
        g_browse_sel = browser_command_row(g_browse_sel >= total || g_browse_sel < 0 ? 0 : g_browse_sel, 1);

    if (g_browse_dev >= 0) {
        char fit[RF_NAME_SIZE];
        int width = FB_WIDTH - 28;
        if (can_pair()) {
            int w = pair_width(), x = FB_WIDTH - 8 - w;
            bool sel = g_browse_sel < 0 || !total;
            fb_fill_rect(x, UI_CONTENT_Y, w, 25, sel ? RGB_CARD_SEL : RGB_CARD);
            fb_draw_rect(x, UI_CONTENT_Y, w, 25, sel ? RGB_TEAL : g_theme.pal.outline);
            const char *label = tr(STR_NETPAIR_ACTION);
            fb_draw_text_aa(x + (w - fb_text_width_aa(label, &g_font_main)) / 2,
                            UI_CONTENT_Y + (25 - g_font_main.height) / 2, label, sel ? RGB_WHITE : RGB_CYAN, &g_font_main);
            width -= w;
            if (!total) fb_draw_text_aa(14, start_y + 10, tr(STR_NETPAIR_HINT), RGB_TEXT_MUTED, &g_font_main);
        }
        fb_draw_text_aa(14, SETTINGS_HEADING_Y, fb_fit_text_aa(fit, sizeof(fit), g_rf_devices[g_browse_dev].name, &g_font_title, width), RGB_CYAN, &g_font_title);
        if (total <= 0 && can_pair()) return;
        if (total <= 0) {
            if (ui_btpair_device_is_bt(g_browse_dev)) {
                fb_draw_text_aa(14, start_y + 10, tr(STR_BTP_DEV_BT), RGB_TEXT_MUTED, &g_font_main);
                fb_draw_text_aa(14, start_y + 34, tr(STR_BTP_DEV_PAIR), RGB_CYAN, &g_font_main);
                return;
            }
            fb_draw_text_aa(14, start_y + 10, tr(STR_CONFIGURE_IN_WEBUI), RGB_TEXT_MUTED, &g_font_main);
            return;
        }
    }

    if (total <= 0) {
        fb_draw_text_aa(8, start_y + 20, tr(STR_NO_DEVICES), RGB_WHITE, &g_font_title);
        fb_draw_text_aa(8, start_y + 45, tr(STR_CONFIGURE_IN_WEBUI), RGB_CYAN, &g_font_main);
        return;
    }

    list_geom_t g;
    list_geometry(&g);
    int scroll = list_scroll_offset();
    browser_layout();
    if (total > (int)(sizeof(s_rects) / sizeof(s_rects[0]))) total = (int)(sizeof(s_rects) / sizeof(s_rects[0]));
    fb_clip_rows(g.y, g.y + g.view_h + LIST_ROW_GAP);
    for (int idx = 0; idx < total; idx++) {
        const browser_rect_t *r = &s_rects[idx];
        int y = start_y + r->y - scroll;
        if (y + r->h < g.y) continue;
        if (y >= g.y + g.view_h + LIST_ROW_GAP) break;
        const char *heading = browser_row_heading(idx);
        if (heading) {
            /* a group's name in the accent colour, a hairline after it to the page's edge */
            char hfit[40];
            fb_fit_text_aa(hfit, sizeof(hfit), heading, &g_font_main, r->w - 24);
            int ty = y + r->h - g_font_main.height - 2;
            fb_draw_text_aa(r->x + 2, ty, hfit, g_theme.pal.accent, &g_font_main);
            int lx = r->x + 2 + fb_text_width_aa(hfit, &g_font_main) + 8;
            if (lx < r->x + r->w) fb_fill_rect(lx, ty + g_font_main.height / 2, r->x + r->w - lx, 1, g_theme.pal.outline);
            continue;
        }
        bool is_sel = (idx == g_browse_sel);
        const rf_dev_cmd_t *c = (g_browse_dev >= 0) ? browser_cmd(idx) : NULL;
        char shown[RF_NAME_SIZE + 8];
        if (c) browser_label(c->name, shown, sizeof(shown));
        const char *label = (g_browse_dev < 0) ? g_rf_devices[idx].name : (c ? shown : "");
        fb_fill_rect(r->x, y, r->w, card_h, is_sel ? RGB_CARD_SEL : RGB_CARD);
        fb_draw_rect(r->x, y, r->w, card_h, is_sel ? RGB_TEAL : g_theme.pal.outline);

        char dev_icon_path[128] = {0};
        char fit[RF_NAME_SIZE + 8];
        if (g_browse_dev < 0) {
            /* Device images are 45 px line art, drawn at 28 px */
            int icon_size = 28;
            bool has_icon = resolve_device_icon(g_rf_devices[idx].icon_id, g_rf_devices[idx].icon, g_rf_devices[idx].name, g_rf_devices[idx].id, dev_icon_path, sizeof(dev_icon_path)) &&
                            blit_png_file(14, y + (card_h - icon_size) / 2, icon_size, icon_size, dev_icon_path);
            int text_x = has_icon ? 14 + icon_size + 6 : 16;
            fb_fit_text_aa(fit, sizeof(fit), label, &g_font_main, FB_WIDTH - 30 - text_x);
            fb_draw_text_aa(text_x, y + (card_h - g_font_main.height) / 2, fit, is_sel ? RGB_WHITE : RGB_CYAN, &g_font_main);
            fb_draw_text_aa(FB_WIDTH - 24, y + (card_h - g_font_title.height) / 2, ">", is_sel ? RGB_CYAN : RGB_TEXT_MUTED, &g_font_title);
            continue;
        }
        /* a command: its name centred, its glyph (22 px) just before it when it has one and there is room */
        int icon_size = 22;
        fb_fit_text_aa(fit, sizeof(fit), label, &g_font_main, r->w - 12);
        int tw = fb_text_width_aa(fit, &g_font_main);
        bool icon_room = tw + icon_size + 6 <= r->w - 12;
        bool has_icon = icon_room && c && resolve_button_icon(NULL, c->name, dev_icon_path, sizeof(dev_icon_path));
        int block = has_icon ? icon_size + 6 + tw : tw;
        int bx = r->x + (r->w - block) / 2;
        if (has_icon && !blit_png_file(bx, y + (card_h - icon_size) / 2, icon_size, icon_size, dev_icon_path)) {
            has_icon = false;
            bx = r->x + (r->w - tw) / 2;
        }
        fb_draw_text_aa(has_icon ? bx + icon_size + 6 : bx, y + (card_h - g_font_main.height) / 2, fit, is_sel ? RGB_WHITE : RGB_CYAN, &g_font_main);
    }
    fb_clip_reset();
    render_list_scrollbar();
}

/* A thumb at the right edge of the list, sized to the share of rows on screen */
void render_list_scrollbar(void) {
    list_geom_t g;
    if (!list_geometry(&g) || g.total_h <= g.view_h || g.total_h <= 0) return;
    int track = g.view_h;
    int max = g.total_h - g.view_h;
    int thumb = track * g.view_h / g.total_h;
    if (thumb < 16) thumb = 16;
    if (thumb > track) thumb = track;
    int scroll = list_scroll_offset();
    if (scroll < 0) scroll = 0;
    if (scroll > max) scroll = max;
    fb_fill_rect(FB_WIDTH - 5, g.y + (track - thumb) * scroll / max, 3, thumb, RGB_TEXT_MUTED);
}
