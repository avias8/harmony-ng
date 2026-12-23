/* net-pair: pairs a saved network device (Apple TV, Android TV, ...) again from the remote, in
 * view mode, over the gateway's plugin.pair.* services (docs/REMOTE_PLUGINS.md). Which devices
 * and how they pair come from their Hub plugins: nothing here knows a brand.
 *
 * Opened from a device page (entry "device", HNG_ARGS the device id) it starts at once; from
 * Apps it lists the devices first. A device that controls several things (a pick list) ends the
 * search with that list: tick them and save. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "hng_app.h"

enum { S_LOAD, S_PICK, S_BUSY, S_PIN, S_CONFIRM, S_CHOOSE, S_DONE, S_ERROR };

/* One thing of a pick list: a view holds 16 items, the title line and Save among them */
#define THINGS_MAX 14
typedef struct {
    char id[64], label[40];
    bool was, on, found;
} thing_t;

static int state = S_LOAD, pin_digits = 8;
static char device[8], name[48], message[96], busy_key[16] = "connecting", error_key[16] = "failed";
static int call_list = -1, call_step = -1, call_status = -1;
static uint64_t poll_ms;
static char devices_json[2048]; /* the items of the device list, already as view items */
static char shown[3000];
static thing_t things[THINGS_MAX];
static int nthings;
static bool saved;

/* Text from the Hub goes into a JSON string: what would end or break it becomes a space */
static void clean(char *s) {
    for (; *s; s++)
        if (*s == '"' || *s == '\\' || (unsigned char)*s < 0x20) *s = ' ';
}

/* The list's items and Save */
static void choose_items(char *body, size_t sz) {
    size_t used = (size_t)snprintf(body, sz, "{\"type\":\"text\",\"text\":\"%s\"}", name);
    for (int i = 0; i < nthings && used < sz; i++)
        used += (size_t)snprintf(body + used, sz - used,
                                 ",{\"type\":\"item\",\"id\":\"%d\",\"label\":\"%s\",\"detail\":\"@%s\"}", i,
                                 things[i].label, !things[i].on ? "off" : things[i].found ? "on" : "gone");
    if (used < sz) snprintf(body + used, sz - used, ",{\"type\":\"button\",\"id\":\"save\",\"label\":\"@save\"}");
}

static void show(hng_app_t *a) {
    char body[2600], v[3000];
    switch (state) {
        case S_LOAD:
            snprintf(body, sizeof(body), "{\"type\":\"progress\",\"value\":-1}");
            break;
        case S_PICK:
            snprintf(body, sizeof(body), "{\"type\":\"text\",\"text\":\"@pick\"}%s",
                     devices_json[0] ? devices_json : ",{\"type\":\"text\",\"text\":\"@none\"}");
            break;
        case S_BUSY:
            snprintf(body, sizeof(body), "{\"type\":\"text\",\"text\":\"%s\"},{\"type\":\"text\",\"text\":\"@%s\"},"
                     "{\"type\":\"progress\",\"value\":-1},{\"type\":\"button\",\"id\":\"cancel\",\"label\":\"@cancel\"}",
                     name, busy_key);
            break;
        case S_PIN:
            snprintf(body, sizeof(body), "{\"type\":\"text\",\"text\":\"@pin\"},{\"type\":\"pin\",\"id\":\"pin\","
                     "\"digits\":%d},{\"type\":\"button\",\"id\":\"cancel\",\"label\":\"@cancel\"}", pin_digits);
            break;
        case S_CONFIRM:
            snprintf(body, sizeof(body), "{\"type\":\"text\",\"text\":\"@confirm\"},{\"type\":\"text\",\"text\":\"%s\"},"
                     "{\"type\":\"progress\",\"value\":-1},{\"type\":\"button\",\"id\":\"cancel\",\"label\":\"@cancel\"}",
                     message);
            break;
        case S_CHOOSE:
            choose_items(body, sizeof(body));
            break;
        case S_DONE:
            snprintf(body, sizeof(body), "{\"type\":\"text\",\"text\":\"%s\"},{\"type\":\"text\",\"text\":\"@%s\"},"
                     "{\"type\":\"button\",\"id\":\"close\",\"label\":\"@close\"}", name, saved ? "saved" : "done");
            break;
        default:
            snprintf(body, sizeof(body), "{\"type\":\"text\",\"text\":\"@%s\"},{\"type\":\"text\",\"text\":\"%s\"},"
                     "{\"type\":\"button\",\"id\":\"again\",\"label\":\"@again\"},"
                     "{\"type\":\"button\",\"id\":\"close\",\"label\":\"@close\"}", error_key, message);
            break;
    }
    snprintf(v, sizeof(v), "{\"title\":\"@title\",\"items\":[%s]%s}", body, state == S_PIN ? ",\"focus\":\"pin\"" : "");
    /* a poll that changes nothing sends nothing: a new view would clear a half-typed code */
    if (strcmp(v, shown) == 0) return;
    snprintf(shown, sizeof(shown), "%s", v);
    hng_view(a, v);
}

