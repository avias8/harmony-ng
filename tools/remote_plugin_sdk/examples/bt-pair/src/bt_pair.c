/* bt-pair: Bluetooth pairing from the remote, in view mode, over the gateway's bt.pair.*
 * services (docs/REMOTE_PLUGINS.md): the Hub as a keyboard, or as a PS3's BD Remote.
 * hng_emu plays the Hub's answers ("hub {...}") on a PC.
 *
 * Opened from a device page or the Hub's prompt (entry "device", HNG_ARGS "ps3:<id>",
 * "keyboard:<id>" or the id) it asks before it pairs that device; from Apps the user picks what to
 * pair as and for which device. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "hng_app.h"

enum { S_LOAD, S_PROFILE, S_PICK, S_CONFIRM, S_WAITING, S_PIN, S_PAIRED, S_ERROR };

#define WINDOW_MS   180000  /* the Hub keeps pairing open this long */
#define START_MS    6000    /* by then the Hub's status shows the pairing */

static int state = S_LOAD, ps3, from_device;
static char device[16], error_key[16];
static int call_list = -1, call_before = -1, call_start = -1, call_status = -1, call_pin = -1;
static uint64_t started_ms, poll_ms;
static int seen_pairing;
static char before[256]; /* the hosts the Hub knew before: ",AA:..,BB:..," */
static char devices_json[2048]; /* the items of the device list, already as view items */
static char shown[3000];

/* Text from the Hub goes into a JSON string: what would end or break it becomes a space */
static void clean(char *s) {
    for (; *s; s++)
        if (*s == '"' || *s == '\\' || (unsigned char)*s < 0x20) *s = ' ';
}

static void show(hng_app_t *a) {
    char body[2600], v[3000];
    const char *focus = "";
    switch (state) {
        case S_LOAD:
            snprintf(body, sizeof(body), "{\"type\":\"progress\",\"value\":-1}");
            break;
        case S_PROFILE:
            snprintf(body, sizeof(body), "{\"type\":\"text\",\"text\":\"@choose\"},"
                     "{\"type\":\"item\",\"id\":\"ps3\",\"label\":\"@ps3\"},"
                     "{\"type\":\"item\",\"id\":\"keyboard\",\"label\":\"@keyboard\"}");
            break;
        case S_PICK:
            snprintf(body, sizeof(body), "{\"type\":\"text\",\"text\":\"@pick\"}%s",
                     devices_json[0] ? devices_json : ",{\"type\":\"text\",\"text\":\"@none\"}");
            break;
        case S_CONFIRM:
        case S_WAITING: {
            const char *hint = ps3 ? "ps3" : "kbd";
            int n = snprintf(body, sizeof(body), "{\"type\":\"text\",\"text\":\"@%s_1\"},{\"type\":\"text\",\"text\":\"@%s_2\"},"
                             "{\"type\":\"text\",\"text\":\"@%s_3\"},", hint, hint, hint);
            if (state == S_CONFIRM) {
                snprintf(body + n, sizeof(body) - (size_t)n, "{\"type\":\"button\",\"id\":\"now\",\"label\":\"@now\"},"
                         "{\"type\":\"button\",\"id\":\"done\",\"label\":\"@later\"}");
            } else {
                uint64_t gone = hng_now_ms() - started_ms;
                unsigned left = gone < WINDOW_MS ? (unsigned)((WINDOW_MS - gone) / 1000) : 0;
                snprintf(body + n, sizeof(body) - (size_t)n, "{\"type\":\"text\",\"text\":\"%u:%02u\"},"
                         "{\"type\":\"button\",\"id\":\"cancel\",\"label\":\"@cancel\"}", left / 60, left % 60);
            }
            break;
        }
        case S_PIN:
            snprintf(body, sizeof(body), "{\"type\":\"text\",\"text\":\"@pin\"},{\"type\":\"pin\",\"id\":\"pin\",\"digits\":6},"
                     "{\"type\":\"button\",\"id\":\"cancel\",\"label\":\"@cancel\"}");
            focus = ",\"focus\":\"pin\"";
            break;
        case S_PAIRED:
            snprintf(body, sizeof(body), "{\"type\":\"text\",\"text\":\"@paired\"},"
                     "{\"type\":\"button\",\"id\":\"done\",\"label\":\"@done\"}");
            break;
        default:
            snprintf(body, sizeof(body), "{\"type\":\"text\",\"text\":\"@%s\"},"
                     "{\"type\":\"button\",\"id\":\"again\",\"label\":\"@again\"},"
                     "{\"type\":\"button\",\"id\":\"done\",\"label\":\"@done\"}", error_key);
            break;
    }
    snprintf(v, sizeof(v), "{\"title\":\"@title\",\"items\":[%s]%s}", body, focus);
    /* nothing new sends nothing: a new view would clear a half-typed code */
    if (strcmp(v, shown) == 0) return;
    snprintf(shown, sizeof(shown), "%s", v);
    hng_view(a, v);
}

