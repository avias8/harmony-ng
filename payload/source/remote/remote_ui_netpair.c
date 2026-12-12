/* Add network device: the Hub's pairing session (pair_session.c, rf_netpair.c) on the screen.
 * The remote asks the Hub to search; the Hub sends the stage as RF_MSG_PAIR_STATUS and the
 * remote sends each step as RF_MSG_PAIR_INPUT: the device picked, the code shown on the TV
 * (typed on the on-screen keypad or the number keys), and whether the new device replaces the
 * old one in the activities the Hub suggests. Covers the content area like Help. */
#include "remote_ui.h"
#include "remote_fb.h"
#include "remote_rf.h"

#include <pthread.h>
#include <stdio.h>
#include <string.h>

#define NP_MAX_ITEMS     8
#define NP_PIN_MAX       8
#define NP_START_TRIES   3
#define NP_RETRY_MS      3000     /* resend the search until the Hub answers */
#define NP_SILENT_MS     120000   /* no word from the Hub in a stage that waits on it */
#define NP_DONE_MS       3000
#define NP_ERROR_MS      6000

#define NP_ROW_Y   (UI_CONTENT_Y + 64)
#define NP_ROW_H   34
#define NP_ROWS    5

/* the keypad: 1-9, delete, 0, OK */
#define NP_PAD_Y   (UI_CONTENT_Y + 96)
#define NP_PAD_GAP 6
#define NP_PAD_W   ((FB_WIDTH - 24 - 2 * NP_PAD_GAP) / 3)
#define NP_PAD_H   ((FB_HEIGHT - NP_PAD_Y - 8 - 3 * NP_PAD_GAP) / 4)

#define NP_BTN_Y (FB_HEIGHT - 60)
#define NP_BTN_H 48
#define NP_BTN_W ((FB_WIDTH - 24) / 2)

typedef enum { NP_OFF, NP_STARTING, NP_HUB } np_view_t;

static struct {
    np_view_t view;
    int stage;                     /* RF_PAIR_ST_* from the Hub */
    int pin_length;
    char device[24], text[24];
    char items[NP_MAX_ITEMS][21];  /* the candidates, or the activities to replace in */
    int n_items, item_kind;        /* RF_PAIR_PART_CAND or RF_PAIR_PART_ACT */
    int sel, top;
    char pin[NP_PIN_MAX + 1];
    int sent;                      /* a step went out: wait for the Hub's next stage */
    uint64_t since_ms;
    int tries;
} s_np;

/* ui_netpair_on_status runs on the RF thread, everything else on the UI thread */
static pthread_mutex_t s_np_lock = PTHREAD_MUTEX_INITIALIZER;

static void send_input(uint8_t kind, const uint8_t *data, int len) {
    uint8_t p[25] = { 0 };
    p[0] = kind;
    if (data && len > 0) memcpy(&p[1], data, len > 24 ? 24 : (size_t)len);
    rf_send_pair_input(p, 1 + len);
}

bool ui_netpair_active(void) {
    pthread_mutex_lock(&s_np_lock);
    bool a = s_np.view != NP_OFF;
    pthread_mutex_unlock(&s_np_lock);
    return a;
}

void ui_netpair_start(void) {
    pthread_mutex_lock(&s_np_lock);
    memset(&s_np, 0, sizeof(s_np));
    s_np.view = NP_STARTING;
    s_np.tries = 1;
    s_np.since_ms = get_monotonic_ms();
    send_input(RF_PAIR_IN_DISCOVER, NULL, 0);
    g_screen_dirty = true;
    pthread_mutex_unlock(&s_np_lock);
}

static void close_locked(bool cancel) {
    if (s_np.view == NP_OFF) return;
    if (cancel && s_np.stage != RF_PAIR_ST_DONE && s_np.stage != RF_PAIR_ST_ERROR && s_np.stage != RF_PAIR_ST_IDLE) {
        send_input(RF_PAIR_IN_CANCEL, NULL, 0);
    }
    s_np.view = NP_OFF;
    g_screen_dirty = true;
}

void ui_netpair_close(void) {
    pthread_mutex_lock(&s_np_lock);
    close_locked(true);
    pthread_mutex_unlock(&s_np_lock);
}

