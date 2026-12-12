/* The network device pairing session on the remotes (rf_netpair.h) */
#define _GNU_SOURCE
#include "rf_netpair.h"
#include "rf_state.h"
#include "rf_spi.h"
#include "rf_keymap.h"
#include "rf_pairing.h"
#include "hub_led.h"
#include "cJSON.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <ctype.h>
#include <pthread.h>
#include <unistd.h>

#define NP_PIN_MAX        8
#define NP_HOLD_START_MS  5000   /* OK held this long with no activity running starts a search */
#define NP_CANDS_MAX      8
#define NP_ACTS_MAX       8

static pthread_mutex_t s_lock = PTHREAD_MUTEX_INITIALIZER;
static struct {
    int stage;                       /* RF_PAIR_ST_* */
    int pin_length;
    char device_name[48];
    char message[96];
    char started_by[24];
    char cands[NP_CANDS_MAX][40];
    int cand_known[NP_CANDS_MAX];
    int n_cands;
    char act_ids[NP_ACTS_MAX][16], act_names[NP_ACTS_MAX][40], act_repl[NP_ACTS_MAX][16];
    int n_acts;
    /* PIN typed on the number keys */
    char pin[NP_PIN_MAX + 1];
    uint8_t pin_slot;
    /* OK held on a screenless remote */
    uint8_t hold_slot;
    uint64_t hold_since;
    int hold_fired;
    /* the screenless remote that started the session, which the Hub steps on for it */
    int auto_slot;
    int auto_picked, auto_finished;
} S;

static int stage_code(const char *s) {
    static const char *const names[] = { "idle", "discovering", "choose", "pairing", "pin_required",
                                         "confirm_on_device", "listening", "paired", "applying", "done", "error" };
    for (int i = 0; i < (int)(sizeof(names) / sizeof(names[0])); i++) {
        if (s && strcmp(s, names[i]) == 0) return i;
    }
    return RF_PAIR_ST_IDLE;
}

static void copy_s(char *out, size_t cap, const char *in) {
    snprintf(out, cap, "%s", in ? in : "");
}

/* ---- to the daemon ---- */

static void device_status(unsigned slot, unsigned token, int stage, int pin_length, const char *text);

static void post_session(const char *body) {
    char resp[512];
    int st = http_request_local(DAEMON_PORT, "POST", "/api/pair-session", body, resp, sizeof(resp), 3000);
    if (st == 200) return;
    printf("[-] Pairing request failed: HTTP %d\n", st); /* never log a PIN */
    unsigned slot, token;
    const char *client = strstr(body, "device:");
    if (client && sscanf(client, "device:%u:%u", &slot, &token) == 2)
        device_status(slot, token, RF_PAIR_ST_ERROR, 0, st == 409 ? "Pairing busy" : "Check device");
}

typedef struct { char body[512]; } post_job_t;

static void *post_worker(void *arg) {
    post_job_t *j = arg;
    post_session(j->body);
    free(j);
    return NULL;
}

/* Never on the RF or key thread: the daemon answers within a few ms, but a stuck one must not
 * hold the keys */
static void post_async(const char *body) {
    post_job_t *j = malloc(sizeof(*j));
    if (!j) return;
    copy_s(j->body, sizeof(j->body), body);
    pthread_t th;
    if (rf_create_thread(&th, 64 * 1024, post_worker, j) == 0) pthread_detach(th);
    else free(j);
}

/* Caller holds the lock */
static void finish_with_suggestions_locked(const char *who, int apply) {
    char body[512];
    int o = snprintf(body, sizeof(body), "{\"action\":\"finish\",\"client\":\"%s\",\"activities\":[", who);
    for (int i = 0; apply && i < S.n_acts && o < (int)sizeof(body) - 80; i++) {
        o += snprintf(body + o, sizeof(body) - (size_t)o, "%s{\"id\":\"%s\",\"mode\":\"replace\",\"replaces\":\"%s\"}",
                      i ? "," : "", S.act_ids[i], S.act_repl[i]);
    }
    snprintf(body + o, sizeof(body) - (size_t)o, "]}");
    post_async(body);
}

/* ---- to the screen remotes ---- */

typedef struct { uint8_t frames[2 + NP_CANDS_MAX + NP_ACTS_MAX][25]; int n, slot; } status_job_t;

