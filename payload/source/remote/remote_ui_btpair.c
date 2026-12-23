/* Bluetooth Pairing: Settings > System opens it. The user picks what the Hub pairs as (a
 * PlayStation 3 BD Remote, or a Bluetooth keyboard for a PC, TV or another host) and the device
 * the host belongs to, or registers a real Sony BD Remote to the Hub's bridge (no device: the
 * Hub looks about 10 s for one held in pairing mode and sends its keys on to the PS3); the Hub opens pairing for that device (RF_MSG_BT_PAIR_REQUEST) and the
 * screen follows it (RF_MSG_BT_PAIR_STATUS, asked for about every 1.5 s): the time left and what
 * to do on the host, the code a host asks for (typed with the number keys), and the host that
 * paired. The screen covers the content area until it closes; the back button at the left of its
 * title, a swipe to the right, Back or Exit close it, and stop a pairing that is still open. */
#include "remote_ui.h"
#include "remote_ui_scroll.h"
#include "remote_fb.h"
#include "remote_rf.h"
#include "remote_input.h"
#include "remote_plugin_app.h"

#include <ctype.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

#define BTP_POLL_MS       1500  /* asks for the state while pairing shows */
#define BTP_RETRY_MS      2500  /* resends a request the Hub did not answer */
#define BTP_TRIES         3
#define BTP_SILENT_MS     8000  /* no answer at all for this long: the Hub is silent */

#define BTP_PROFILE_Y     (SETTINGS_LIST_Y + 47)
#define BTP_ROW_H         40
#define BTP_LIST_Y        (SETTINGS_LIST_Y + 41)
#define BTP_LIST_ROWS     ((FB_HEIGHT - BTP_LIST_Y - 6) / BTP_ROW_H)
#define BTP_PIN_MAX       16

typedef enum {
    BTP_CLOSED, BTP_PROFILE, BTP_DEVICE, BTP_STARTING, BTP_OPEN, BTP_PIN, BTP_STOPPING, BTP_PAIRED, BTP_ENDED,
    BTP_ERROR,
    BTP_PROMPT   /* the Hub asked: a device it reaches only over Bluetooth has no paired host */
} btp_state_t;

static struct {
    btp_state_t state;
    uint8_t profile;           /* RF_BTP_PROFILE_* */
    int dev;                   /* index into g_rf_devices */
    int top;                   /* the first device row shown */
    int sel;                   /* the selected button of the state */
    uint16_t secs_left;
    char host_name[RF_BTP_NAME_LEN + 1];
    bool user_asked;  /* BTP_PROMPT opened from the device page, not by the Hub */
    char host_addr[18];
    char pin[BTP_PIN_MAX + 1];
    uint8_t pending_op;        /* the request in flight, 0xFF none */
    int tries;
    uint64_t sent_ms;          /* the last request went out */
    uint64_t heard_ms;         /* the Hub last answered */
    uint64_t start_ms;         /* the START request went out */
    remote_str_id_t error;
    ui_view_t return_view;
} s_bt;

/* ui_btpair_on_status runs on the RF thread, everything else on the UI thread */
static pthread_mutex_t s_bt_lock = PTHREAD_MUTEX_INITIALIZER;

static bool is_bdr(void) { return s_bt.profile == RF_BTP_PROFILE_BDR; }

static const char *dev_name_of(int i) {
    return (i >= 0 && i < g_rf_device_count) ? g_rf_devices[i].name : "";
}

static void set_state(btp_state_t st) {
    s_bt.state = st;
    s_bt.sel = 0;
    g_screen_dirty = true;
}

static void send_locked(uint8_t op) {
    uint64_t now = get_monotonic_ms();
    s_bt.pending_op = op;
    s_bt.tries = 1;
    s_bt.sent_ms = now;
    if (op != RF_BTP_OP_QUERY) s_bt.heard_ms = now;
    const char *dev = (s_bt.dev >= 0 && s_bt.dev < g_rf_device_count) ? g_rf_devices[s_bt.dev].id : "";
    rf_send_bt_pair_request(op, s_bt.profile, dev, s_bt.pin);
}

bool ui_btpair_active(void) {
    pthread_mutex_lock(&s_bt_lock);
    bool active = s_bt.state != BTP_CLOSED;
    pthread_mutex_unlock(&s_bt_lock);
    return active;
}