/* RF_MSG_PAIR_STATUS from the Hub, on the RF thread */
void ui_netpair_on_status(const rf_frame_t *f) {
    const uint8_t *p = f->payload;
    pthread_mutex_lock(&s_np_lock);
    if (s_np.view == NP_OFF) {
        pthread_mutex_unlock(&s_np_lock);
        return;
    }
    int stage = p[0];
    if (stage == RF_PAIR_ST_IDLE && s_np.view == NP_STARTING) {
        pthread_mutex_unlock(&s_np_lock); /* the session before ours ending */
        return;
    }
    if (stage != s_np.stage || s_np.view == NP_STARTING) {
        s_np.stage = stage;
        s_np.view = NP_HUB;
        s_np.sel = s_np.top = 0;
        s_np.sent = 0;
        if (stage != RF_PAIR_ST_PIN) s_np.pin[0] = '\0';
        if (stage == RF_PAIR_ST_CHOOSE || stage == RF_PAIR_ST_PAIRED) s_np.n_items = 0;
    }
    s_np.since_ms = get_monotonic_ms();
    s_np.pin_length = p[1] <= NP_PIN_MAX ? p[1] : 0;
    switch (p[2]) {
        case RF_PAIR_PART_HEAD:
            memcpy(s_np.device, &p[3], 22);
            s_np.device[22] = '\0';
            break;
        case RF_PAIR_PART_TEXT:
            memcpy(s_np.text, &p[3], 22);
            s_np.text[22] = '\0';
            break;
        case RF_PAIR_PART_CAND:
        case RF_PAIR_PART_ACT:
            if (p[3] < NP_MAX_ITEMS) {
                memcpy(s_np.items[p[3]], &p[5], 20);
                s_np.items[p[3]][20] = '\0';
                if (p[3] + 1 > s_np.n_items) s_np.n_items = p[3] + 1;
                s_np.item_kind = p[2];
            }
            break;
    }
    g_screen_dirty = true;
    pthread_mutex_unlock(&s_np_lock);
}

void ui_netpair_tick(uint64_t now) {
    static uint64_t last_frame_ms;
    pthread_mutex_lock(&s_np_lock);
    uint64_t age = ms_since(now, s_np.since_ms);
    bool busy = s_np.view == NP_STARTING || s_np.stage == RF_PAIR_ST_DISCOVERING || s_np.stage == RF_PAIR_ST_PAIRING ||
                s_np.stage == RF_PAIR_ST_APPLYING || s_np.sent;
    if (s_np.view != NP_OFF && busy && now - last_frame_ms >= 250) {
        last_frame_ms = now;
        g_screen_dirty = true; /* animate the bar */
    }
    if (s_np.view == NP_STARTING && age >= NP_RETRY_MS) {
        if (s_np.tries >= NP_START_TRIES) {
            s_np.view = NP_HUB;
            s_np.stage = RF_PAIR_ST_ERROR;
            snprintf(s_np.text, sizeof(s_np.text), "%s", tr(STR_LINK_HUB_SILENT));
            s_np.since_ms = now;
        } else {
            s_np.tries++;
            s_np.since_ms = now;
            send_input(RF_PAIR_IN_DISCOVER, NULL, 0);
        }
    } else if (s_np.view == NP_HUB) {
        if (s_np.stage == RF_PAIR_ST_DONE && age >= NP_DONE_MS) close_locked(false);
        else if ((s_np.stage == RF_PAIR_ST_ERROR || s_np.stage == RF_PAIR_ST_IDLE) && age >= NP_ERROR_MS) close_locked(false);
        else if (busy && age >= NP_SILENT_MS) {
            s_np.stage = RF_PAIR_ST_ERROR;
            snprintf(s_np.text, sizeof(s_np.text), "%s", tr(STR_LINK_HUB_SILENT));
            s_np.since_ms = now;
            g_screen_dirty = true;
        }
    }
    pthread_mutex_unlock(&s_np_lock);
}

/* ---- steps ---- */

static void pick_locked(int idx) {
    if (s_np.sent || idx < 0 || idx >= s_np.n_items) return;
    uint8_t b = (uint8_t)idx;
    send_input(RF_PAIR_IN_PICK, &b, 1);
    s_np.sent = 1;
    s_np.since_ms = get_monotonic_ms();
}