static void *status_worker(void *arg) {
    status_job_t *j = arg;
    for (int s = 1; s <= MAX_PAIRED_REMOTES; s++) {
        if (j->slot && s != j->slot) continue;
        paired_remote_t *r = &g_paired_remotes[s - 1];
        if (!r->active || is_companion_slot((uint8_t)s) || !(g_remote_versions[s - 1].caps & RF_CAP_NET_PAIR)) continue;
        for (int i = 0; i < j->n; i++) {
            rf_frame_t f;
            rf_build_frame(&f, (uint8_t)s, RF_MSG_PAIR_STATUS, ++g_tx_seq, RF_FLAG_ACK_REQ, j->frames[i], 25);
            int ok = 0;
            for (int attempt = 0; attempt < 2 && !ok; attempt++) ok = rf_send_frame_acked(&f, 300) == 0;
            if (!ok) break; /* asleep or out of range: it asks again when it wakes */
        }
    }
    free(j);
    return NULL;
}

static void device_status(unsigned slot, unsigned token, int stage, int pin_length, const char *text) {
    if (!slot || slot > MAX_PAIRED_REMOTES) return;
    status_job_t *j = calloc(1, sizeof(*j));
    if (!j) return;
    j->slot = (int)slot;
    uint8_t *p = j->frames[j->n++];
    p[0] = (uint8_t)stage;
    p[1] = (uint8_t)pin_length;
    p[2] = RF_PAIR_PART_DEVICE;
    for (int i = 0; i < 4; i++) p[3+i] = (uint8_t)(token >> (8*i));
    memcpy(p + 7, text, strnlen(text, 18));
    pthread_t th;
    if (rf_create_thread(&th, 64 * 1024, status_worker, j) == 0) pthread_detach(th);
    else free(j);
}

/* Caller holds the lock */
static void send_status_locked(void) {
    unsigned slot, token;
    if (sscanf(S.started_by, "device:%u:%u", &slot, &token) == 2) {
        device_status(slot, token, S.stage, S.pin_length, S.message);
        return;
    }
    status_job_t *j = calloc(1, sizeof(*j));
    if (!j) return;
    uint8_t *p = j->frames[j->n++];
    p[0] = (uint8_t)S.stage; p[1] = (uint8_t)S.pin_length; p[2] = RF_PAIR_PART_HEAD;
    strncpy((char *)&p[3], S.device_name, 22);
    p = j->frames[j->n++];
    p[0] = (uint8_t)S.stage; p[1] = (uint8_t)S.pin_length; p[2] = RF_PAIR_PART_TEXT;
    strncpy((char *)&p[3], S.message, 22);
    if (S.stage == RF_PAIR_ST_CHOOSE) {
        for (int i = 0; i < S.n_cands; i++) {
            p = j->frames[j->n++];
            p[0] = (uint8_t)S.stage; p[1] = (uint8_t)S.pin_length; p[2] = RF_PAIR_PART_CAND;
            p[3] = (uint8_t)i; p[4] = (uint8_t)S.n_cands;
            strncpy((char *)&p[5], S.cands[i], 20);
        }
    }
    if (S.stage == RF_PAIR_ST_PAIRED) {
        for (int i = 0; i < S.n_acts; i++) {
            p = j->frames[j->n++];
            p[0] = (uint8_t)S.stage; p[1] = (uint8_t)S.pin_length; p[2] = RF_PAIR_PART_ACT;
            p[3] = (uint8_t)i; p[4] = (uint8_t)S.n_acts;
            strncpy((char *)&p[5], S.act_names[i], 20);
        }
    }
    pthread_t th;
    if (rf_create_thread(&th, 64 * 1024, status_worker, j) == 0) pthread_detach(th);
    else free(j);
}

/* ---- the Hub light ---- */

static void show_light(int stage) {
    switch (stage) {
        case RF_PAIR_ST_DISCOVERING:
        case RF_PAIR_ST_PAIRING:
        case RF_PAIR_ST_APPLYING: hub_led_show(HUB_LED_GREEN_FAST); break;
        case RF_PAIR_ST_PIN:
        case RF_PAIR_ST_CONFIRM:
        case RF_PAIR_ST_LISTEN: hub_led_show(HUB_LED_ALT_SLOW); break;     /* waiting for you */
        case RF_PAIR_ST_CHOOSE:
        case RF_PAIR_ST_PAIRED: hub_led_show(HUB_LED_AMBER); break;
        case RF_PAIR_ST_ERROR: hub_led_show_failure(); break;
        default: hub_led_restore(); break;
    }
}