void ui_btpair_open(void) {
    pthread_mutex_lock(&s_bt_lock);
    memset(&s_bt, 0, sizeof(s_bt));
    s_bt.pending_op = 0xFF;
    s_bt.dev = -1;
    s_bt.return_view = g_current_view;
    set_state(BTP_PROFILE);
    pthread_mutex_unlock(&s_bt_lock);
}

static void close_locked(void) {
    if (s_bt.state == BTP_CLOSED) return;
    /* a pairing still open must not stay open behind a closed screen */
    if (s_bt.state == BTP_STARTING || s_bt.state == BTP_OPEN || s_bt.state == BTP_PIN) {
        rf_send_bt_pair_request(RF_BTP_OP_STOP, s_bt.profile, "", "");
    }
    s_bt.state = BTP_CLOSED;
    g_current_view = s_bt.return_view;
    g_screen_dirty = true;
}

void ui_btpair_close(void) {
    pthread_mutex_lock(&s_bt_lock);
    close_locked();
    pthread_mutex_unlock(&s_bt_lock);
}

static bool name_has(const char *name, const char *what) {
    size_t n = strlen(what);
    for (const char *p = name; *p; p++) {
        if (strncasecmp(p, what, n) == 0) return true;
    }
    return false;
}

/* The device a PS3 pairing is most likely for: one named like a PlayStation */
static int guess_device(void) {
    for (int i = 0; i < g_rf_device_count; i++) {
        const char *n = g_rf_devices[i].name;
        if (s_bt.profile == RF_BTP_PROFILE_PS3 ? (name_has(n, "PS3") || name_has(n, "PlayStation")) : false) return i;
    }
    return 0;
}

/* RF_BTP_PROMPT: open the screen on the device the Hub names, unless a pairing already runs */
static void prompt_locked(const uint8_t *p) {
    btp_state_t st = s_bt.state;
    if (st == BTP_STARTING || st == BTP_OPEN || st == BTP_PIN || st == BTP_STOPPING || st == BTP_PAIRED) return;
    if (st == BTP_CLOSED) {
        memset(&s_bt, 0, sizeof(s_bt));
        s_bt.pending_op = 0xFF;
        s_bt.return_view = g_current_view;
    }
    char id[7];
    memcpy(id, &p[4], 6);
    id[6] = '\0';
    s_bt.profile = p[1] == RF_BTP_PROFILE_KEYBOARD ? RF_BTP_PROFILE_KEYBOARD : RF_BTP_PROFILE_PS3;
    s_bt.dev = -1;
    for (int i = 0; i < g_rf_device_count; i++) {
        if (id[0] && strcmp(g_rf_devices[i].id, id) == 0) { s_bt.dev = i; break; }
    }
    char name[RF_BTP_NAME_LEN + 1];
    memcpy(name, &p[RF_BTP_NAME_OFF], RF_BTP_NAME_LEN);
    name[RF_BTP_NAME_LEN] = '\0';
    snprintf(s_bt.host_name, sizeof(s_bt.host_name), "%s", name[0] ? name : dev_name_of(s_bt.dev));
    set_state(BTP_PROMPT);
}

/* A device the Hub controls over Bluetooth, by what the remote knows of it: its name or icon */
static bool has_word(const char *s, const char *w) {
    size_t n = strlen(w);
    for (; *s; s++) {
        if (strncasecmp(s, w, n) == 0) return true;
    }
    return false;
}

bool ui_btpair_device_is_bt(int dev) {
    if (dev < 0 || dev >= g_rf_device_count) return false;
    const char *keys[] = { "playstation", "ps3" };
    for (size_t i = 0; i < sizeof(keys) / sizeof(keys[0]); i++) {
        if (has_word(g_rf_devices[dev].name, keys[i]) || has_word(g_rf_devices[dev].icon, keys[i])) return true;
    }
    return false;
}

/* An installed pairing app takes the place of this screen, on the device page and for the Hub's
 * prompt. Never with s_bt_lock held: the app runtime draws (and asks ui_btpair_active) under
 * its own lock. */