static void send_pin_locked(void) {
    if (s_np.sent || !s_np.pin[0]) return;
    send_input(RF_PAIR_IN_PIN, (const uint8_t *)s_np.pin, (int)strlen(s_np.pin));
    s_np.sent = 1;
    s_np.since_ms = get_monotonic_ms();
}

static void finish_locked(bool replace) {
    if (s_np.sent) return;
    uint8_t b = replace ? 1 : 0;
    send_input(RF_PAIR_IN_FINISH, &b, 1);
    s_np.sent = 1;
    s_np.since_ms = get_monotonic_ms();
}

static void pin_key_locked(int k) {  /* 0..9, 10 delete, 11 OK */
    if (s_np.stage != RF_PAIR_ST_PIN || s_np.sent) return;
    size_t n = strlen(s_np.pin);
    if (k == 10) {
        if (n) s_np.pin[n - 1] = '\0';
    } else if (k == 11) {
        send_pin_locked();
    } else if (n < NP_PIN_MAX) {
        s_np.pin[n] = (char)('0' + k);
        s_np.pin[n + 1] = '\0';
        if (s_np.pin_length > 0 && (int)n + 1 >= s_np.pin_length) send_pin_locked();
    }
}

/* ---- drawing ---- */

static void draw_line(int y, const char *text, uint16_t color, const font_aa_t *font) {
    char fit[64];
    fb_draw_text_aa(12, y, fb_fit_text_aa(fit, sizeof(fit), text, font, FB_WIDTH - 24), color, font);
}

static void draw_bar(int y) {
    int bar_w = FB_WIDTH - 24, pulse = 40;
    int pos = (int)((get_monotonic_ms() / 15) % (uint64_t)(bar_w - pulse));
    fb_draw_rect(12, y, bar_w, 8, RGB_CARD_BORDER);
    fb_fill_rect(12 + pos, y, pulse, 8, RGB_CYAN);
}

static void draw_box(int x, int y, int w, int h, const char *label, bool sel) {
    fb_fill_rect(x, y, w, h, sel ? RGB_CARD_SEL : RGB_CARD);
    if (sel) fb_draw_rect(x, y, w, h, RGB_TEAL);
    int tw = fb_text_width_aa(label, &g_font_title);
    fb_draw_text_aa(x + (w - tw) / 2, y + (h - 20) / 2, label, sel ? RGB_WHITE : RGB_TEXT_MUTED, &g_font_title);
}

static void pad_rect(int k, int *x, int *y) {  /* k: grid cell 0..11 */
    *x = 12 + (k % 3) * (NP_PAD_W + NP_PAD_GAP);
    *y = NP_PAD_Y + (k / 3) * (NP_PAD_H + NP_PAD_GAP);
}

static int cell_key(int cell) {  /* grid cell -> 0..9, 10 delete, 11 OK */
    static const int keys[12] = { 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 0, 11 };
    return keys[cell];
}