/* ---- state from the daemon ---- */

int rf_netpair_set_state(const char *json) {
    cJSON *j = json ? cJSON_Parse(json) : NULL;
    if (!cJSON_IsObject(j)) {
        cJSON_Delete(j);
        return -1;
    }
    const cJSON *st = cJSON_GetObjectItemCaseSensitive(j, "stage");
    const cJSON *pl = cJSON_GetObjectItemCaseSensitive(j, "pin_length");
    const cJSON *dn = cJSON_GetObjectItemCaseSensitive(j, "device_name");
    const cJSON *msg = cJSON_GetObjectItemCaseSensitive(j, "message");
    const cJSON *by = cJSON_GetObjectItemCaseSensitive(j, "started_by");
    pthread_mutex_lock(&s_lock);
    int old = S.stage;
    S.stage = stage_code(cJSON_IsString(st) ? st->valuestring : NULL);
    S.pin_length = cJSON_IsNumber(pl) ? pl->valueint : 0;
    if (S.pin_length < 0 || S.pin_length > NP_PIN_MAX) S.pin_length = 0;
    copy_s(S.device_name, sizeof(S.device_name), cJSON_IsString(dn) ? dn->valuestring : "");
    copy_s(S.message, sizeof(S.message), cJSON_IsString(msg) ? msg->valuestring : "");
    copy_s(S.started_by, sizeof(S.started_by), cJSON_IsString(by) ? by->valuestring : "");
    S.n_cands = 0;
    const cJSON *c = NULL;
    cJSON_ArrayForEach(c, cJSON_GetObjectItemCaseSensitive(j, "candidates")) {
        if (S.n_cands >= NP_CANDS_MAX) break;
        const cJSON *n = cJSON_GetObjectItemCaseSensitive(c, "name");
        copy_s(S.cands[S.n_cands], sizeof(S.cands[0]), cJSON_IsString(n) ? n->valuestring : "?");
        S.cand_known[S.n_cands] = cJSON_IsTrue(cJSON_GetObjectItemCaseSensitive(c, "known"));
        S.n_cands++;
    }
    S.n_acts = 0;
    cJSON_ArrayForEach(c, cJSON_GetObjectItemCaseSensitive(j, "activities")) {
        if (S.n_acts >= NP_ACTS_MAX) break;
        const cJSON *id = cJSON_GetObjectItemCaseSensitive(c, "id");
        const cJSON *n = cJSON_GetObjectItemCaseSensitive(c, "name");
        const cJSON *r = cJSON_GetObjectItemCaseSensitive(c, "replaces");
        if (!cJSON_IsString(id) || !cJSON_IsString(r)) continue;
        copy_s(S.act_ids[S.n_acts], sizeof(S.act_ids[0]), id->valuestring);
        copy_s(S.act_names[S.n_acts], sizeof(S.act_names[0]), cJSON_IsString(n) ? n->valuestring : id->valuestring);
        copy_s(S.act_repl[S.n_acts], sizeof(S.act_repl[0]), r->valuestring);
        S.n_acts++;
    }
    cJSON_Delete(j);
    if (S.stage != RF_PAIR_ST_PIN) {
        S.pin[0] = '\0';
        S.pin_slot = 0;
    }
    /* A session a screenless remote started: the Hub steps on for it (it has no screen to ask) */
    int auto_slot = 0;
    if (strncmp(S.started_by, "remote:", 7) == 0) {
        auto_slot = atoi(S.started_by + 7);
        if (auto_slot < 1 || auto_slot > MAX_PAIRED_REMOTES || !is_companion_slot((uint8_t)auto_slot)) auto_slot = 0;
    }
    if (auto_slot != S.auto_slot || S.stage == RF_PAIR_ST_DISCOVERING) {
        S.auto_picked = S.auto_finished = 0;
    }
    S.auto_slot = auto_slot;
    if (auto_slot && S.stage == RF_PAIR_ST_CHOOSE && !S.auto_picked) {
        S.auto_picked = 1;
        int pick = -1;
        for (int i = 0; i < S.n_cands && pick < 0; i++) if (!S.cand_known[i]) pick = i;
        if (pick < 0 && S.n_cands > 0) pick = 0;
        if (pick >= 0) {
            char body[128];
            snprintf(body, sizeof(body), "{\"action\":\"start\",\"candidate\":%d,\"client\":\"remote:%d\"}", pick, auto_slot);
            post_async(body);
        }
    }
    if (auto_slot && S.stage == RF_PAIR_ST_PAIRED && !S.auto_finished) {
        S.auto_finished = 1;
        char who[16];
        snprintf(who, sizeof(who), "remote:%d", auto_slot);
        finish_with_suggestions_locked(who, 1);
    }
    if (S.stage != old || S.stage == RF_PAIR_ST_CHOOSE || S.stage == RF_PAIR_ST_PAIRED) send_status_locked();
    int stage = S.stage;
    pthread_mutex_unlock(&s_lock);
    if (stage != old) show_light(stage);
    printf("[*] Pairing session: stage %d (was %d)\n", stage, old);
    return 0;
}

