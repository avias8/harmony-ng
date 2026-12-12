/* A pairing prompt over the current device controls. The Hub resolves the
 * saved ID, asks the plugin to pair, and saves in place after confirmation. */
#include "remote_ui.h"
#include "remote_fb.h"
#include "remote_rf.h"

#include <pthread.h>
#include <stdio.h>
#include <string.h>

#define NP_PIN_MAX       8
#define NP_START_TRIES   3
#define NP_RETRY_MS      3000     /* retry the request until the Hub answers */
#define NP_SILENT_MS     120000   /* no word from the Hub in a stage that waits on it */
#define NP_DONE_MS       3000
#define NP_ERROR_MS      6000

/* the keypad: 1-9, delete, 0, OK */
#define NP_PAD_Y   (UI_CONTENT_Y + 96)
#define NP_PAD_GAP 6
#define NP_PAD_W   ((FB_WIDTH - 24 - 2 * NP_PAD_GAP) / 3)
#define NP_PAD_H   ((FB_HEIGHT - NP_PAD_Y - 8 - 3 * NP_PAD_GAP) / 4)

typedef enum { NP_OFF, NP_STARTING, NP_HUB } np_view_t;

static struct {
    np_view_t view;
    int stage;                     /* RF_PAIR_ST_* from the Hub */
    int pin_length;
    char device[24], text[24];
    char id[5];
    uint32_t token;
    int sel;
    char pin[NP_PIN_MAX + 1];
    int sent;                      /* a step went out: wait for the Hub's next stage */
    uint64_t since_ms;
    int tries;
} s_np;

/* ui_netpair_on_status runs on the RF thread, everything else on the UI thread */
static pthread_mutex_t s_np_lock = PTHREAD_MUTEX_INITIALIZER;

static void send_step(uint8_t step) {
    uint8_t p[18] = { RF_PAIR_IN_DEVICE };
    memcpy(p + 1, s_np.id, 4);
    for (int i = 0; i < 4; i++) p[5+i] = (uint8_t)(s_np.token >> (8*i));
    p[9] = step;
    if (step == RF_PAIR_IN_PIN) memcpy(p + 10, s_np.pin, NP_PIN_MAX);
    rf_send_pair_input(p, sizeof(p));
}

bool ui_netpair_active(void) {
    pthread_mutex_lock(&s_np_lock);
    bool a = s_np.view != NP_OFF;
    pthread_mutex_unlock(&s_np_lock);
    return a;
}

void ui_netpair_start(const rf_device_t *device) {
    if (!device || !device->pairable || !device->id[0] || strlen(device->id) > 4 ||
        strspn(device->id, "0123456789") != strlen(device->id)) return;
    static uint32_t counter;
    pthread_mutex_lock(&s_np_lock);
    memset(&s_np, 0, sizeof(s_np));
    s_np.view = NP_STARTING;
    s_np.tries = 1;
    s_np.since_ms = get_monotonic_ms();
    s_np.token = (uint32_t)s_np.since_ms + ++counter;
    memcpy(s_np.id, device->id, strlen(device->id));
    snprintf(s_np.device, sizeof(s_np.device), "%.23s", device->name);
    send_step(0);
    g_screen_dirty = true;
    pthread_mutex_unlock(&s_np_lock);
}

static void close_locked(bool cancel) {
    if (s_np.view == NP_OFF) return;
    if (cancel && s_np.stage != RF_PAIR_ST_DONE && s_np.stage != RF_PAIR_ST_ERROR && s_np.stage != RF_PAIR_ST_APPLYING) {
        send_step(RF_PAIR_IN_CANCEL);
    }
    memset(&s_np, 0, sizeof(s_np));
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
    uint32_t token = 0;
    for (int i = 0; i < 4; i++) token |= (uint32_t)p[3+i] << (8*i);
    int stage = p[0];
    if (s_np.view == NP_OFF || p[2] != RF_PAIR_PART_DEVICE || s_np.token != token ||
        s_np.stage == RF_PAIR_ST_DONE || s_np.stage == RF_PAIR_ST_ERROR) {
        pthread_mutex_unlock(&s_np_lock);
        return;
    }
    if (stage != s_np.stage || s_np.view == NP_STARTING) {
        s_np.stage = stage;
        s_np.view = NP_HUB;
        s_np.sel = 0;
        s_np.sent = 0;
        if (stage != RF_PAIR_ST_PIN) s_np.pin[0] = '\0';
    }
    s_np.since_ms = get_monotonic_ms();
    s_np.pin_length = p[1] <= NP_PIN_MAX ? p[1] : 0;
    memcpy(s_np.text, p + 7, 18);
    s_np.text[18] = '\0';
    g_screen_dirty = true;
    pthread_mutex_unlock(&s_np_lock);
}

void ui_netpair_tick(uint64_t now) {
    static uint64_t last_frame_ms;
    pthread_mutex_lock(&s_np_lock);
    uint64_t age = ms_since(now, s_np.since_ms);
    bool busy = s_np.view == NP_STARTING || s_np.stage == RF_PAIR_ST_PAIRING ||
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
            send_step(0);
        }
    } else if (s_np.view == NP_HUB) {
        if (s_np.stage == RF_PAIR_ST_DONE && age >= NP_DONE_MS) close_locked(false);
        else if ((s_np.stage == RF_PAIR_ST_ERROR || s_np.stage == RF_PAIR_ST_IDLE) && age >= NP_ERROR_MS) close_locked(false);
        else if ((busy && age >= NP_SILENT_MS) || age >= 300000) {
            s_np.stage = RF_PAIR_ST_ERROR;
            snprintf(s_np.text, sizeof(s_np.text), "%s", tr(STR_LINK_HUB_SILENT));
            s_np.since_ms = now;
            g_screen_dirty = true;
        }
    }
    pthread_mutex_unlock(&s_np_lock);
}

/* ---- steps ---- */

static void send_pin_locked(void) {
    if (s_np.sent || !s_np.pin[0]) return;
    send_step(RF_PAIR_IN_PIN);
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

    int stage = s_np.view == NP_STARTING ? RF_PAIR_ST_PAIRING : s_np.stage;
    switch (stage) {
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
        case RF_PAIR_ST_DONE:
            draw_line(y + 80, tr(STR_NETPAIR_DONE), RGB_GREEN, &g_font_title);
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
                if (stage == RF_PAIR_ST_PIN) {
                    s_np.sel = (s_np.sel + (code == 108 ? 3 : 9)) % 12;
                } else {
                    handled = false;
                }
                break;
            case 105: case 106:  /* left, right */
                if (stage == RF_PAIR_ST_PIN) s_np.sel = (s_np.sel + (code == 106 ? 1 : 11)) % 12;
                else handled = false;
                break;
            case 28: case 352: case 148:  /* OK */
                if (stage == RF_PAIR_ST_PIN) pin_key_locked(cell_key(s_np.sel));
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
    } else if (stage == RF_PAIR_ST_PIN) {
        for (int c = 0; c < 12; c++) {
            int cx, cy;
            pad_rect(c, &cx, &cy);
            if (x >= cx && x < cx + NP_PAD_W && y >= cy && y < cy + NP_PAD_H) {
                s_np.sel = c;
                pin_key_locked(cell_key(c));
            }
        }
    }
    g_screen_dirty = true;
    pthread_mutex_unlock(&s_np_lock);
    render_screen();
}