void render_netpair(void) {
    pthread_mutex_lock(&s_np_lock);
    int y = UI_CONTENT_Y;
    fb_fill_rect(0, y - 3, FB_WIDTH, FB_HEIGHT - y + 3, RGB_BG);
    fb_draw_text_aa(12, y + 8, tr(STR_NETPAIR_TITLE), RGB_WHITE, &g_font_title);
    if (s_np.device[0]) draw_line(y + 34, s_np.device, RGB_TEXT_MUTED, &g_font_main);
    fb_fill_rect(12, y + 56, FB_WIDTH - 24, 1, RGB_DIVIDER);

    int stage = s_np.view == NP_STARTING ? RF_PAIR_ST_DISCOVERING : s_np.stage;
    switch (stage) {
        case RF_PAIR_ST_DISCOVERING:
            draw_line(y + 80, tr(STR_NETPAIR_SEARCHING), RGB_WHITE, &g_font_main);
            draw_bar(y + 110);
            break;
        case RF_PAIR_ST_CHOOSE:
            if (s_np.n_items == 0) {
                draw_line(y + 80, tr(STR_NETPAIR_NONE), RGB_WHITE, &g_font_main);
                break;
            }
            for (int r = 0; r < NP_ROWS && s_np.top + r < s_np.n_items; r++) {
                int i = s_np.top + r, ry = NP_ROW_Y + r * NP_ROW_H;
                bool sel = i == s_np.sel;
                fb_fill_rect(8, ry, FB_WIDTH - 16, NP_ROW_H - 4, sel ? RGB_CARD_SEL : RGB_CARD);
                if (sel) fb_draw_rect(8, ry, FB_WIDTH - 16, NP_ROW_H - 4, RGB_TEAL);
                char fit[48];
                fb_draw_text_aa(16, ry + 6, fb_fit_text_aa(fit, sizeof(fit), s_np.items[i], &g_font_main, FB_WIDTH - 32),
                                sel ? RGB_WHITE : RGB_TEXT_MUTED, &g_font_main);
            }
            if (s_np.sent) draw_bar(FB_HEIGHT - 16);
            break;
        case RF_PAIR_ST_PAIRING:
        case RF_PAIR_ST_APPLYING:
            draw_line(y + 80, tr(stage == RF_PAIR_ST_APPLYING ? STR_NETPAIR_SAVING : STR_NETPAIR_CONNECTING), RGB_WHITE, &g_font_main);
            draw_bar(y + 110);
            break;
        case RF_PAIR_ST_PIN: {
            draw_line(y + 62, tr(STR_NETPAIR_ENTER_CODE), RGB_CYAN, &g_font_main);
            /* the digits typed, and a slot for each still to come */
            char shown[2 * NP_PIN_MAX + 2] = { 0 };
            int n = (int)strlen(s_np.pin), want = s_np.pin_length > n ? s_np.pin_length : n;
            for (int i = 0, o = 0; i < want && o < (int)sizeof(shown) - 2; i++) {
                shown[o++] = i < n ? s_np.pin[i] : '_';
                shown[o++] = ' ';
            }
            int tw = fb_text_width_aa(shown, &g_font_title);
            fb_draw_text_aa((FB_WIDTH - tw) / 2, y + 84, shown, RGB_WHITE, &g_font_title);
            for (int c = 0; c < 12; c++) {
                int x, py, k = cell_key(c);
                pad_rect(c, &x, &py);
                char lbl[4];
                if (k == 10) snprintf(lbl, sizeof(lbl), "<");
                else if (k == 11) snprintf(lbl, sizeof(lbl), "OK");
                else snprintf(lbl, sizeof(lbl), "%d", k);
                draw_box(x, py, NP_PAD_W, NP_PAD_H, lbl, c == s_np.sel);
            }
            break;
        }
        case RF_PAIR_ST_CONFIRM:
        case RF_PAIR_ST_LISTEN:
            draw_line(y + 80, tr(STR_NETPAIR_CONFIRM), RGB_CYAN, &g_font_main);
            if (s_np.text[0]) draw_line(y + 106, s_np.text, RGB_TEXT_MUTED, &g_font_main);
            draw_bar(y + 134);
            break;
        case RF_PAIR_ST_PAIRED:
            if (s_np.n_items == 0) {
                draw_line(y + 70, tr(STR_NETPAIR_NO_ACTS), RGB_TEXT_MUTED, &g_font_main);
                draw_box(12, NP_BTN_Y, FB_WIDTH - 24, NP_BTN_H, tr(STR_NETPAIR_SKIP), true);
            } else {
                draw_line(y + 64, tr(STR_NETPAIR_REPLACE_IN), RGB_CYAN, &g_font_main);
                for (int i = 0; i < s_np.n_items && i < 5; i++) draw_line(y + 90 + i * 24, s_np.items[i], RGB_WHITE, &g_font_main);
                draw_box(8, NP_BTN_Y, NP_BTN_W, NP_BTN_H, tr(STR_NETPAIR_APPLY), s_np.sel == 0);
                draw_box(FB_WIDTH - 8 - NP_BTN_W, NP_BTN_Y, NP_BTN_W, NP_BTN_H, tr(STR_NETPAIR_SKIP), s_np.sel == 1);
            }
            if (s_np.sent) draw_bar(NP_BTN_Y - 14);
            break;
        case RF_PAIR_ST_DONE:
            draw_line(y + 80, tr(STR_NETPAIR_DONE), RGB_GREEN, &g_font_title);
            if (s_np.text[0]) draw_line(y + 110, s_np.text, RGB_TEXT_MUTED, &g_font_main);
            break;
        case RF_PAIR_ST_ERROR:
        case RF_PAIR_ST_IDLE:
        default:
            draw_line(y + 80, tr(STR_NETPAIR_FAILED), RGB_RED, &g_font_title);
            if (s_np.text[0]) draw_line(y + 110, s_np.text, RGB_TEXT_MUTED, &g_font_main);
            break;
    }
    pthread_mutex_unlock(&s_np_lock);
}