static bool open_app(uint8_t profile, const char *dev_id) {
    bool ps3 = profile == RF_BTP_PROFILE_PS3;
    char args[24];
    snprintf(args, sizeof(args), "%s:%.6s", ps3 ? "ps3" : "keyboard", dev_id);
    return remote_plugin_app_open_for("bt.pair", ps3 ? RPKG_BT_PS3 : RPKG_BT_KEYBOARD, args);
}

/* From the device page: the same screen as the Hub's prompt, for that device */
void ui_btpair_open_for(int dev) {
    if (!ui_btpair_active() && open_app(RF_BTP_PROFILE_PS3, g_rf_devices[dev].id)) return;
    pthread_mutex_lock(&s_bt_lock);
    if (s_bt.state == BTP_CLOSED) {
        uint8_t p[RF_BTP_NAME_OFF + RF_BTP_NAME_LEN] = {0};
        p[0] = RF_BTP_PROMPT;
        p[1] = RF_BTP_PROFILE_PS3;
        memcpy(&p[4], g_rf_devices[dev].id, strnlen(g_rf_devices[dev].id, 6));
        prompt_locked(p);
        s_bt.user_asked = true;
    }
    pthread_mutex_unlock(&s_bt_lock);
}

/* RF_MSG_BT_PAIR_STATUS from the Hub, on the RF thread */
void ui_btpair_on_status(const rf_frame_t *f) {
    const uint8_t *p = f->payload;
    if (p[0] == RF_BTP_PROMPT && !ui_btpair_active()) {
        char id[7] = { 0 };
        memcpy(id, &p[4], 6);
        if (id[0] && open_app(p[1], id)) return;
    }
    pthread_mutex_lock(&s_bt_lock);
    if (p[0] == RF_BTP_PROMPT) {
        prompt_locked(p);
        pthread_mutex_unlock(&s_bt_lock);
        return;
    }
    if (s_bt.state == BTP_CLOSED || s_bt.state == BTP_PROFILE || s_bt.state == BTP_DEVICE) {
        pthread_mutex_unlock(&s_bt_lock);
        return;
    }
    uint8_t op = p[3] ? (uint8_t)(p[3] - 1) : 0xFF;
    s_bt.heard_ms = get_monotonic_ms();
    if (op == s_bt.pending_op) s_bt.pending_op = 0xFF;
    char name[RF_BTP_NAME_LEN + 1];
    memcpy(name, &p[RF_BTP_NAME_OFF], RF_BTP_NAME_LEN);
    name[RF_BTP_NAME_LEN] = '\0';
    const uint8_t *a = &p[4];
    bool has_addr = a[0] | a[1] | a[2] | a[3] | a[4] | a[5];

    switch (p[0]) {
        case RF_BTP_OPEN:
            s_bt.secs_left = (uint16_t)(p[1] | (p[2] << 8));
            /* from STARTING; from PIN after the code went out, or when the host gave up asking */
            if (s_bt.state == BTP_STARTING || s_bt.state == BTP_PIN) set_state(BTP_OPEN);
            g_screen_dirty = true;
            break;
        case RF_BTP_PIN_WAIT:
            if (s_bt.state != BTP_PIN && s_bt.state != BTP_STOPPING) {
                snprintf(s_bt.host_name, sizeof(s_bt.host_name), "%s", name[0] ? name : "The host");
                s_bt.pin[0] = '\0';
                set_state(BTP_PIN);
            }
            break;
        case RF_BTP_PAIRED:
            snprintf(s_bt.host_name, sizeof(s_bt.host_name), "%s", name[0] ? name : "the host");
            if (has_addr) {
                snprintf(s_bt.host_addr, sizeof(s_bt.host_addr), "%02X:%02X:%02X:%02X:%02X:%02X", a[0], a[1], a[2], a[3],
                         a[4], a[5]);
            }
            set_state(BTP_PAIRED);
            break;
        case RF_BTP_OFF:
            if (s_bt.state == BTP_STOPPING) close_locked();
            /* right after START the Hub may not show pairing yet: it ended only when it stays off */
            else if (s_bt.state == BTP_STARTING) {
                if (ms_since(s_bt.heard_ms, s_bt.start_ms) >= 5000) set_state(BTP_ENDED);
            } else if (s_bt.state != BTP_PAIRED) set_state(BTP_ENDED);
            break;
        case RF_BTP_NO_BT:
            s_bt.error = STR_BTP_NO_BT;
            set_state(BTP_ERROR);
            break;
        default:
            if (s_bt.state == BTP_STOPPING) { close_locked(); break; }
            s_bt.error = STR_BTP_FAILED;
            set_state(BTP_ERROR);
            break;
    }
    pthread_mutex_unlock(&s_bt_lock);
}