static int running(void) { return state == S_WAITING || state == S_PIN; }

static void fail(hng_app_t *a, const char *key) {
    snprintf(error_key, sizeof(error_key), "%s", key);
    state = S_ERROR;
    show(a);
}

/* The answer's error, as one of the locale keys */
static void fail_from(hng_app_t *a, const char *answer) {
    long code = hng_json_num(answer, "code", 500);
    fail(a, code == 404 ? "missing" : code == 403 ? "denied" : code == 503 ? "no_bt" : "failed");
}

/* A window left open would take any host that asks */
static void cancel(hng_app_t *a) {
    if (!running()) return;
    if (state == S_PIN) hng_hub_call(a, "bt.pair.pin", "{\"cancel\":true}");
    hng_hub_call(a, "bt.pair.stop", NULL);
}

/* The hosts first, so that a new one can be told from the old */
static void start(hng_app_t *a) {
    state = S_WAITING;
    started_ms = poll_ms = hng_now_ms();
    seen_pairing = 0;
    call_start = call_status = -1;
    call_before = hng_hub_call(a, "bt.pair.status", NULL);
    show(a);
}

/* The next host's address after *p in a status answer's "hosts"; 0 at the end */
static int next_host(const char **p, char addr[20], int *connected) {
    const char *h = strstr(*p, "{\"addr\":\"");
    if (!h) return 0;
    hng_json_str(h, "addr", addr, 20);
    const char *end = strchr(h, '}'), *c = strstr(h, "\"connected\":true");
    *connected = c && end && c < end;
    *p = h + 1;
    return 1;
}

static void take_status(hng_app_t *a, const char *json) {
    char pin_state[16] = "", addr[20], want[24];
    const char *pin = strstr(json, "\"pin\":{");
    if (pin) hng_json_str(pin, "state", pin_state, sizeof(pin_state));
    int pairing = strstr(json, "\"pairing\":true") != NULL, connected, any_new = 0, any_connected = 0;
    const char *p = strstr(json, "\"hosts\":[");
    while (p && next_host(&p, addr, &connected)) {
        snprintf(want, sizeof(want), ",%s,", addr);
        if (!strstr(before, want)) any_new = 1;
        any_connected |= connected;
    }
    if (pairing) seen_pairing = 1;
    uint64_t gone = hng_now_ms() - started_ms;
    if (strcmp(pin_state, "waiting") == 0) {
        state = S_PIN;
    } else if (any_new) {
        state = S_PAIRED;
    } else if (pairing) {
        state = S_WAITING;
    } else if (seen_pairing && any_connected && gone < WINDOW_MS - 2000) {
        state = S_PAIRED; /* a known host paired again: the window closed early, it is connected */
    } else if (seen_pairing || gone > START_MS) {
        fail(a, "ended");
        return;
    }
    show(a);
}

static void take_before(const char *json) {
    char addr[20];
    int connected;
    size_t used = 1;
    snprintf(before, sizeof(before), ",");
    const char *p = strstr(json, "\"hosts\":[");
    while (p && next_host(&p, addr, &connected)) {
        int n = snprintf(before + used, sizeof(before) - used, "%s,", addr);
        if (n < 0 || (size_t)n >= sizeof(before) - used) break;
        used += (size_t)n;
    }
}

/* devices.list's answer -> view items: {"type":"item","id":"<id>","label":"<name>"} */
static void take_devices(const char *answer) {
    devices_json[0] = '\0';
    const char *p = strstr(answer, "\"devices\":[");
    size_t used = 0;
    while (p && (p = strstr(p, "{\"id\":\"")) != NULL) {
        char id[16] = "", name[64] = "";
        hng_json_str(p, "id", id, sizeof(id));
        hng_json_str(p, "name", name, sizeof(name));
        p++;
        if (!id[0]) continue;
        clean(name);
        int n = snprintf(devices_json + used, sizeof(devices_json) - used,
                         ",{\"type\":\"item\",\"id\":\"%s\",\"label\":\"%s\"}", id, name);
        if (n < 0 || (size_t)n >= sizeof(devices_json) - used) {
            devices_json[used] = '\0';
            break;
        }
        used += (size_t)n;
    }
}