/* ---- keys ---- */

static int digit_of(const char *button) {
    if (strncmp(button, "Number", 6) == 0 && isdigit((unsigned char)button[6]) && !button[7]) return button[6];
    return 0;
}

static int is_ok_key(const char *b) {
    return strcmp(b, "Select") == 0 || strcmp(b, "OK") == 0 || strcmp(b, "NumberEnter") == 0;
}

static int is_back_key(const char *b) {
    return strcmp(b, "Back") == 0 || strcmp(b, "Exit") == 0;
}

/* Caller holds the lock */
static void submit_pin_locked(uint8_t slot) {
    char body[128];
    snprintf(body, sizeof(body), "{\"action\":\"pin\",\"pin\":\"%s\",\"client\":\"remote:%u\"}", S.pin, slot);
    S.pin[0] = '\0';
    post_async(body);
}

bool rf_netpair_key(uint8_t slot, const char *button, const char *action) {
    if (!button || !action) return false;
    int is_press = strcmp(action, "press") == 0;
    int screenless = is_companion_slot(slot);
    bool took = false;
    pthread_mutex_lock(&s_lock);
    /* The device overlay consumes its own keys. Other remotes keep controlling TV. */
    if (S.stage == RF_PAIR_ST_PIN && !strncmp(S.started_by, "device:", 7)) {
        pthread_mutex_unlock(&s_lock);
        return false;
    }
    if (S.stage == RF_PAIR_ST_PIN) {
        int d = digit_of(button);
        if (d) {
            took = true;
            if (is_press) {
                size_t n = strlen(S.pin);
                if (S.pin_slot != slot) {
                    n = 0;              /* another remote started typing: its digits only */
                    S.pin_slot = slot;
                }
                if (n < NP_PIN_MAX) {
                    S.pin[n] = (char)d;
                    S.pin[n + 1] = '\0';
                }
                if (S.pin_length > 0 && (int)strlen(S.pin) >= S.pin_length) submit_pin_locked(slot);
            }
        } else if (screenless && is_ok_key(button)) {
            took = true;
            if (is_press && S.pin[0] && S.pin_slot == slot) submit_pin_locked(slot);
        } else if (screenless && is_back_key(button)) {
            took = true;
            if (is_press) {
                size_t n = strlen(S.pin);
                if (n && S.pin_slot == slot) S.pin[n - 1] = '\0';
                else post_async("{\"action\":\"cancel\"}");
            }
        }
    } else if (screenless && (S.stage == RF_PAIR_ST_IDLE || S.stage == RF_PAIR_ST_DONE || S.stage == RF_PAIR_ST_ERROR) &&
               is_ok_key(button)) {
        /* OK held for 5 s with no activity running: search and pair */
        char act[32];
        get_current_activity(act, sizeof(act));
        int off = strcmp(act, "-1") == 0 || !act[0];
        uint64_t now = get_monotonic_ms();
        if (is_press) {
            S.hold_slot = slot;
            S.hold_since = now;
            S.hold_fired = 0;
        } else if (strcmp(action, "hold") == 0 && off && S.hold_slot == slot && S.hold_since) {
            if (S.hold_fired) {
                took = true;
            } else if (now - S.hold_since >= NP_HOLD_START_MS) {
                S.hold_fired = 1;
                took = true;
                char body[128];
                snprintf(body, sizeof(body), "{\"action\":\"discover\",\"force\":true,\"client\":\"remote:%u\"}", slot);
                printf("[*] Pairing: OK held on slot %u with no activity: searching\n", slot);
                post_async(body);
            }
        } else if (strcmp(action, "release") == 0 && S.hold_slot == slot) {
            took = S.hold_fired != 0;
            S.hold_since = 0;
            S.hold_fired = 0;
        }
    }
    pthread_mutex_unlock(&s_lock);
    return took;
}