/* Main loop: resends, the state asked for while pairing shows, and a Hub that went silent */
void ui_btpair_tick(uint64_t now) {
    pthread_mutex_lock(&s_bt_lock);
    bool live = s_bt.state == BTP_STARTING || s_bt.state == BTP_OPEN || s_bt.state == BTP_PIN || s_bt.state == BTP_STOPPING;
    if (live) {
        if (ms_since(now, s_bt.heard_ms) >= BTP_SILENT_MS) {
            if (s_bt.state == BTP_STOPPING) close_locked();
            else {
                s_bt.error = STR_LINK_HUB_SILENT;
                set_state(BTP_ERROR);
            }
        } else if (s_bt.pending_op != 0xFF && s_bt.pending_op != RF_BTP_OP_QUERY) {
            if (ms_since(now, s_bt.sent_ms) >= BTP_RETRY_MS && s_bt.tries < BTP_TRIES) {
                s_bt.tries++;
                s_bt.sent_ms = now;
                const char *dev = (s_bt.dev >= 0 && s_bt.dev < g_rf_device_count) ? g_rf_devices[s_bt.dev].id : "";
                rf_send_bt_pair_request(s_bt.pending_op, s_bt.profile, dev, s_bt.pin);
            }
        } else if (ms_since(now, s_bt.sent_ms) >= BTP_POLL_MS && s_bt.state != BTP_STOPPING) {
            send_locked(RF_BTP_OP_QUERY);
        }
        /* the countdown between answers */
        static uint64_t s_last_sec;
        if (s_bt.state == BTP_OPEN && ms_since(now, s_last_sec) >= 1000) {
            s_last_sec = now;
            if (s_bt.secs_left > 0) s_bt.secs_left--;
            g_screen_dirty = true;
        }
    }
    pthread_mutex_unlock(&s_bt_lock);
}

/* ── Drawing ── */

static void draw_cell(int x, int y, int w, const char *label, bool sel, uint16_t text) {
    ui_key(x, y, w, SETTINGS_ACTION_H, sel, ui_panel_pressed(x, y, w, SETTINGS_ACTION_H));
    ui_label(x + 4, y, w - 8, SETTINGS_ACTION_H, label, &g_font_title, text, true);
}

static void draw_line(int y, const char *text, uint16_t color) {
    ui_label(14, y, FB_WIDTH - 28, 28, text, &g_font_main, color, false);
}

static int profile_y(int i) {
    return BTP_PROFILE_Y + i * (SETTINGS_ACTION_H + SETTINGS_ACTION_GAP);
}

/* Keep instructions legible at XL, including the last step of the PS3 menu. */
static void draw_hints(int y, uint16_t text, uint16_t accent) {
    bool ps3 = s_bt.profile == RF_BTP_PROFILE_PS3;
    draw_line(y, tr(ps3 ? STR_BTP_PS3_HINT1 : STR_BTP_KBD_HINT1), text);
    draw_line(y + 28, tr(ps3 ? STR_BTP_PS3_HINT2 : STR_BTP_KBD_HINT2), text);
    draw_line(y + 56, tr(ps3 ? STR_BTP_PS3_HINT3 : STR_BTP_KBD_HINT3), accent);
}

/* The bottom buttons of a state: n of them side by side */
static int bottom_cell_x(int i, int n) { return 12 + i * ((FB_WIDTH - 24 + SETTINGS_ACTION_GAP) / n); }
static int bottom_cell_w(int n) { return (FB_WIDTH - 24 + SETTINGS_ACTION_GAP) / n - SETTINGS_ACTION_GAP; }

static const char *dev_name(void) {
    return (s_bt.dev >= 0 && s_bt.dev < g_rf_device_count) ? g_rf_devices[s_bt.dev].name : "";
}