static void on_answer(hng_app_t *a, const char *json) {
    long id = hng_json_num(json, "id", -1);
    if (id == call_list) {
        if (!hng_json_ok(json)) return fail_from(a, json);
        take_devices(json);
        state = S_PICK;
        show(a);
    } else if (id == call_before && state == S_WAITING) {
        if (!hng_json_ok(json)) return fail_from(a, json);
        take_before(json);
        char args[96];
        snprintf(args, sizeof(args), "{\"deviceId\":\"%s\",\"profile\":\"%s\"}", device, ps3 ? "ps3" : "keyboard");
        call_start = hng_hub_call(a, "bt.pair.start", args);
        started_ms = poll_ms = hng_now_ms();
    } else if (id == call_start) {
        if (!hng_json_ok(json)) fail_from(a, json);
    } else if (id == call_status && running()) {
        if (hng_json_ok(json)) take_status(a, json);
    } else if (id == call_pin && !hng_json_ok(json)) {
        /* 409: the host stopped asking, the window is still open */
        if (hng_json_num(json, "code", 500) != 409) fail_from(a, json);
    }
}

static void list_devices(hng_app_t *a) {
    state = S_LOAD;
    call_list = hng_hub_call(a, "devices.list", NULL);
    show(a);
}

static void quit(hng_app_t *a) {
    cancel(a);
    hng_close(a);
    exit(0);
}

static void on_view(hng_app_t *a, const char *json) {
    char ev[16] = "", id[32] = "", value[24] = "";
    hng_json_str(json, "event", ev, sizeof(ev));
    hng_json_str(json, "id", id, sizeof(id));
    if (strcmp(ev, "back") == 0) {
        if (!from_device && state == S_PICK) {
            state = S_PROFILE;
            show(a);
        } else {
            quit(a);
        }
    } else if (strcmp(ev, "pin") == 0 && state == S_PIN) {
        hng_json_str(json, "value", value, sizeof(value));
        char args[48];
        snprintf(args, sizeof(args), "{\"pin\":\"%s\"}", value);
        call_pin = hng_hub_call(a, "bt.pair.pin", args);
        state = S_WAITING;
        show(a);
    } else if (strcmp(ev, "select") == 0) {
        if (strcmp(id, "done") == 0 || strcmp(id, "cancel") == 0) {
            quit(a);
        } else if (strcmp(id, "now") == 0 || strcmp(id, "again") == 0) {
            if (device[0]) start(a);
            else list_devices(a);
        } else if (state == S_PROFILE) {
            ps3 = strcmp(id, "ps3") == 0;
            list_devices(a);
        } else if (state == S_PICK) {
            snprintf(device, sizeof(device), "%s", id);
            state = S_CONFIRM;
            show(a);
        }
    }
}

int main(int argc, char **argv) {
    if (hng_check(argc, argv)) return 0;
    hng_app_t app;
    if (hng_open(&app) != 0) return 1;
    if (app.entry && strcmp(app.entry, "device") == 0 && app.args && app.args[0]) {
        const char *colon = strchr(app.args, ':');
        ps3 = strncmp(app.args, "ps3:", 4) == 0;
        snprintf(device, sizeof(device), "%s", colon ? colon + 1 : app.args);
        from_device = 1;
        state = S_CONFIRM;
    } else {
        state = S_PROFILE;
    }
    show(&app);
    for (;;) {
        hng_event_t ev;
        int r = hng_poll(&app, &ev, 200);
        if (r < 0 || ev.type == HNG_EV_STOP) break;
        if (ev.type == HNG_EV_HUB) on_answer(&app, ev.json);
        else if (ev.type == HNG_EV_VIEW) on_view(&app, ev.json);
        else if (ev.type == HNG_EV_RESUME) {
            shown[0] = '\0';
            show(&app);
        }
        if (!running()) continue;
        uint64_t now = hng_now_ms();
        if (now - started_ms > WINDOW_MS + 5000) {
            cancel(&app);
            fail(&app, "ended");
        } else if (call_start >= 0 && now - poll_ms >= 2000) {
            poll_ms = now;
            call_status = hng_hub_call(&app, "bt.pair.status", NULL);
            show(&app); /* the time left */
        }
    }
    cancel(&app);
    hng_close(&app);
    return 0;
}