/* ---- keys and taps ---- */

/* Keys while the screen shows; returns false for keys it leaves alone, such as volume */
bool ui_netpair_handle_key(int code) {
    bool handled = true;
    pthread_mutex_lock(&s_np_lock);
    int stage = s_np.view == NP_HUB ? s_np.stage : -1;
    /* the number keys (KEY_1..KEY_9 = 2..10, KEY_0 = 11) */
    if (stage == RF_PAIR_ST_PIN && code >= 2 && code <= 11) {
        pin_key_locked(code == 11 ? 0 : code - 1);
    } else if (stage == RF_PAIR_ST_PIN && code == 14) {  /* KEY_BACKSPACE */
        pin_key_locked(10);
    } else {
        switch (code) {
            case 103: case 108:  /* up, down */
                if (stage == RF_PAIR_ST_CHOOSE && s_np.n_items) {
                    s_np.sel = (s_np.sel + (code == 108 ? 1 : s_np.n_items - 1)) % s_np.n_items;
                    if (s_np.sel < s_np.top) s_np.top = s_np.sel;
                    if (s_np.sel >= s_np.top + NP_ROWS) s_np.top = s_np.sel - NP_ROWS + 1;
                } else if (stage == RF_PAIR_ST_PIN) {
                    s_np.sel = (s_np.sel + (code == 108 ? 3 : 9)) % 12;
                } else {
                    handled = false;
                }
                break;
            case 105: case 106:  /* left, right */
                if (stage == RF_PAIR_ST_PIN) s_np.sel = (s_np.sel + (code == 106 ? 1 : 11)) % 12;
                else if (stage == RF_PAIR_ST_PAIRED) s_np.sel = !s_np.sel;
                else handled = false;
                break;
            case 28: case 352: case 148:  /* OK */
                if (stage == RF_PAIR_ST_CHOOSE) pick_locked(s_np.sel);
                else if (stage == RF_PAIR_ST_PIN) pin_key_locked(cell_key(s_np.sel));
                else if (stage == RF_PAIR_ST_PAIRED) finish_locked(s_np.n_items > 0 && s_np.sel == 0);
                else if (stage == RF_PAIR_ST_DONE || stage == RF_PAIR_ST_ERROR) close_locked(false);
                break;
            case 158: case 202: case 174:  /* Back, KEY_PROG3, Exit */
                if (stage == RF_PAIR_ST_PIN && s_np.pin[0] && !s_np.sent) pin_key_locked(10);
                else close_locked(true);
                break;
            default:
                handled = false;
        }
    }
    pthread_mutex_unlock(&s_np_lock);
    if (!handled) return false;
    g_screen_dirty = true;
    render_screen();
    return true;
}

void ui_netpair_handle_tap(int x, int y) {
    pthread_mutex_lock(&s_np_lock);
    int stage = s_np.view == NP_HUB ? s_np.stage : -1;
    if (stage == RF_PAIR_ST_DONE || stage == RF_PAIR_ST_ERROR) {
        close_locked(false);
    } else if (stage == RF_PAIR_ST_CHOOSE && y >= NP_ROW_Y) {
        int r = (y - NP_ROW_Y) / NP_ROW_H;
        if (r < NP_ROWS) {
            s_np.sel = s_np.top + r;
            pick_locked(s_np.sel);
        }
    } else if (stage == RF_PAIR_ST_PIN) {
        for (int c = 0; c < 12; c++) {
            int cx, cy;
            pad_rect(c, &cx, &cy);
            if (x >= cx && x < cx + NP_PAD_W && y >= cy && y < cy + NP_PAD_H) {
                s_np.sel = c;
                pin_key_locked(cell_key(c));
            }
        }
    } else if (stage == RF_PAIR_ST_PAIRED && y >= NP_BTN_Y && y < NP_BTN_Y + NP_BTN_H) {
        if (s_np.n_items == 0) finish_locked(false);
        else if (x < FB_WIDTH / 2) finish_locked(true);
        else finish_locked(false);
    }
    g_screen_dirty = true;
    pthread_mutex_unlock(&s_np_lock);
    render_screen();
}