void render_btpair(void) {
    /* The heading checks whether a panel is active, which takes s_bt_lock. */
    ui_clear_panel();
    ui_back_heading(tr(STR_BT_PAIRING), FB_WIDTH);
    pthread_mutex_lock(&s_bt_lock);
    int y = SETTINGS_LIST_Y + 6;
    char buf[80];
    switch (s_bt.state) {
        case BTP_PROFILE: {
            const remote_str_id_t profiles[] = { STR_BTP_PS3, STR_BTP_KEYBOARD, STR_BTP_BDR };
            draw_line(y, tr(STR_BTP_PAIR_AS), RGB_TEXT_MUTED);
            for (int i = 0; i < 3; i++)
                draw_cell(12, profile_y(i), FB_WIDTH - 24, tr(profiles[i]), s_bt.sel == i, RGB_WHITE);
            break;
        }
        case BTP_DEVICE: {
            draw_line(y, tr(STR_BTP_FOR_DEVICE), RGB_TEXT_MUTED);
            if (g_rf_device_count <= 0) {
                draw_line(BTP_LIST_Y + 8, tr(STR_BTP_NO_DEVICES), RGB_YELLOW);
                break;
            }
            for (int r = 0; r < BTP_LIST_ROWS && s_bt.top + r < g_rf_device_count; r++) {
                int i = s_bt.top + r, ry = BTP_LIST_Y + r * BTP_ROW_H;
                bool down = ui_panel_pressed(0, ry, FB_WIDTH, BTP_ROW_H);
                ui_row(8, ry, FB_WIDTH - 16, BTP_ROW_H, i == s_bt.sel, down, false);
                ui_label(16, ry, FB_WIDTH - 32, BTP_ROW_H, g_rf_devices[i].name, &g_font_main, RGB_WHITE, false);
            }
            list_geom_t list = { .y = BTP_LIST_Y, .view_h = BTP_ROW_H * BTP_LIST_ROWS,
                                 .total_h = BTP_ROW_H * g_rf_device_count };
            render_scroll_thumb(&list, s_bt.top * BTP_ROW_H);
            break;
        }
        case BTP_STARTING:
        case BTP_STOPPING:
            draw_line(y, tr(STR_BTP_STARTING), RGB_TEXT_MUTED);
            draw_line(y + 38, dev_name(), RGB_WHITE);
            break;
        case BTP_OPEN: {
            if (is_bdr()) {
                snprintf(buf, sizeof(buf), tr(STR_BTP_BDR_SEARCH), s_bt.secs_left);
                draw_line(y, buf, RGB_TEAL);
                fb_fill_rect(14, y + 47, FB_WIDTH - 28, 1, RGB_DIVIDER);
                draw_line(y + 66, tr(STR_BTP_BDR_HINT1), RGB_TEXT_MUTED);
                draw_line(y + 94, tr(STR_BTP_BDR_HINT2), RGB_TEXT_MUTED);
                draw_line(y + 122, tr(STR_BTP_BDR_HINT3), RGB_YELLOW);
                break;
            }
            snprintf(buf, sizeof(buf), tr(STR_BTP_OPEN_LEFT), s_bt.secs_left / 60, s_bt.secs_left % 60);
            draw_line(y, buf, RGB_TEAL);
            draw_line(y + 33, dev_name(), RGB_WHITE);
            fb_fill_rect(14, y + 73, FB_WIDTH - 28, 1, RGB_DIVIDER);
            draw_hints(y + 86, RGB_TEXT_MUTED, RGB_YELLOW);
            draw_cell(12, SETTINGS_BOTTOM_Y, FB_WIDTH - 24, tr(STR_BTP_STOP), true, RGB_RED);
            break;
        }
        case BTP_PIN: {
            snprintf(buf, sizeof(buf), tr(STR_BTP_PIN_ASK), s_bt.host_name);
            ui_label(14, y, FB_WIDTH - 28, 44, buf, &g_font_main, RGB_YELLOW, false);
            draw_line(y + 46, tr(STR_BTP_PIN_TYPE), RGB_TEXT_MUTED);
            int boxy = y + 80;
            fb_fill_rect(12, boxy, FB_WIDTH - 24, 40, RGB_CARD);
            fb_draw_rect(12, boxy, FB_WIDTH - 24, 40, RGB_TEAL);
            ui_label(16, boxy, FB_WIDTH - 32, 40, s_bt.pin[0] ? s_bt.pin : "_", &g_font_title, RGB_WHITE, true);
            int n = 2, w = bottom_cell_w(n);
            draw_cell(bottom_cell_x(0, n), SETTINGS_BOTTOM_Y - SETTINGS_ACTION_H - SETTINGS_ACTION_GAP, w, tr(STR_BTP_SEND), s_bt.sel == 0, RGB_GREEN);
            draw_cell(bottom_cell_x(1, n), SETTINGS_BOTTOM_Y - SETTINGS_ACTION_H - SETTINGS_ACTION_GAP, w, tr(STR_BTP_CLEAR), s_bt.sel == 1, RGB_WHITE);
            draw_cell(12, SETTINGS_BOTTOM_Y, FB_WIDTH - 24, tr(STR_BTP_STOP), s_bt.sel == 2, RGB_RED);
            break;
        }
        case BTP_PAIRED:
            if (is_bdr()) snprintf(buf, sizeof(buf), "%s", tr(STR_BTP_BDR_PAIRED));
            else snprintf(buf, sizeof(buf), tr(STR_BTP_PAIRED), s_bt.host_name);
            ui_label(14, y, FB_WIDTH - 28, 48, buf, &g_font_main, RGB_GREEN, false);
            if (s_bt.host_addr[0]) draw_line(y + 56, s_bt.host_addr, RGB_TEXT_MUTED);
            draw_line(y + 94, is_bdr() ? tr(STR_BTP_BDR_KEYS) : dev_name(), RGB_WHITE);
            draw_cell(12, SETTINGS_BOTTOM_Y, FB_WIDTH - 24, tr(STR_BTP_DONE), true, RGB_WHITE);
            break;
        case BTP_PROMPT: {
            snprintf(buf, sizeof(buf), tr(s_bt.user_asked ? STR_BTP_PROMPT_USER : STR_BTP_PROMPT1),
                     s_bt.host_name[0] ? s_bt.host_name : "PS3");
            ui_label(14, y, FB_WIDTH - 28, 36, buf, &g_font_main, RGB_YELLOW, false);
            draw_line(y + 36, tr(STR_BTP_PROMPT2), RGB_TEXT_MUTED);
            draw_line(y + 64, tr(STR_BTP_PROMPT3), RGB_TEXT_MUTED);
            fb_fill_rect(14, y + 95, FB_WIDTH - 28, 1, RGB_DIVIDER);
            draw_hints(y + 100, RGB_WHITE, RGB_TEAL);
            int n = 2, w = bottom_cell_w(n);
            draw_cell(bottom_cell_x(0, n), SETTINGS_BOTTOM_Y, w, tr(STR_BTP_PAIR_NOW), s_bt.sel == 0, RGB_GREEN);
            draw_cell(bottom_cell_x(1, n), SETTINGS_BOTTOM_Y, w, tr(STR_BTP_NOT_NOW), s_bt.sel == 1, RGB_WHITE);
            break;
        }
        case BTP_ENDED:
        case BTP_ERROR: {
            draw_line(y, s_bt.state == BTP_ENDED ? tr(is_bdr() ? STR_BTP_BDR_NONE : STR_BTP_ENDED) : tr(s_bt.error),
                      s_bt.state == BTP_ENDED ? RGB_YELLOW : RGB_RED);
            draw_line(y + 38, dev_name(), RGB_WHITE);
            int n = 2, w = bottom_cell_w(n);
            draw_cell(bottom_cell_x(0, n), SETTINGS_BOTTOM_Y, w, tr(STR_BTP_RETRY), s_bt.sel == 0, RGB_WHITE);
            draw_cell(bottom_cell_x(1, n), SETTINGS_BOTTOM_Y, w, tr(STR_BTP_DONE), s_bt.sel == 1, RGB_WHITE);
            break;
        }
        default:
            break;
    }
    pthread_mutex_unlock(&s_bt_lock);
}