static bool running(void) { return state == S_BUSY || state == S_PIN || state == S_CONFIRM; }

static void fail(hng_app_t *a, const char *key, const char *why) {
    snprintf(error_key, sizeof(error_key), "%s", key);
    snprintf(message, sizeof(message), "%s", why);
    clean(message);
    state = S_ERROR;
    show(a);
}

static int step(hng_app_t *a, const char *call, const char *pin) {
    char args[80];
    if (pin) snprintf(args, sizeof(args), "{\"deviceId\":\"%s\",\"pin\":\"%s\"}", device, pin);
    else snprintf(args, sizeof(args), "{\"deviceId\":\"%s\"}", device);
    return hng_hub_call(a, call, args);
}

/* plugin.pair.status' "items" -> the list. Ids go back to the Hub as they are. */
static void take_things(const char *json) {
    nthings = 0;
    const char *p = strstr(json, "\"items\":[");
    while (p && nthings < THINGS_MAX && (p = strstr(p, "{\"id\":\"")) != NULL) {
        thing_t *t = &things[nthings];
        const char *end = strchr(p, '}');
        char one[220];
        if (!end || (size_t)(end - p) + 2 > sizeof(one)) break;
        snprintf(one, sizeof(one), "%.*s", (int)(end - p + 1), p);
        p = end;
        memset(t, 0, sizeof(*t));
        hng_json_str(one, "id", t->id, sizeof(t->id));
        hng_json_str(one, "label", t->label, sizeof(t->label));
        clean(t->label);
        t->was = t->on = strstr(one, "\"picked\":true") != NULL;
        t->found = strstr(one, "\"found\":true") != NULL;
        if (t->id[0] && !strpbrk(t->id, "\"\\")) nthings++;
    }
}

/* Sends what was ticked and unticked; what the list does not show stays as it is */
static void save(hng_app_t *a) {
    char args[2200];
    size_t used = (size_t)snprintf(args, sizeof(args), "{\"deviceId\":\"%s\"", device);
    for (int l = 0; l < 2; l++) {
        const char *sep = "";
        used += (size_t)snprintf(args + used, sizeof(args) - used, ",\"%s\":[", l ? "remove" : "add");
        for (int i = 0; i < nthings; i++) {
            thing_t *t = &things[i];
            if (t->on == t->was || t->on == (l == 1)) continue;
            used += (size_t)snprintf(args + used, sizeof(args) - used, "%s\"%s\"", sep, t->id);
            sep = ",";
        }
        used += (size_t)snprintf(args + used, sizeof(args) - used, "]");
    }
    snprintf(args + used, sizeof(args) - used, "}");
    call_step = hng_hub_call(a, "plugin.pair.pick", args);
    state = S_BUSY;
    snprintf(busy_key, sizeof(busy_key), "saving");
    poll_ms = hng_now_ms();
    show(a);
}

static void start(hng_app_t *a) {
    saved = false;
    call_step = step(a, "plugin.pair.start", NULL);
    state = S_BUSY;
    snprintf(busy_key, sizeof(busy_key), "connecting");
    message[0] = '\0';
    poll_ms = hng_now_ms();
    show(a);
}

/* A session left open would block every other pairing on the Hub */
static void cancel(hng_app_t *a) {
    if (running()) step(a, "plugin.pair.cancel", NULL);
}