/* ---- steps from a screen remote ---- */

void rf_netpair_input(const rf_frame_t *f) {
    uint8_t slot = f->dev_slot & 0x0F;
    if (slot < 1 || slot > MAX_PAIRED_REMOTES) return;
    const uint8_t *p = f->payload;
    char body[512], who[16];
    snprintf(who, sizeof(who), "remote:%u", slot);
    switch (p[0]) {
        case RF_PAIR_IN_DEVICE: {
            char id[5] = {0}, pin[NP_PIN_MAX + 1] = {0}, client[24];
            memcpy(id, p + 1, 4);
            if (!id[0] || strspn(id, "0123456789") != strlen(id)) return;
            unsigned token = 0;
            for (int i = 0; i < 4; i++) token |= (unsigned)p[5+i] << (8*i);
            snprintf(client, sizeof(client), "device:%u:%u", slot, token);
            const char *action;
            if (p[9] == 0) {
                /* A lost reply should replay the current stage, never start a second pairing. */
                pthread_mutex_lock(&s_lock);
                int retry = !strcmp(S.started_by, client);
                if (retry) send_status_locked();
                pthread_mutex_unlock(&s_lock);
                if (retry) return;
                action = "pair_device";
            } else if (p[9] == RF_PAIR_IN_PIN) {
                memcpy(pin, p + 10, NP_PIN_MAX);
                if (!pin[0] || strspn(pin, "0123456789") != strlen(pin)) return;
                action = "pin";
            } else if (p[9] == RF_PAIR_IN_CANCEL) {
                action = "cancel";
            } else return;
            snprintf(body, sizeof(body), "{\"action\":\"%s\",\"device_id\":\"%s\",\"client\":\"%s\",\"pin\":\"%s\"}",
                     action, id, client, pin);
            post_async(body);
            return;
        }
        case RF_PAIR_IN_DISCOVER:
            snprintf(body, sizeof(body), "{\"action\":\"discover\",\"force\":true,\"client\":\"%s\"}", who);
            post_async(body);
            break;
        case RF_PAIR_IN_PICK:
            snprintf(body, sizeof(body), "{\"action\":\"start\",\"candidate\":%u,\"client\":\"%s\"}", p[1], who);
            post_async(body);
            break;
        case RF_PAIR_IN_PIN: {
            char pin[NP_PIN_MAX + 1] = { 0 };
            for (int i = 0; i < NP_PIN_MAX && p[1 + i]; i++) {
                if (!isalnum(p[1 + i])) return;
                pin[i] = (char)p[1 + i];
            }
            if (!pin[0]) return;
            snprintf(body, sizeof(body), "{\"action\":\"pin\",\"pin\":\"%s\",\"client\":\"%s\"}", pin, who);
            post_async(body);
            break;
        }
        case RF_PAIR_IN_FINISH:
            pthread_mutex_lock(&s_lock);
            finish_with_suggestions_locked(who, p[1] != 0);
            pthread_mutex_unlock(&s_lock);
            break;
        case RF_PAIR_IN_CANCEL:
            post_async("{\"action\":\"cancel\"}");
            break;
        default:
            printf("[-] Pairing: unknown input %u from slot %u\n", p[0], slot);
            break;
    }
    /* the session as it is now, for a remote that just opened the screen */
    pthread_mutex_lock(&s_lock);
    send_status_locked();
    pthread_mutex_unlock(&s_lock);
}