/* ── Actions ── */

static void start_locked(void) {
    s_bt.pin[0] = '\0';
    s_bt.host_name[0] = s_bt.host_addr[0] = '\0';
    s_bt.secs_left = is_bdr() ? 10 : 180;
    set_state(BTP_STARTING);
    send_locked(RF_BTP_OP_START);
    s_bt.start_ms = s_bt.sent_ms;
}

static void stop_locked(void) {
    set_state(BTP_STOPPING);
    send_locked(RF_BTP_OP_STOP);
}

static void pick_profile_locked(int i) {
    if (i == 2) { /* a real BD Remote: no device, the search starts at once */
        s_bt.profile = RF_BTP_PROFILE_BDR;
        s_bt.dev = -1;
        start_locked();
        return;
    }
    s_bt.profile = i == 0 ? RF_BTP_PROFILE_PS3 : RF_BTP_PROFILE_KEYBOARD;
    set_state(BTP_DEVICE);
    s_bt.sel = guess_device();
    s_bt.top = s_bt.sel >= BTP_LIST_ROWS ? s_bt.sel - BTP_LIST_ROWS + 1 : 0;
}

static void pick_device_locked(int i) {
    if (i < 0 || i >= g_rf_device_count) return;
    s_bt.dev = i;
    start_locked();
}