/* The session's stage, as plugin.pair.* answers it */
static void take_state(hng_app_t *a, const char *json) {
    char stage[20] = "";
    hng_json_str(json, "stage", stage, sizeof(stage));
    hng_json_str(json, "device_name", name, sizeof(name));
    clean(name);
    message[0] = '\0';
    if (!hng_json_str(json, "error", message, sizeof(message))) hng_json_str(json, "message", message, sizeof(message));
    clean(message);
    if (strcmp(stage, "pin_required") == 0) {
        long n = hng_json_num(json, "pin_length", 0);
        pin_digits = n > 0 && n <= 16 ? (int)n : 8;
        state = S_PIN;
    } else if (strcmp(stage, "confirm_on_device") == 0 || strcmp(stage, "listening") == 0) {
        state = S_CONFIRM;
    } else if (strcmp(stage, "pairing") == 0 || strcmp(stage, "applying") == 0) {
        state = S_BUSY;
        snprintf(busy_key, sizeof(busy_key), "%s", stage[0] == 'a' ? "saving" : "connecting");
    } else if (strcmp(stage, "done") == 0) {
        saved = strstr(json, "\"saved\":true") != NULL;
        if (strstr(json, "\"pick\":true") && !saved) {
            take_things(json);
            state = S_CHOOSE;
        } else {
            state = S_DONE;
        }
    } else { /* error, or idle: someone else cancelled it */
        snprintf(error_key, sizeof(error_key), "failed");
        state = S_ERROR;
    }
    show(a);
}

/* plugin.pair.targets' answer -> view items */
static void take_devices(const char *answer) {
    devices_json[0] = '\0';
    const char *p = strstr(answer, "\"devices\":[");
    size_t used = 0;
    while (p && (p = strstr(p, "{\"id\":\"")) != NULL) {
        char id[8] = "", label[48] = "";
        hng_json_str(p, "id", id, sizeof(id));
        hng_json_str(p, "name", label, sizeof(label));
        p++;
        clean(label);
        int n = snprintf(devices_json + used, sizeof(devices_json) - used,
                         ",{\"type\":\"item\",\"id\":\"%s\",\"label\":\"%s\"}", id, label);
        if (n < 0 || (size_t)n >= sizeof(devices_json) - used) {
            devices_json[used] = '\0';
            break;
        }
        used += (size_t)n;
    }
}

static void on_answer(hng_app_t *a, const char *json) {
    long id = hng_json_num(json, "id", -1);
    if (id != call_list && id != call_step && id != call_status) return;
    if (!hng_json_ok(json)) {
        if (id == call_status) return; /* the next poll asks again */
        long code = hng_json_num(json, "code", 500);
        char why[96] = "";
        hng_json_str(json, "error", why, sizeof(why));
        fail(a, code == 404 ? "missing" : code == 403 ? "denied" : code == 409 ? "busy" : "failed", why);
    } else if (id == call_list) {
        take_devices(json);
        state = S_PICK;
        show(a);
    } else if (running()) {
        take_state(a, json);
    }
}

static void quit(hng_app_t *a) {
    hng_close(a);
    exit(0);
}

static void on_view(hng_app_t *a, const char *json) {
    char ev[16] = "", id[16] = "", value[24] = "";
    hng_json_str(json, "event", ev, sizeof(ev));
    hng_json_str(json, "id", id, sizeof(id));
    if (strcmp(ev, "back") == 0) {
        cancel(a);
        quit(a);
    } else if (strcmp(ev, "pin") == 0 && state == S_PIN) {
        hng_json_str(json, "value", value, sizeof(value));
        call_step = step(a, "plugin.pair.pin", value);
        state = S_BUSY;
        show(a);
    } else if (strcmp(ev, "select") == 0) {
        if (strcmp(id, "cancel") == 0) {
            cancel(a);
            quit(a);
        } else if (strcmp(id, "close") == 0) {
            quit(a);
        } else if (strcmp(id, "again") == 0) {
            start(a);
        } else if (strcmp(id, "save") == 0 && state == S_CHOOSE) {
            save(a);
        } else if (state == S_CHOOSE) {
            int i = atoi(id);
            if (i >= 0 && i < nthings) things[i].on = !things[i].on;
            show(a);
        } else if (state == S_PICK) {
            snprintf(device, sizeof(device), "%s", id);
            start(a);
        }
    }
}

int main(int argc, char **argv) {
    if (hng_check(argc, argv)) return 0;
    hng_app_t app;
    if (hng_open(&app) != 0) return 1;
    if (app.entry && strcmp(app.entry, "device") == 0 && app.args && app.args[0]) {
        snprintf(device, sizeof(device), "%s", app.args);
        start(&app);
    } else {
        call_list = hng_hub_call(&app, "plugin.pair.targets", NULL);
        show(&app);
    }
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
        /* the Hub ends a session that waits too long: its stage says so */
        if (running() && hng_now_ms() - poll_ms >= 1000) {
            poll_ms = hng_now_ms();
            call_status = hng_hub_call(&app, "plugin.pair.status", NULL);
        }
    }
    cancel(&app);
    hng_close(&app);
    return 0;
}