static void pin_send_locked(void) {
    if (!s_bt.pin[0]) return;
    send_locked(RF_BTP_OP_PIN);
}

/* OK on the selected button of the state */
static void activate_locked(int sel) {
    switch (s_bt.state) {
        case BTP_PROFILE: pick_profile_locked(sel); break;
        case BTP_DEVICE: pick_device_locked(sel); break;
        case BTP_OPEN: stop_locked(); break;
        case BTP_PIN:
            if (sel == 0) pin_send_locked();
            else if (sel == 1) s_bt.pin[0] = '\0';
            else stop_locked();
            break;
        case BTP_PAIRED: close_locked(); break;
        case BTP_PROMPT:
            if (sel != 0) close_locked();
            else if (s_bt.dev >= 0) start_locked();
            else { /* the Hub named a device this remote does not have: let the user pick */
                set_state(BTP_DEVICE);
                s_bt.sel = guess_device();
                s_bt.top = s_bt.sel >= BTP_LIST_ROWS ? s_bt.sel - BTP_LIST_ROWS + 1 : 0;
            }
            break;
        case BTP_ENDED:
        case BTP_ERROR:
            if (sel == 0 && (s_bt.dev >= 0 || is_bdr())) start_locked();
            else close_locked();
            break;
        default: break;
    }
}

static int buttons_of_state(void) {
    switch (s_bt.state) {
        case BTP_PROFILE: return 3;
        case BTP_DEVICE: return g_rf_device_count;
        case BTP_PIN: return 3;
        case BTP_ENDED: case BTP_ERROR: case BTP_PROMPT: return 2;
        case BTP_OPEN: case BTP_PAIRED: return 1;
        default: return 0;
    }
}

static void move_locked(int d) {
    int n = buttons_of_state();
    if (n <= 0) return;
    int sel = s_bt.sel + d;
    if (sel < 0) sel = 0;
    if (sel >= n) sel = n - 1;
    s_bt.sel = sel;
    if (s_bt.state == BTP_DEVICE) {
        if (sel < s_bt.top) s_bt.top = sel;
        if (sel >= s_bt.top + BTP_LIST_ROWS) s_bt.top = sel - BTP_LIST_ROWS + 1;
    }
}

/* Back: one step back while picking, else close (which stops an open pairing) */
static void back_locked(void) {
    if (s_bt.state == BTP_DEVICE) {
        set_state(BTP_PROFILE);
        s_bt.sel = s_bt.profile == RF_BTP_PROFILE_PS3 ? 0 : 1;
    } else {
        close_locked();
    }
}

/* The digit of a number key, or 0 */
static char key_digit(int code) {
    uint16_t rf = linux_to_harmony_rf_key(code);
    if (rf >= 0x001E && rf <= 0x0026) return (char)('1' + (rf - 0x001E));
    if (rf == 0x0027) return '0';
    return 0;
}

bool ui_btpair_handle_key(int code) {
    bool handled = true;
    pthread_mutex_lock(&s_bt_lock);
    char digit = s_bt.state == BTP_PIN ? key_digit(code) : 0;
    if (digit) {
        size_t n = strlen(s_bt.pin);
        if (n < BTP_PIN_MAX) { s_bt.pin[n] = digit; s_bt.pin[n + 1] = '\0'; }
    } else {
        switch (code) {
            case 105: case 103: case 78: move_locked(-1); break;  /* left, up, rocker */
            case 106: case 108: case 74: move_locked(1); break;   /* right, down, rocker */
            case 28: case 352: case 148:                          /* OK (KEY_ENTER, KEY_OK), KEY_PROG1 */
                activate_locked(s_bt.sel);
                break;
            case 14:                                              /* KEY_BACKSPACE (Clear) */
                if (s_bt.state == BTP_PIN && s_bt.pin[0]) s_bt.pin[strlen(s_bt.pin) - 1] = '\0';
                break;
            case 158: case 202: case 174:                         /* Back, KEY_PROG3, Exit */
                back_locked();
                break;
            default:
                handled = false;
        }
    }
    pthread_mutex_unlock(&s_bt_lock);
    if (!handled) return false;
    g_screen_dirty = true;
    render_screen();
    return true;
}

/* A swipe shifts only the device picker. Keep the key selection on screen,
 * even at the last partial page. Never start pairing from a drag. */
bool ui_btpair_scroll(int dy) {
    pthread_mutex_lock(&s_bt_lock);
    int before = s_bt.top;
    if (s_bt.state == BTP_DEVICE && g_rf_device_count > BTP_LIST_ROWS) {
        int rows = (abs(dy) + BTP_ROW_H / 2) / BTP_ROW_H;
        if (rows < 1) rows = 1;
        if (rows > BTP_LIST_ROWS) rows = BTP_LIST_ROWS;
        s_bt.top += dy < 0 ? rows : -rows;
        if (s_bt.top < 0) s_bt.top = 0;
        if (s_bt.top > g_rf_device_count - BTP_LIST_ROWS) s_bt.top = g_rf_device_count - BTP_LIST_ROWS;
        if (s_bt.sel < s_bt.top) s_bt.sel = s_bt.top;
        if (s_bt.sel >= s_bt.top + BTP_LIST_ROWS) s_bt.sel = s_bt.top + BTP_LIST_ROWS - 1;
    }
    bool moved = s_bt.top != before;
    pthread_mutex_unlock(&s_bt_lock);
    return moved;
}

void ui_btpair_handle_tap(int x, int y) {
    pthread_mutex_lock(&s_bt_lock);
    if (y >= UI_CONTENT_Y && y < SETTINGS_LIST_Y) {
        back_locked();
    } else {
        switch (s_bt.state) {
            case BTP_PROFILE:
                for (int i = 0; i < 3; i++) {
                    int cy = profile_y(i);
                    if (y >= cy && y < cy + SETTINGS_ACTION_H) { s_bt.sel = i; activate_locked(i); break; }
                }
                break;
            case BTP_DEVICE:
                if (y >= BTP_LIST_Y) {
                    int i = s_bt.top + (y - BTP_LIST_Y) / BTP_ROW_H;
                    if (i < g_rf_device_count && (y - BTP_LIST_Y) / BTP_ROW_H < BTP_LIST_ROWS) { s_bt.sel = i; activate_locked(i); }
                }
                break;
            case BTP_PIN: {
                int ry = SETTINGS_BOTTOM_Y - SETTINGS_ACTION_H - SETTINGS_ACTION_GAP;
                if (y >= SETTINGS_BOTTOM_Y && y < SETTINGS_BOTTOM_Y + SETTINGS_ACTION_H) activate_locked(2);
                else if (y >= ry && y < ry + SETTINGS_ACTION_H) activate_locked(x < FB_WIDTH / 2 ? 0 : 1);
                break;
            }
            case BTP_ENDED:
            case BTP_ERROR:
            case BTP_PROMPT:
                if (y >= SETTINGS_BOTTOM_Y && y < SETTINGS_BOTTOM_Y + SETTINGS_ACTION_H) activate_locked(x < FB_WIDTH / 2 ? 0 : 1);
                break;
            case BTP_OPEN:
            case BTP_PAIRED:
                if (y >= SETTINGS_BOTTOM_Y && y < SETTINGS_BOTTOM_Y + SETTINGS_ACTION_H) activate_locked(0);
                break;
            default:
                break;
        }
    }
    pthread_mutex_unlock(&s_bt_lock);
    render_screen();
}
