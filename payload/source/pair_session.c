/* The pairing session of network devices (pair_session.h) */
#define _GNU_SOURCE
#include "pair_session.h"
#include "net_discover.h"
#include "http_api_plugins.h"
#include "plugin_mgr.h"
#include "plugin_connect.h"
#include "config_store.h"
#include "hub_events.h"
#include "http_util.h"
#include "net_device.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <ctype.h>
#include <errno.h>
#include <fnmatch.h>
#include <pthread.h>
#include <time.h>
#include <unistd.h>
#include <sys/socket.h>
#include <sys/time.h>
#include <netinet/in.h>
#include <arpa/inet.h>

#define PS_IDLE_END_S      300     /* a session nobody touched for 5 min ends */
#define PS_MDNS_MS         2500
#define PS_SSDP_MS         2000
#define PS_LOOP_RESP_MAX   (300 * 1024)
#define PS_MAP_MAX         (262144 + 4096)
#define PS_RF_API_PORT     8092
#define PS_MAX_SLOTS       6
#define PS_BACKUP_SUFFIX   ".before-pair"
#define PS_MERGE_SUFFIX    ".before-merge"
#define PS_IR_WHEN         "prefer_ir"  /* the plugin setting that sends a merged command as IR */

#ifndef HARMONY_DATA_DIR
#define HARMONY_DATA_DIR "/data/harmony"
#endif

enum ps_job { JOB_NONE, JOB_DISCOVER, JOB_START, JOB_PIN, JOB_FINISH, JOB_MERGE };

static struct {
    pthread_mutex_t lock;
    int http_port;
    /* state */
    char stage[24];
    char plugin[64], plugin_name[96];
    char host[64];
    int port;
    int pin_length;
    char message[192], error[192];
    char started_by[24];
    char device_id[32], device_name[128];
    char merge_id[32], merge_name[128]; /* the IR device the plugin joins: one device, not two */
    cJSON *candidates;   /* array */
    cJSON *config;       /* the device's config: host, port and what the pairing learned */
    cJSON *activities;   /* suggestions */
    cJSON *result;
    time_t updated;
    time_t touched;
    unsigned gen;        /* bumped by a cancel or a new session: a running job's result is dropped */
    /* the next job's arguments */
    char job_plugin[64];
    char job_pin[32];
    cJSON *job_finish;
} S = { .lock = PTHREAD_MUTEX_INITIALIZER, .http_port = 8089, .stage = "idle" };

static void copy_s(char *out, size_t cap, const char *in) {
    if (!cap) return;
    snprintf(out, cap, "%s", in ? in : "");
}

/* ---- loopback HTTP: the finish saves through the daemon's own routes, so every check of a save
 * (device-save, activity-save, rf-mapping-save) applies as for any client ---- */

static int loop_http(int port, const char *method, const char *path, const char *body,
                     char **resp_out, int timeout_ms) {
    if (resp_out) *resp_out = NULL;
    int s = socket(AF_INET, SOCK_STREAM, 0);
    if (s < 0) return -1;
    struct timeval tv = { timeout_ms / 1000, (timeout_ms % 1000) * 1000 };
    setsockopt(s, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof(tv));
    setsockopt(s, SOL_SOCKET, SO_SNDTIMEO, &tv, sizeof(tv));
    struct sockaddr_in a;
    memset(&a, 0, sizeof(a));
    a.sin_family = AF_INET;
    a.sin_port = htons((uint16_t)port);
    a.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    if (connect(s, (struct sockaddr *)&a, sizeof(a)) != 0) {
        close(s);
        return -1;
    }
    size_t blen = body ? strlen(body) : 0;
    char head[512];
    int hl = snprintf(head, sizeof(head),
                      "%s %s HTTP/1.1\r\nHost: 127.0.0.1\r\nContent-Type: application/json\r\n"
                      "Content-Length: %zu\r\nConnection: close\r\n\r\n", method, path, blen);
    if (hl <= 0 || hl >= (int)sizeof(head) || send(s, head, (size_t)hl, MSG_NOSIGNAL) != hl) {
        close(s);
        return -1;
    }
    size_t off = 0;
    while (off < blen) {
        ssize_t w = send(s, body + off, blen - off, MSG_NOSIGNAL);
        if (w <= 0) {
            close(s);
            return -1;
        }
        off += (size_t)w;
    }
    size_t cap = 8192, len = 0;
    char *buf = malloc(cap + 1);
    if (!buf) {
        close(s);
        return -1;
    }
    while (1) {
        if (len == cap) {
            if (cap >= PS_LOOP_RESP_MAX) break;
            cap *= 2;
            char *nb = realloc(buf, cap + 1);
            if (!nb) break;
            buf = nb;
        }
        ssize_t r = recv(s, buf + len, cap - len, 0);
        if (r <= 0) break;
        len += (size_t)r;
    }
    close(s);
    buf[len] = '\0';
    int code = 0;
    if (len < 12 || sscanf(buf, "HTTP/1.%*d %d", &code) != 1) {
        free(buf);
        return -1;
    }
    char *b = strstr(buf, "\r\n\r\n");
    if (resp_out && b) {
        *resp_out = strdup(b + 4);
    }
    free(buf);
    return code;
}

static cJSON *loop_json(const char *method, const char *path, const cJSON *body, int *code_out) {
    char *txt = body ? cJSON_PrintUnformatted(body) : NULL;
    char *resp = NULL;
    int code = loop_http(S.http_port, method, path, txt, &resp, 8000);
    free(txt);
    if (code_out) *code_out = code;
    cJSON *j = resp ? cJSON_Parse(resp) : NULL;
    free(resp);
    return j;
}

/* ---- state ---- */

/* Caller holds the lock */
static cJSON *state_json_locked(void) {
    cJSON *o = cJSON_CreateObject();
    if (!o) return NULL;
    cJSON_AddBoolToObject(o, "ok", 1);
    cJSON_AddStringToObject(o, "stage", S.stage);
    cJSON_AddStringToObject(o, "plugin", S.plugin);
    cJSON_AddStringToObject(o, "plugin_name", S.plugin_name);
    cJSON_AddStringToObject(o, "host", S.host);
    cJSON_AddNumberToObject(o, "port", S.port);
    cJSON_AddItemToObject(o, "candidates", S.candidates ? cJSON_Duplicate(S.candidates, 1) : cJSON_CreateArray());
    cJSON_AddNumberToObject(o, "pin_length", S.pin_length);
    cJSON_AddStringToObject(o, "message", S.message);
    cJSON_AddStringToObject(o, "device_id", S.device_id);
    cJSON_AddStringToObject(o, "device_name", S.device_name);
    if (S.merge_id[0]) {
        cJSON *mg = cJSON_AddObjectToObject(o, "merge_into");
        cJSON_AddStringToObject(mg, "id", S.merge_id);
        cJSON_AddStringToObject(mg, "name", S.merge_name);
    } else {
        cJSON_AddNullToObject(o, "merge_into");
    }
    cJSON_AddItemToObject(o, "activities", S.activities ? cJSON_Duplicate(S.activities, 1) : cJSON_CreateArray());
    if (S.result) cJSON_AddItemToObject(o, "result", cJSON_Duplicate(S.result, 1));
    else cJSON_AddNullToObject(o, "result");
    if (S.error[0]) cJSON_AddStringToObject(o, "error", S.error);
    else cJSON_AddNullToObject(o, "error");
    cJSON_AddStringToObject(o, "started_by", S.started_by);
    cJSON_AddNumberToObject(o, "updated", (double)S.updated);
    return o;
}

cJSON *pair_session_state(void) {
    pthread_mutex_lock(&S.lock);
    cJSON *o = state_json_locked();
    pthread_mutex_unlock(&S.lock);
    return o;
}

/* What hub_rf needs to show the session on a remote: small, no activity list */
static cJSON *rf_state_json_locked(void) {
    cJSON *o = cJSON_CreateObject();
    if (!o) return NULL;
    cJSON_AddStringToObject(o, "stage", S.stage);
    cJSON_AddStringToObject(o, "plugin_name", S.plugin_name);
    cJSON_AddStringToObject(o, "device_name", S.device_name[0] ? S.device_name : S.plugin_name);
    cJSON_AddNumberToObject(o, "pin_length", S.pin_length);
    cJSON_AddStringToObject(o, "message", S.error[0] ? S.error : S.message);
    cJSON_AddStringToObject(o, "started_by", S.started_by);
    cJSON *c = cJSON_AddArrayToObject(o, "candidates");
    const cJSON *it = NULL;
    int n = 0;
    cJSON_ArrayForEach(it, S.candidates) {
        if (n++ >= 8) break;
        const cJSON *nm = cJSON_GetObjectItemCaseSensitive(it, "name");
        const cJSON *dv = cJSON_GetObjectItemCaseSensitive(it, "device_id");
        cJSON *co = cJSON_CreateObject();
        cJSON_AddStringToObject(co, "name", cJSON_IsString(nm) ? nm->valuestring : "?");
        cJSON_AddBoolToObject(co, "known", cJSON_IsString(dv) && dv->valuestring[0]);
        cJSON_AddItemToArray(c, co);
    }
    /* The activities the remote may offer: id, name and the suggestion */
    cJSON *acts = cJSON_AddArrayToObject(o, "activities");
    cJSON_ArrayForEach(it, S.activities) {
        const cJSON *sg = cJSON_GetObjectItemCaseSensitive(it, "suggest");
        if (!cJSON_IsString(sg) || strcmp(sg->valuestring, "replace") != 0) continue;
        cJSON *a = cJSON_CreateObject();
        cJSON_AddItemToObject(a, "id", cJSON_Duplicate(cJSON_GetObjectItemCaseSensitive(it, "id"), 1));
        cJSON_AddItemToObject(a, "name", cJSON_Duplicate(cJSON_GetObjectItemCaseSensitive(it, "name"), 1));
        cJSON_AddItemToObject(a, "replaces", cJSON_Duplicate(cJSON_GetObjectItemCaseSensitive(it, "replaces"), 1));
        cJSON_AddItemToArray(acts, a);
    }
    return o;
}

/* Sends the state out: the event bus (WebSocket, MQTT) and hub_rf. Without the lock. */
static void publish(void) {
    pthread_mutex_lock(&S.lock);
    S.updated = time(NULL);
    cJSON *ev = state_json_locked();
    cJSON *rf = rf_state_json_locked();
    pthread_mutex_unlock(&S.lock);
    if (ev) hub_events_emit(HUB_EV_PAIR_SESSION, ev);
    if (rf) {
        char *t = cJSON_PrintUnformatted(rf);
        cJSON_Delete(rf);
        if (t) {
            char *resp = NULL;
            (void)loop_http(PS_RF_API_PORT, "POST", "/api/rf/pair-state", t, &resp, 500);
            free(resp);
            free(t);
        }
    }
}

/* Caller holds the lock */
static void reset_locked(void) {
    copy_s(S.stage, sizeof(S.stage), "idle");
    S.plugin[0] = S.plugin_name[0] = S.host[0] = '\0';
    S.port = 0;
    S.pin_length = 0;
    S.message[0] = S.error[0] = S.started_by[0] = '\0';
    S.device_id[0] = S.device_name[0] = '\0';
    S.merge_id[0] = S.merge_name[0] = '\0';
    cJSON_Delete(S.candidates); S.candidates = NULL;
    cJSON_Delete(S.config); S.config = NULL;
    cJSON_Delete(S.activities); S.activities = NULL;
    cJSON_Delete(S.result); S.result = NULL;
    cJSON_Delete(S.job_finish); S.job_finish = NULL;
    S.gen++;
}

static void set_stage(const char *stage, const char *message) {
    pthread_mutex_lock(&S.lock);
    copy_s(S.stage, sizeof(S.stage), stage);
    copy_s(S.message, sizeof(S.message), message);
    if (strcmp(stage, "error") != 0) S.error[0] = '\0';
    pthread_mutex_unlock(&S.lock);
    publish();
}

static void set_error(const char *msg) {
    pthread_mutex_lock(&S.lock);
    copy_s(S.stage, sizeof(S.stage), "error");
    copy_s(S.error, sizeof(S.error), msg);
    pthread_mutex_unlock(&S.lock);
    publish();
}

static int session_busy_locked(void) {
    return strcmp(S.stage, "idle") != 0 && strcmp(S.stage, "done") != 0 && strcmp(S.stage, "error") != 0;
}

/* ---- manifests ---- */

static const char *json_str(const cJSON *o, const char *k) {
    const cJSON *v = o ? cJSON_GetObjectItemCaseSensitive(o, k) : NULL;
    return cJSON_IsString(v) ? v->valuestring : NULL;
}

/* "txt:rpMd", "header:server", "instance" or "host": a value of a discovery result */
static void result_field(const net_disc_result_t *r, const char *spec, char *out, size_t out_sz) {
    out[0] = '\0';
    if (!spec || !spec[0] || strcmp(spec, "instance") == 0) {
        copy_s(out, out_sz, r->instance);
    } else if (strncmp(spec, "txt:", 4) == 0) {
        net_disc_txt_get(r, spec + 4, out, out_sz);
    } else if (strcasecmp(spec, "header:server") == 0) {
        copy_s(out, out_sz, r->server);
    } else if (strcasecmp(spec, "header:location") == 0) {
        copy_s(out, out_sz, r->location);
    } else if (strcmp(spec, "host") == 0) {
        copy_s(out, out_sz, r->host);
    }
}

static void lower(char *s) {
    for (; *s; s++) *s = (char)tolower((unsigned char)*s);
}

/* Glob, case not significant */
static int glob_match(const char *pattern, const char *text) {
    char p[160], t[256];
    copy_s(p, sizeof(p), pattern);
    copy_s(t, sizeof(t), text);
    lower(p);
    lower(t);
    return fnmatch(p, t, 0) == 0;
}

/* discovery.match: {"txt:rpMd": "AppleTV*", ...}; every key must match */
static int result_matches(const net_disc_result_t *r, const cJSON *match) {
    if (!cJSON_IsObject(match)) return 1;
    const cJSON *m = NULL;
    cJSON_ArrayForEach(m, match) {
        if (!cJSON_IsString(m) || !m->string) continue;
        char v[160];
        result_field(r, m->string, v, sizeof(v));
        if (!glob_match(m->valuestring, v)) return 0;
    }
    return 1;
}

static int list_has(const cJSON *arr, const char *s) {
    const cJSON *it = NULL;
    cJSON_ArrayForEach(it, arr) {
        if (cJSON_IsString(it) && strcasecmp(it->valuestring, s) == 0) return 1;
    }
    return 0;
}

/* The id of the device that already uses this plugin and host, "" when none */
static void device_for_host(const char *plugin, const char *host, char *out, size_t out_sz, char *name, size_t name_sz) {
    out[0] = '\0';
    if (name_sz) name[0] = '\0';
    cfg_snap_t *snap = NULL;
    const cJSON *root = config_store_devices_acquire(&snap);
    const cJSON *devs = root ? cJSON_GetObjectItemCaseSensitive(root, "devices") : NULL;
    const cJSON *d = NULL;
    cJSON_ArrayForEach(d, devs) {
        /* a combined device holds the plugin's settings under "plugins" */
        if (!device_has_plugin_id(d, plugin)) continue;
        const cJSON *cfg = device_plugin_config(d, plugin);
        const char *h = json_str(cfg, "host");
        if (h && strcmp(h, host) == 0) {
            const cJSON *id = cJSON_GetObjectItemCaseSensitive(d, "id");
            if (cJSON_IsString(id)) copy_s(out, out_sz, id->valuestring);
            else if (cJSON_IsNumber(id)) snprintf(out, out_sz, "%d", id->valueint);
            copy_s(name, name_sz, json_str(d, "name"));
            break;
        }
    }
    config_store_release(&snap);
}

/* ---- discovery ---- */

static void job_discover(const char *only_plugin, unsigned gen) {
    cJSON *plugs = plugin_mgr_get_installed_json();
    const char *mdns[16], *ssdp[16];
    int nm = 0, ns = 0;
    cJSON *discs = cJSON_CreateObject(); /* plugin id -> its discovery block */
    const cJSON *p = NULL;
    cJSON_ArrayForEach(p, plugs) {
        const char *id = json_str(p, "id");
        if (!id || (only_plugin && only_plugin[0] && strcmp(id, only_plugin) != 0)) continue;
        cJSON *d = plugin_mgr_get_manifest_item(id, "discovery");
        if (!cJSON_IsObject(d)) {
            cJSON_Delete(d);
            continue;
        }
        const cJSON *it = NULL;
        cJSON_ArrayForEach(it, cJSON_GetObjectItemCaseSensitive(d, "mdns")) {
            int dup = 0;
            for (int i = 0; i < nm; i++) dup |= cJSON_IsString(it) && strcasecmp(mdns[i], it->valuestring) == 0;
            if (cJSON_IsString(it) && !dup && nm < 16 && strlen(it->valuestring) < 60) mdns[nm++] = it->valuestring;
        }
        cJSON_ArrayForEach(it, cJSON_GetObjectItemCaseSensitive(d, "ssdp")) {
            int dup = 0;
            for (int i = 0; i < ns; i++) dup |= cJSON_IsString(it) && strcasecmp(ssdp[i], it->valuestring) == 0;
            if (cJSON_IsString(it) && !dup && ns < 16 && strlen(it->valuestring) < 60) ssdp[ns++] = it->valuestring;
        }
        cJSON_AddItemToObject(discs, id, d);
    }

    net_disc_list_t *lp = calloc(1, sizeof(*lp));
    if (!lp) {
        cJSON_Delete(discs);
        cJSON_Delete(plugs);
        return;
    }
    if (nm) net_disc_mdns_browse(mdns, nm, PS_MDNS_MS, lp);
    if (ns) net_disc_ssdp_search(ssdp, ns, PS_SSDP_MS, lp);

    cJSON *cands = cJSON_CreateArray();
    int idx = 0;
    for (int i = 0; i < lp->count; i++) {
        const net_disc_result_t *r = &lp->r[i];
        if (!r->host[0]) continue;
        const cJSON *d = NULL;
        cJSON_ArrayForEach(d, discs) {
            int is_mdns = list_has(cJSON_GetObjectItemCaseSensitive(d, "mdns"), r->service);
            int is_ssdp = list_has(cJSON_GetObjectItemCaseSensitive(d, "ssdp"), r->service);
            if (!is_mdns && !is_ssdp) continue;
            if (!result_matches(r, cJSON_GetObjectItemCaseSensitive(d, "match"))) continue;
            /* one candidate per plugin and address */
            int dup = 0;
            const cJSON *c = NULL;
            cJSON_ArrayForEach(c, cands) {
                const char *cp = json_str(c, "plugin"), *ch = json_str(c, "host");
                dup |= cp && ch && strcmp(cp, d->string) == 0 && strcmp(ch, r->host) == 0;
            }
            if (dup) continue;
            const char *pname = d->string;
            const cJSON *pl = NULL;
            cJSON_ArrayForEach(pl, plugs) {
                const char *id = json_str(pl, "id");
                if (id && strcmp(id, d->string) == 0 && json_str(pl, "name")) pname = json_str(pl, "name");
            }
            char name[128], model[96];
            const char *name_from = json_str(d, "name_from");
            result_field(r, name_from ? name_from : (is_mdns ? "instance" : "header:server"), name, sizeof(name));
            if (!name[0] || (is_ssdp && !name_from)) snprintf(name, sizeof(name), "%s (%s)", pname, r->host);
            result_field(r, json_str(d, "model_from") ? json_str(d, "model_from") : "none", model, sizeof(model));
            char dev_id[32], dev_name[128];
            device_for_host(d->string, r->host, dev_id, sizeof(dev_id), dev_name, sizeof(dev_name));
            cJSON *c2 = cJSON_CreateObject();
            cJSON_AddNumberToObject(c2, "index", idx++);
            cJSON_AddStringToObject(c2, "plugin", d->string);
            cJSON_AddStringToObject(c2, "plugin_name", pname);
            cJSON_AddStringToObject(c2, "name", name);
            cJSON_AddStringToObject(c2, "model", model);
            cJSON_AddStringToObject(c2, "host", r->host);
            cJSON_AddNumberToObject(c2, "port", r->port);
            if (dev_id[0]) {
                cJSON_AddStringToObject(c2, "device_id", dev_id);
                cJSON_AddStringToObject(c2, "device_name", dev_name);
            } else {
                cJSON_AddNullToObject(c2, "device_id");
            }
            cJSON_AddItemToArray(cands, c2);
        }
    }
    free(lp);
    cJSON_Delete(discs);
    cJSON_Delete(plugs);

    pthread_mutex_lock(&S.lock);
    if (gen != S.gen) {
        pthread_mutex_unlock(&S.lock);
        cJSON_Delete(cands);
        return;
    }
    cJSON_Delete(S.candidates);
    S.candidates = cands;
    int n = cJSON_GetArraySize(cands);
    copy_s(S.stage, sizeof(S.stage), "choose");
    if (n == 0) copy_s(S.message, sizeof(S.message), nm || ns ? "No device found. Is it on and on this network?" :
                                                    "No installed plugin can search the network");
    else snprintf(S.message, sizeof(S.message), "Found %d device%s", n, n == 1 ? "" : "s");
    pthread_mutex_unlock(&S.lock);
    publish();
}

/* ---- activity suggestions ---- */

static void id_of(const cJSON *j, char *out, size_t out_sz) {
    out[0] = '\0';
    if (cJSON_IsString(j)) copy_s(out, out_sz, j->valuestring);
    else if (cJSON_IsNumber(j)) snprintf(out, out_sz, "%d", j->valueint);
}

int pair_device_matches(const cJSON *dev, const cJSON *rules) {
    const cJSON *rule = NULL;
    cJSON_ArrayForEach(rule, rules) {
        if (!cJSON_IsObject(rule) || !rule->child) continue;
        int all = 1;
        const cJSON *f = NULL;
        cJSON_ArrayForEach(f, rule) {
            const char *v = f->string ? json_str(dev, f->string) : NULL;
            if (!cJSON_IsString(f) || !v || !glob_match(f->valuestring, v)) all = 0;
        }
        if (all) return 1;
    }
    return 0;
}

static int str_eq(const cJSON *j, const char *s);

/* ---- one device, not two: a network plugin joins the IR device it replaces ---- */

/* A device plugin can join, so that it becomes one combined device: an IR device (no plugin, no
 * network connection, not Bluetooth or MQTT), or a combined device without a main plugin */
static int merge_target_ok(const cJSON *d, const char *plugin) {
    if (!cJSON_IsObject(d) || device_has_plugin_id(d, plugin) || plugin_mgr_device_plugin_id(d, NULL, 0)) return 0;
    if (device_is_combined(d)) return 1;
    if (net_device_kind(d)) return 0;
    const char *t = json_str(d, "type");
    if (t && (strcasecmp(t, "MQTT") == 0 || strcasecmp(t, "BT") == 0 || strcasecmp(t, "BTHID") == 0 ||
              strcasestr(t, "bluetooth"))) return 0;
    const cJSON *jm = cJSON_GetObjectItemCaseSensitive(d, "mqttEnabled");
    return !(cJSON_IsTrue(jm) || (cJSON_IsNumber(jm) && jm->valueint > 0));
}

/* A copy of the stored device id, or NULL */
static cJSON *device_copy(const char *id) {
    cJSON *out = NULL;
    cfg_snap_t *snap = NULL;
    const cJSON *root = config_store_devices_acquire(&snap);
    const cJSON *d = NULL;
    cJSON_ArrayForEach(d, root ? cJSON_GetObjectItemCaseSensitive(root, "devices") : NULL) {
        if (!out && str_eq(cJSON_GetObjectItemCaseSensitive(d, "id"), id)) out = cJSON_Duplicate(d, 1);
    }
    config_store_release(&snap);
    return out;
}

/* The device a pairing of plugin merges into: one its replaces_match names that it can join,
 * the one an activity suggestion replaces first (acts). None for a plugin without the rules. */
static void find_merge_target(const char *plugin, const cJSON *acts, char *out, size_t out_sz,
                              char *name, size_t name_sz) {
    out[0] = name[0] = '\0';
    cJSON *rules = plugin_mgr_get_manifest_item(plugin, "replaces_match");
    if (!cJSON_IsArray(rules) || !cJSON_GetArraySize(rules)) {
        cJSON_Delete(rules);
        return;
    }
    int best = 0;
    cfg_snap_t *snap = NULL;
    const cJSON *root = config_store_devices_acquire(&snap);
    const cJSON *d = NULL;
    cJSON_ArrayForEach(d, root ? cJSON_GetObjectItemCaseSensitive(root, "devices") : NULL) {
        if (!merge_target_ok(d, plugin) || !pair_device_matches(d, rules)) continue;
        char did[32];
        id_of(cJSON_GetObjectItemCaseSensitive(d, "id"), did, sizeof(did));
        if (!did[0]) continue;
        int score = 1;
        const cJSON *a = NULL;
        cJSON_ArrayForEach(a, acts) {
            if (str_eq(cJSON_GetObjectItemCaseSensitive(a, "replaces"), did)) score = 2;
        }
        if (score > best) {
            best = score;
            copy_s(out, out_sz, did);
            copy_s(name, name_sz, json_str(d, "name") ? json_str(d, "name") : did);
        }
    }
    config_store_release(&snap);
    cJSON_Delete(rules);
}

/* The device-save that makes target the combined device of plugin: the plugin's commands first,
 * each taking over the IR command of its name (its code stays, as the IR alternative sent while
 * the plugin setting PS_IR_WHEN is on, and so does its id: bindings that name it still find it),
 * then the IR commands the plugin has no command for. One command per name, so a key or step
 * that names a command finds one. names gets the names of the plugin commands. */
static cJSON *merged_device_save(const cJSON *target, const char *plugin, const cJSON *config,
                                 const cJSON *plugin_cmds, cJSON *names) {
    int combined = device_is_combined(target);
    char tid[32];
    id_of(cJSON_GetObjectItemCaseSensitive(target, "id"), tid, sizeof(tid));
    cJSON *save = cJSON_CreateObject();
    cJSON_AddStringToObject(save, "deviceId", tid);
    cJSON_AddStringToObject(save, "type", "Combined");
    cJSON_AddStringToObject(save, "plugin", plugin);
    cJSON_AddItemToObject(save, "config", config ? cJSON_Duplicate(config, 1) : cJSON_CreateObject());
    cJSON *plugins = cJSON_AddObjectToObject(save, "plugins");
    const cJSON *pc = NULL;
    cJSON_ArrayForEach(pc, cJSON_GetObjectItemCaseSensitive(target, "plugins")) {
        if (pc->string && strcmp(pc->string, plugin) != 0) cJSON_AddItemToObject(plugins, pc->string, cJSON_Duplicate(pc, 1));
    }
    cJSON_AddItemToObject(plugins, plugin, config ? cJSON_Duplicate(config, 1) : cJSON_CreateObject());
    cJSON *tr = cJSON_AddArrayToObject(save, "transports");
    const cJSON *t = NULL;
    if (combined) {
        cJSON_ArrayForEach(t, cJSON_GetObjectItemCaseSensitive(target, "transports")) {
            if (cJSON_IsString(t) && !list_has(tr, t->valuestring)) cJSON_AddItemToArray(tr, cJSON_CreateString(t->valuestring));
        }
    }
    if (!cJSON_GetArraySize(tr)) cJSON_AddItemToArray(tr, cJSON_CreateString("ir"));
    if (!list_has(tr, "plugin")) cJSON_AddItemToArray(tr, cJSON_CreateString("plugin"));

    const cJSON *tcmds = cJSON_GetObjectItemCaseSensitive(target, "commands");
    int n = cJSON_GetArraySize(tcmds);
    char *used = calloc((size_t)n + 1, 1);
    cJSON *cmds = cJSON_AddArrayToObject(save, "commands");
    const cJSON *c = NULL;
    cJSON_ArrayForEach(c, plugin_cmds) {
        const char *cn = json_str(c, "name");
        if (!cn || !cn[0] || list_has(names, cn)) continue;
        cJSON *nc = cJSON_Duplicate(c, 1);
        cJSON_DeleteItemFromObjectCaseSensitive(nc, "transport");
        cJSON_DeleteItemFromObjectCaseSensitive(nc, "plugin");
        cJSON_AddStringToObject(nc, "transport", "plugin");
        cJSON_AddStringToObject(nc, "plugin", plugin);
        const char *kc = json_str(nc, "keyCode");
        if (kc && !cJSON_GetObjectItemCaseSensitive(nc, "raw")) cJSON_AddStringToObject(nc, "raw", kc);
        int i = 0;
        cJSON_ArrayForEach(t, tcmds) {
            const char *tn = json_str(t, "name");
            if (used && !used[i] && tn && strcmp(tn, cn) == 0 &&
                (!combined || device_command_transport(target, t) == DEV_TR_IR)) {
                const char *ir = json_str(t, "keyCode");
                if (!ir || !ir[0]) ir = json_str(t, "raw");
                if (ir && ir[0]) {
                    used[i] = 1;
                    static const char *const drop[] = { "id", "irKeyCode", "irWhen", "port", "repeats" };
                    for (size_t k = 0; k < sizeof(drop) / sizeof(drop[0]); k++) cJSON_DeleteItemFromObjectCaseSensitive(nc, drop[k]);
                    const cJSON *tid_j = cJSON_GetObjectItemCaseSensitive(t, "id");
                    if (cJSON_IsString(tid_j)) cJSON_AddStringToObject(nc, "id", tid_j->valuestring);
                    cJSON_AddStringToObject(nc, "irKeyCode", ir);
                    cJSON_AddStringToObject(nc, "irWhen", PS_IR_WHEN);
                    const cJSON *pj = cJSON_GetObjectItemCaseSensitive(t, "port");
                    const cJSON *rj = cJSON_GetObjectItemCaseSensitive(t, "repeats");
                    if (pj) cJSON_AddItemToObject(nc, "port", cJSON_Duplicate(pj, 1));
                    if (rj) cJSON_AddItemToObject(nc, "repeats", cJSON_Duplicate(rj, 1));
                    break;
                }
            }
            i++;
        }
        cJSON_AddItemToArray(cmds, nc);
        cJSON_AddItemToArray(names, cJSON_CreateString(cn));
    }
    int i = 0;
    cJSON_ArrayForEach(t, tcmds) {
        if (!used || !used[i]) {
            cJSON *nc = cJSON_Duplicate(t, 1);
            if (!combined && !cJSON_GetObjectItemCaseSensitive(nc, "transport")) cJSON_AddStringToObject(nc, "transport", "ir");
            cJSON_AddItemToArray(cmds, nc);
        }
        i++;
    }
    free(used);
    return save;
}

/* Points every reference to device from at device into: "deviceId", "targetDevice" and
 * "numpadDevice" values, and "deviceIds" lists (into once). Returns how many it changed. */
static int retarget_refs(cJSON *node, const char *from, const char *into) {
    int n = 0;
    cJSON *next = NULL;
    for (cJSON *c = node ? node->child : NULL; c; c = next) {
        next = c->next;
        if (c->string && (strcmp(c->string, "deviceId") == 0 || strcmp(c->string, "targetDevice") == 0 ||
                          strcmp(c->string, "numpadDevice") == 0) && str_eq(c, from)) {
            cJSON_ReplaceItemViaPointer(node, c, cJSON_CreateString(into));
            n++;
        } else if (c->string && strcmp(c->string, "deviceIds") == 0 && cJSON_IsArray(c)) {
            int has_into = 0;
            const cJSON *e0 = NULL;
            cJSON_ArrayForEach(e0, c) has_into |= str_eq(e0, into);
            cJSON *en = NULL;
            for (cJSON *e = c->child; e; e = en) {
                en = e->next;
                if (!str_eq(e, from)) continue;
                if (has_into) cJSON_Delete(cJSON_DetachItemViaPointer(c, e));
                else cJSON_ReplaceItemViaPointer(c, e, cJSON_CreateString(into));
                has_into = 1;
                n++;
            }
        } else if (cJSON_IsObject(c) || cJSON_IsArray(c)) {
            n += retarget_refs(c, from, into);
        }
    }
    return n;
}

/* Every activity, with what to suggest: "keep" (it uses the device already), "replace" (it uses a
 * device the plugin replaces, e.g. the IR Apple TV) or "skip" */
static cJSON *suggest_activities(const char *plugin, const char *dev_id) {
    cJSON *rules = plugin_mgr_get_manifest_item(plugin, "replaces_match");
    cfg_snap_t *ds = NULL, *as = NULL;
    const cJSON *droot = config_store_devices_acquire(&ds);
    const cJSON *aroot = config_store_activities_acquire(&as);
    const cJSON *devs = droot ? cJSON_GetObjectItemCaseSensitive(droot, "devices") : NULL;
    const cJSON *acts = aroot ? cJSON_GetObjectItemCaseSensitive(aroot, "activities") : NULL;
    cJSON *out = cJSON_CreateArray();
    const cJSON *a = NULL;
    cJSON_ArrayForEach(a, acts) {
        char aid[32];
        id_of(cJSON_GetObjectItemCaseSensitive(a, "id"), aid, sizeof(aid));
        if (!aid[0]) continue;
        cJSON *o = cJSON_CreateObject();
        cJSON_AddStringToObject(o, "id", aid);
        cJSON_AddStringToObject(o, "name", json_str(a, "name") ? json_str(a, "name") : aid);
        cJSON *uses = cJSON_AddArrayToObject(o, "uses");
        const char *suggest = "skip";
        char replaces[32] = "";
        const cJSON *u = NULL;
        cJSON_ArrayForEach(u, cJSON_GetObjectItemCaseSensitive(a, "deviceIds")) {
            char uid[32];
            id_of(u, uid, sizeof(uid));
            if (!uid[0]) continue;
            cJSON_AddItemToArray(uses, cJSON_CreateString(uid));
            if (dev_id && dev_id[0] && strcmp(uid, dev_id) == 0) {
                suggest = "keep";
                continue;
            }
            if (strcmp(suggest, "keep") == 0 || replaces[0]) continue;
            const cJSON *d = NULL;
            cJSON_ArrayForEach(d, devs) {
                char did[32];
                id_of(cJSON_GetObjectItemCaseSensitive(d, "id"), did, sizeof(did));
                if (strcmp(did, uid) != 0) continue;
                if (!device_has_plugin_id(d, plugin) && pair_device_matches(d, rules)) {
                    copy_s(replaces, sizeof(replaces), uid);
                    suggest = "replace";
                }
            }
        }
        cJSON_AddStringToObject(o, "suggest", suggest);
        if (replaces[0] && strcmp(suggest, "replace") == 0) cJSON_AddStringToObject(o, "replaces", replaces);
        else cJSON_AddNullToObject(o, "replaces");
        cJSON_AddItemToArray(out, o);
    }
    config_store_release(&ds);
    config_store_release(&as);
    cJSON_Delete(rules);
    return out;
}

/* ---- pairing ---- */

static void enter_paired(const cJSON *learned, unsigned gen) {
    pthread_mutex_lock(&S.lock);
    if (gen != S.gen) {
        pthread_mutex_unlock(&S.lock);
        return;
    }
    if (!S.config) S.config = cJSON_CreateObject();
    cJSON_DeleteItemFromObjectCaseSensitive(S.config, "host");
    cJSON_AddStringToObject(S.config, "host", S.host);
    if (S.port > 0) {
        cJSON_DeleteItemFromObjectCaseSensitive(S.config, "port");
        cJSON_AddNumberToObject(S.config, "port", S.port);
    }
    const cJSON *it = NULL;
    cJSON_ArrayForEach(it, learned) {
        if (!it->string) continue;
        cJSON_DeleteItemFromObjectCaseSensitive(S.config, it->string);
        cJSON_AddItemToObject(S.config, it->string, cJSON_Duplicate(it, 1));
    }
    const cJSON *h = cJSON_GetObjectItemCaseSensitive(S.config, "host");
    if (cJSON_IsString(h)) copy_s(S.host, sizeof(S.host), h->valuestring);
    char plugin[64], dev_id[32];
    copy_s(plugin, sizeof(plugin), S.plugin);
    copy_s(dev_id, sizeof(dev_id), S.device_id);
    pthread_mutex_unlock(&S.lock);

    cJSON *acts = suggest_activities(plugin, dev_id);
    /* a new device joins the IR device it replaces (unless the finish says merge: false) */
    char merge_id[32] = "", merge_name[128] = "";
    if (!dev_id[0]) find_merge_target(plugin, acts, merge_id, sizeof(merge_id), merge_name, sizeof(merge_name));
    pthread_mutex_lock(&S.lock);
    if (gen == S.gen) {
        cJSON_Delete(S.activities);
        S.activities = acts;
        acts = NULL;
        copy_s(S.merge_id, sizeof(S.merge_id), merge_id);
        copy_s(S.merge_name, sizeof(S.merge_name), merge_name);
        copy_s(S.stage, sizeof(S.stage), "paired");
        copy_s(S.message, sizeof(S.message), "Paired. Name it and choose its activities.");
        S.error[0] = '\0';
    }
    pthread_mutex_unlock(&S.lock);
    cJSON_Delete(acts);
    publish();
}

static void job_start(unsigned gen) {
    pthread_mutex_lock(&S.lock);
    char plugin[64], host[64];
    copy_s(plugin, sizeof(plugin), S.plugin);
    copy_s(host, sizeof(host), S.host);
    int port = S.port;
    pthread_mutex_unlock(&S.lock);

    cJSON *pairing = plugin_mgr_get_manifest_item(plugin, "pairing");
    const cJSON *sup = pairing ? cJSON_GetObjectItemCaseSensitive(pairing, "supported") : NULL;
    if (!pairing || (sup && !cJSON_IsTrue(sup))) {
        /* nothing to pair (a Roku answers anyone on the network) */
        cJSON_Delete(pairing);
        enter_paired(NULL, gen);
        return;
    }
    const cJSON *pl = cJSON_GetObjectItemCaseSensitive(pairing, "pin_length");
    const cJSON *to = cJSON_GetObjectItemCaseSensitive(pairing, "timeout_s");
    int timeout_s = cJSON_IsNumber(to) ? to->valueint : 30;
    if (timeout_s < 5) timeout_s = 5;
    if (timeout_s > 120) timeout_s = 120;
    pthread_mutex_lock(&S.lock);
    S.pin_length = cJSON_IsNumber(pl) ? pl->valueint : 4;
    pthread_mutex_unlock(&S.lock);
    cJSON_Delete(pairing);

    set_stage("pairing", "Asking the device to pair");
    cJSON *res = plugin_pair_step(plugin, "start", host, port, NULL);
    const char *stage = json_str(res, "stage");
    const char *msg = json_str(res, "message");
    const cJSON *ok = cJSON_GetObjectItemCaseSensitive(res, "ok");
    if (!res || (ok && !cJSON_IsTrue(ok)) || !stage || strcmp(stage, "error") == 0) {
        pthread_mutex_lock(&S.lock);
        int cur = gen == S.gen;
        pthread_mutex_unlock(&S.lock);
        if (cur) set_error(msg ? msg : "The device did not answer the pairing");
        cJSON_Delete(res);
        return;
    }
    if (strcmp(stage, "done") == 0) {
        enter_paired(cJSON_GetObjectItemCaseSensitive(res, "config"), gen);
        cJSON_Delete(res);
        return;
    }
    if (strcmp(stage, "pin_required") == 0) {
        pthread_mutex_lock(&S.lock);
        int cur = gen == S.gen;
        pthread_mutex_unlock(&S.lock);
        if (cur) set_stage("pin_required", msg ? msg : "Enter the code shown on the device");
        cJSON_Delete(res);
        return;
    }
    /* listening or confirm_on_device: the plugin finishes on its own; poll its status */
    int is_listen = strcmp(stage, "listening") == 0;
    set_stage(is_listen ? "listening" : "confirm_on_device",
              msg ? msg : (is_listen ? "Waiting for the device" : "Accept the pairing on the device"));
    cJSON_Delete(res);
    for (int i = 0; i < timeout_s + 5; i++) {
        sleep(1);
        pthread_mutex_lock(&S.lock);
        int cur = gen == S.gen;
        pthread_mutex_unlock(&S.lock);
        if (!cur) return;
        cJSON *st = plugin_pair_step(plugin, "status", host, port, NULL);
        const char *sst = json_str(st, "stage");
        if (sst && strcmp(sst, "done") == 0) {
            enter_paired(cJSON_GetObjectItemCaseSensitive(st, "config"), gen);
            cJSON_Delete(st);
            return;
        }
        if (sst && strcmp(sst, "error") == 0) {
            set_error(json_str(st, "message") ? json_str(st, "message") : "Pairing failed");
            cJSON_Delete(st);
            return;
        }
        cJSON_Delete(st);
    }
    set_error("The device did not finish pairing in time");
}

static void job_pin(const char *pin, unsigned gen) {
    pthread_mutex_lock(&S.lock);
    char plugin[64], host[64];
    copy_s(plugin, sizeof(plugin), S.plugin);
    copy_s(host, sizeof(host), S.host);
    int port = S.port;
    pthread_mutex_unlock(&S.lock);
    set_stage("pairing", "Checking the code");
    cJSON *res = plugin_pair_step(plugin, "pin", host, port, pin);
    const char *stage = json_str(res, "stage");
    pthread_mutex_lock(&S.lock);
    int cur = gen == S.gen;
    pthread_mutex_unlock(&S.lock);
    if (cur && stage && strcmp(stage, "done") == 0) {
        enter_paired(cJSON_GetObjectItemCaseSensitive(res, "config"), gen);
    } else if (cur) {
        const char *m = json_str(res, "message");
        set_error(m ? m : "The code was not accepted. Start again for a new code.");
    }
    cJSON_Delete(res);
}

/* ---- finish: device, activities, keys ---- */

static int str_eq(const cJSON *j, const char *s) {
    char t[32];
    id_of(j, t, sizeof(t));
    return t[0] && strcmp(t, s) == 0;
}

int pair_replace_device_refs(cJSON *node, const char *old_id, const char *new_id, const cJSON *replaces,
                             const cJSON *new_cmds, cJSON *kept) {
    int n = 0;
    if (!node) return 0;
    if (cJSON_IsObject(node)) {
        cJSON *dev = cJSON_GetObjectItemCaseSensitive(node, "deviceId");
        if (dev && str_eq(dev, old_id)) {
            cJSON *cmd = cJSON_GetObjectItemCaseSensitive(node, "command");
            const char *c = cJSON_IsString(cmd) ? cmd->valuestring : NULL;
            const char *t = c ? json_str(replaces, c) : NULL;
            const char *want = t ? t : c;
            if (want && list_has(new_cmds, want)) {
                cJSON_ReplaceItemInObjectCaseSensitive(node, "deviceId", cJSON_CreateString(new_id));
                if (t) cJSON_ReplaceItemInObjectCaseSensitive(node, "command", cJSON_CreateString(want));
                n++;
            } else if (kept && c && !list_has(kept, c)) {
                cJSON_AddItemToArray(kept, cJSON_CreateString(c));
            }
        }
    }
    cJSON *ch = NULL;
    cJSON_ArrayForEach(ch, node) {
        if (cJSON_IsObject(ch) || cJSON_IsArray(ch)) n += pair_replace_device_refs(ch, old_id, new_id, replaces, new_cmds, kept);
    }
    return n;
}

static cJSON *key_binding(const char *dev_id, const char *cmd) {
    cJSON *b = cJSON_CreateObject();
    cJSON_AddStringToObject(b, "action", "device_cmd");
    cJSON_AddStringToObject(b, "command", cmd);
    cJSON_AddStringToObject(b, "deviceId", dev_id);
    cJSON_AddStringToObject(b, "type", "command");
    return b;
}

static int add_keys(cJSON *act_map, const cJSON *keys, const char *dev_id, const cJSON *dev_cmds) {
    int n = 0;
    const cJSON *k = NULL;
    cJSON_ArrayForEach(k, keys) {
        if (!k->string || !cJSON_IsString(k) || !list_has(dev_cmds, k->valuestring)) continue;
        const cJSON *cur = cJSON_GetObjectItemCaseSensitive(act_map, k->string);
        if (cJSON_IsObject(cur) && cur->child) continue; /* a key the user bound stays */
        cJSON_DeleteItemFromObjectCaseSensitive(act_map, k->string);
        cJSON_AddItemToObject(act_map, k->string, key_binding(dev_id, k->valuestring));
        n++;
    }
    return n;
}

int pair_add_remote_keys(cJSON *act_map, const cJSON *remote_keys, const char *dev_id, const cJSON *dev_cmds,
                         int screen) {
    if (!cJSON_IsObject(act_map) || !cJSON_IsObject(remote_keys)) return 0;
    int n = add_keys(act_map, cJSON_GetObjectItemCaseSensitive(remote_keys, "all"), dev_id, dev_cmds);
    if (!screen) return n;
    n += add_keys(act_map, cJSON_GetObjectItemCaseSensitive(remote_keys, "touchpad"), dev_id, dev_cmds);
    const cJSON *btns = cJSON_GetObjectItemCaseSensitive(remote_keys, "screen");
    if (!cJSON_IsArray(btns) || !cJSON_GetArraySize(btns)) return n;
    cJSON *sb = cJSON_GetObjectItemCaseSensitive(act_map, "screen_buttons");
    if (!cJSON_IsArray(sb)) {
        cJSON_DeleteItemFromObjectCaseSensitive(act_map, "screen_buttons");
        sb = cJSON_AddArrayToObject(act_map, "screen_buttons");
    }
    const cJSON *b = NULL;
    cJSON_ArrayForEach(b, btns) {
        const char *cmd = json_str(b, "command"), *label = json_str(b, "label");
        if (!cmd || !list_has(dev_cmds, cmd)) continue;
        int have = 0;
        const cJSON *e = NULL;
        cJSON_ArrayForEach(e, sb) {
            const char *ec = json_str(e, "command");
            const cJSON *ed = cJSON_GetObjectItemCaseSensitive(e, "deviceId");
            have |= ec && strcmp(ec, cmd) == 0 && ed && str_eq(ed, dev_id);
        }
        if (have) continue;
        cJSON *nb = key_binding(dev_id, cmd);
        cJSON_AddStringToObject(nb, "label", label ? label : cmd);
        cJSON_AddItemToArray(sb, nb);
        n++;
    }
    return n;
}

/* The command names of a device (devices.json) */
static cJSON *device_command_names(const char *dev_id) {
    cJSON *out = cJSON_CreateArray();
    cfg_snap_t *snap = NULL;
    const cJSON *root = config_store_devices_acquire(&snap);
    const cJSON *d = NULL;
    cJSON_ArrayForEach(d, cJSON_GetObjectItemCaseSensitive(root, "devices")) {
        if (!str_eq(cJSON_GetObjectItemCaseSensitive(d, "id"), dev_id)) continue;
        const cJSON *c = NULL;
        cJSON_ArrayForEach(c, cJSON_GetObjectItemCaseSensitive(d, "commands")) {
            const char *n = json_str(c, "name");
            if (n) cJSON_AddItemToArray(out, cJSON_CreateString(n));
        }
    }
    config_store_release(&snap);
    return out;
}

static void backup_file_as(const char *path, const char *suffix) {
    char *txt = read_file_text(path, PS_MAP_MAX * 4);
    if (!txt) return;
    char bak[256];
    snprintf(bak, sizeof(bak), "%s%s", path, suffix);
    if (write_file_atomic(bak, txt) != 0) printf("[-] Pairing: could not back up %s\n", path);
    free(txt);
}

static void backup_file(const char *path) {
    backup_file_as(path, PS_BACKUP_SUFFIX);
}

/* A remote with a screen: anything but the Companion and the Smart Control */
static int map_has_screen(const cJSON *map) {
    const char *r = json_str(map, "remote");
    return !(r && (strcasestr(r, "Companion") || strcasestr(r, "Smart Control")));
}

/* The plugin's default and optional commands, one per name */
static cJSON *plugin_command_list(const cJSON *dev_def) {
    cJSON *cmds = cJSON_CreateArray();
    const char *lists[2] = { "default_commands", "optional_commands" };
    for (int l = 0; l < 2; l++) {
        const cJSON *c = NULL;
        cJSON_ArrayForEach(c, cJSON_GetObjectItemCaseSensitive(dev_def, lists[l])) {
            const char *cn = json_str(c, "name");
            if (!cn) continue;
            int dup = 0;
            const cJSON *e = NULL;
            cJSON_ArrayForEach(e, cmds) dup |= json_str(e, "name") && strcmp(json_str(e, "name"), cn) == 0;
            if (!dup) cJSON_AddItemToArray(cmds, cJSON_Duplicate(c, 1));
        }
    }
    return cmds;
}

static void job_finish(cJSON *req, unsigned gen) {
    pthread_mutex_lock(&S.lock);
    char plugin[64], dev_id[32], merge_id[32];
    copy_s(plugin, sizeof(plugin), S.plugin);
    copy_s(dev_id, sizeof(dev_id), S.device_id);
    copy_s(merge_id, sizeof(merge_id), S.merge_id);
    cJSON *config = S.config ? cJSON_Duplicate(S.config, 1) : cJSON_CreateObject();
    char name[128];
    copy_s(name, sizeof(name), S.device_name[0] ? S.device_name : S.plugin_name);
    pthread_mutex_unlock(&S.lock);
    const char *rname = json_str(req, "name");
    if (rname && rname[0]) copy_s(name, sizeof(name), rname);

    set_stage("applying", "Saving the device and its activities");
    cJSON *result = cJSON_CreateObject();

    /* Backups of what this changes: one per file, the last pairing's */
    char path[160];
    backup_file(HARMONY_DATA_DIR "/config/devices.json");
    backup_file(HARMONY_DATA_DIR "/config/activities.json");
    for (int slot = 1; slot <= PS_MAX_SLOTS; slot++) {
        snprintf(path, sizeof(path), HARMONY_DATA_DIR "/remote_slot%d_map.json", slot);
        backup_file(path); /* nothing when the slot has no map */
    }

    /* 1. The device: a new one, the IR device it replaces made combined (merged), or the device
     * of an earlier pairing (re-pair) */
    cJSON *dev_def = plugin_mgr_get_device_definition(plugin);
    cJSON *save = NULL;
    int created = !dev_id[0];
    const cJSON *jmerge = cJSON_GetObjectItemCaseSensitive(req, "merge");
    cJSON *target = (created && merge_id[0] && !cJSON_IsFalse(jmerge)) ? device_copy(merge_id) : NULL;
    if (target && !merge_target_ok(target, plugin)) {
        cJSON_Delete(target);
        target = NULL;
    }
    int merged = target != NULL;
    cJSON *plugin_names = cJSON_CreateArray();
    if (merged) {
        created = 0;
        cJSON *pcmds = plugin_command_list(dev_def);
        save = merged_device_save(target, plugin, config, pcmds, plugin_names);
        cJSON_Delete(pcmds);
        /* the device keeps its name unless the finish gives one */
        if (rname && rname[0]) cJSON_AddStringToObject(save, "name", rname);
        else copy_s(name, sizeof(name), json_str(target, "name") ? json_str(target, "name") : name);
        cJSON_Delete(target);
    } else {
        save = cJSON_CreateObject();
        cJSON *known = created ? NULL : device_copy(dev_id);
        if (!created) cJSON_AddStringToObject(save, "deviceId", dev_id);
        cJSON_AddStringToObject(save, "name", name);
        if (known && device_is_combined(known)) {
            /* a combined device: only this plugin's settings change, its main plugin stays */
            char main_pid[64] = "";
            if (!plugin_mgr_device_plugin_id(known, main_pid, sizeof(main_pid))) copy_s(main_pid, sizeof(main_pid), plugin);
            cJSON_AddStringToObject(save, "plugin", main_pid);
            cJSON *pl = cJSON_AddObjectToObject(save, "plugins");
            const cJSON *pc = NULL;
            cJSON_ArrayForEach(pc, cJSON_GetObjectItemCaseSensitive(known, "plugins")) {
                if (pc->string && strcmp(pc->string, plugin) != 0) cJSON_AddItemToObject(pl, pc->string, cJSON_Duplicate(pc, 1));
            }
            cJSON_AddItemToObject(pl, plugin, cJSON_Duplicate(config, 1));
        } else {
            cJSON_AddStringToObject(save, "plugin", plugin);
            cJSON_AddItemToObject(save, "config", cJSON_Duplicate(config, 1));
        }
        cJSON_Delete(known);
        if (created) {
            char type[96];
            snprintf(type, sizeof(type), "plugin:%s", plugin);
            cJSON_AddStringToObject(save, "type", type);
            const char *mf = json_str(dev_def, "manufacturer");
            if (mf) cJSON_AddStringToObject(save, "manufacturer", mf);
            cJSON_AddItemToObject(save, "commands", plugin_command_list(dev_def));
        }
    }
    cJSON_Delete(config);
    int code = 0;
    cJSON *resp = loop_json("POST", "/api/device-save", save, &code);
    cJSON_Delete(save);
    cJSON_Delete(dev_def);
    char got_id[32] = "";
    id_of(resp ? cJSON_GetObjectItemCaseSensitive(resp, "deviceId") : NULL, got_id, sizeof(got_id));
    if (code != 200 || !got_id[0]) {
        const char *e = json_str(resp, "error");
        char msg[192];
        snprintf(msg, sizeof(msg), "The device could not be saved (%d): %s", code, e ? e : "no answer");
        cJSON_Delete(resp);
        cJSON_Delete(result);
        cJSON_Delete(plugin_names);
        set_error(msg);
        return;
    }
    cJSON_Delete(resp);
    cJSON_AddStringToObject(result, "device_id", got_id);
    cJSON_AddBoolToObject(result, "created", created);
    cJSON_AddBoolToObject(result, "merged", merged);
    pthread_mutex_lock(&S.lock);
    copy_s(S.device_id, sizeof(S.device_id), got_id);
    copy_s(S.device_name, sizeof(S.device_name), name);
    pthread_mutex_unlock(&S.lock);

    cJSON *new_cmds = device_command_names(got_id);
    /* what a replaced key or step may move to: on a merged device only its plugin commands (a key
     * of an IR command the plugin lacks stays as it is, on the same device) */
    const cJSON *rw_cmds = merged ? plugin_names : new_cmds;
    cJSON *replaces = plugin_mgr_get_manifest_item(plugin, "replaces");
    cJSON *remote_keys = plugin_mgr_get_manifest_item(plugin, "remote_keys");
    cJSON *res_acts = cJSON_AddArrayToObject(result, "activities");

    /* 2. Activities: the device list and the steps */
    cJSON *maps[PS_MAX_SLOTS + 1] = { 0 };
    for (int slot = 1; slot <= PS_MAX_SLOTS; slot++) {
        snprintf(path, sizeof(path), HARMONY_DATA_DIR "/remote_slot%d_map.json", slot);
        char *txt = read_file_text(path, PS_MAP_MAX);
        maps[slot] = txt ? cJSON_Parse(txt) : NULL;
        free(txt);
        if (maps[slot] && !cJSON_IsObject(maps[slot])) {
            cJSON_Delete(maps[slot]);
            maps[slot] = NULL;
        }
    }
    int maps_changed[PS_MAX_SLOTS + 1] = { 0 };
    cJSON *acts_all = config_store_activities_copy();
    const cJSON *choice = NULL;
    cJSON_ArrayForEach(choice, cJSON_GetObjectItemCaseSensitive(req, "activities")) {
        char aid[32], old[32];
        id_of(cJSON_GetObjectItemCaseSensitive(choice, "id"), aid, sizeof(aid));
        id_of(cJSON_GetObjectItemCaseSensitive(choice, "replaces"), old, sizeof(old));
        const char *mode = json_str(choice, "mode");
        if (!aid[0] || !mode || (strcmp(mode, "replace") != 0 && strcmp(mode, "add") != 0)) continue;
        int is_replace = strcmp(mode, "replace") == 0;
        /* merged: the activity keeps its device, and its keys and steps move to the plugin's
         * commands where the plugin has one; nothing is removed */
        int in_place = merged && is_replace && old[0] && strcmp(old, got_id) == 0;
        if (is_replace && !in_place && (!old[0] || strcmp(old, got_id) == 0)) continue;
        cJSON *act = NULL, *a = NULL;
        cJSON_ArrayForEach(a, cJSON_GetObjectItemCaseSensitive(acts_all, "activities")) {
            if (str_eq(cJSON_GetObjectItemCaseSensitive(a, "id"), aid)) act = a;
        }
        if (!act) continue;
        cJSON *rep = cJSON_CreateObject();
        cJSON_AddStringToObject(rep, "id", aid);
        cJSON_AddStringToObject(rep, "name", json_str(act, "name") ? json_str(act, "name") : aid);
        cJSON_AddStringToObject(rep, "mode", mode);
        cJSON *kept = cJSON_AddArrayToObject(rep, "kept");
        /* the device list */
        cJSON *ids = cJSON_GetObjectItemCaseSensitive(act, "deviceIds");
        if (!cJSON_IsArray(ids)) {
            cJSON_DeleteItemFromObjectCaseSensitive(act, "deviceIds");
            ids = cJSON_AddArrayToObject(act, "deviceIds");
        }
        int has_new = 0, idx = 0, old_idx = -1;
        cJSON *it = NULL;
        cJSON_ArrayForEach(it, ids) {
            if (str_eq(it, got_id)) has_new = 1;
            if (is_replace && str_eq(it, old)) old_idx = idx;
            idx++;
        }
        int steps = 0;
        const char *seqs[2] = { "startSequence", "stopSequence" };
        if (in_place) {
            for (int q = 0; q < 2; q++)
                steps += pair_replace_device_refs(cJSON_GetObjectItemCaseSensitive(act, seqs[q]), got_id, got_id,
                                                  replaces, rw_cmds, NULL);
        } else if (is_replace) {
            for (int q = 0; q < 2; q++) {
                cJSON *seq = cJSON_GetObjectItemCaseSensitive(act, seqs[q]);
                steps += pair_replace_device_refs(seq, old, got_id, replaces, new_cmds, NULL);
                /* a step the new device has no command for goes: the old device leaves the activity */
                cJSON *st = seq ? seq->child : NULL;
                while (st) {
                    cJSON *next = st->next;
                    if (str_eq(cJSON_GetObjectItemCaseSensitive(st, "deviceId"), old)) {
                        const char *c = json_str(st, "command");
                        if (c && !list_has(kept, c)) cJSON_AddItemToArray(kept, cJSON_CreateString(c));
                        cJSON_Delete(cJSON_DetachItemViaPointer(seq, st));
                    }
                    st = next;
                }
            }
        }
        if (in_place) {
            /* the device list stays */
        } else if (is_replace && old_idx >= 0) {
            if (has_new) cJSON_DeleteItemFromArray(ids, old_idx);
            else cJSON_ReplaceItemInArray(ids, old_idx, cJSON_CreateString(got_id));
        } else if (!has_new) {
            cJSON_AddItemToArray(ids, cJSON_CreateString(got_id));
        }
        int acode = 0;
        cJSON *ar = loop_json("POST", "/api/activity-save", act, &acode);
        cJSON_Delete(ar);
        cJSON_AddNumberToObject(rep, "steps", steps);
        cJSON_AddBoolToObject(rep, "saved", acode == 200);

        /* 3. The keys of every remote */
        int keys = 0;
        for (int slot = 1; slot <= PS_MAX_SLOTS; slot++) {
            cJSON *m = maps[slot];
            if (!m) continue;
            cJSON *acts_map = cJSON_GetObjectItemCaseSensitive(m, "activities");
            if (!cJSON_IsObject(acts_map)) continue;
            cJSON *am = cJSON_GetObjectItemCaseSensitive(acts_map, aid);
            int k = 0;
            if (is_replace && am) {
                k += pair_replace_device_refs(am, old, got_id, replaces, rw_cmds, in_place ? NULL : kept);
            }
            if (!is_replace || !am) {
                if (!am) am = cJSON_AddObjectToObject(acts_map, aid);
                k += pair_add_remote_keys(am, remote_keys, got_id, new_cmds, map_has_screen(m));
            } else if (map_has_screen(m)) {
                /* replaced: still add the screen buttons the new device brings (App Switcher) */
                cJSON *only_screen = cJSON_CreateObject();
                const cJSON *sb = cJSON_GetObjectItemCaseSensitive(remote_keys, "screen");
                if (sb) cJSON_AddItemToObject(only_screen, "screen", cJSON_Duplicate(sb, 1));
                k += pair_add_remote_keys(am, only_screen, got_id, new_cmds, 1);
                cJSON_Delete(only_screen);
            }
            if (k) maps_changed[slot] = 1;
            keys += k;
        }
        cJSON_AddNumberToObject(rep, "keys", keys);
        cJSON_AddItemToArray(res_acts, rep);
    }
    cJSON_Delete(acts_all);

    /* 4. The device's own keys: what the keys do while a remote shows the device's page, outside
     * its activities. Without them a key reaches the command of its own name, so Menu sent the
     * Apple TV's Menu (Back) on its page and Home in its activity: a double press opened no App
     * Switcher there. */
    for (int slot = 1; slot <= PS_MAX_SLOTS; slot++) {
        cJSON *m = maps[slot];
        if (!m) continue;
        cJSON *devs_map = cJSON_GetObjectItemCaseSensitive(m, "devices");
        if (!cJSON_IsObject(devs_map)) {
            cJSON_DeleteItemFromObjectCaseSensitive(m, "devices");
            devs_map = cJSON_AddObjectToObject(m, "devices");
        }
        cJSON *dm = cJSON_GetObjectItemCaseSensitive(devs_map, got_id);
        if (!cJSON_IsObject(dm)) {
            cJSON_DeleteItemFromObjectCaseSensitive(devs_map, got_id);
            dm = cJSON_AddObjectToObject(devs_map, got_id);
        }
        /* merged: the device's page had the IR device's own keys; they move like an activity's */
        int k = merged ? pair_replace_device_refs(dm, got_id, got_id, replaces, rw_cmds, NULL) : 0;
        k += add_keys(dm, cJSON_GetObjectItemCaseSensitive(remote_keys, "all"), got_id, new_cmds);
        if (map_has_screen(m)) k += add_keys(dm, cJSON_GetObjectItemCaseSensitive(remote_keys, "touchpad"), got_id, new_cmds);
        if (k) maps_changed[slot] = 1;
    }

    int pushed = 0;
    for (int slot = 1; slot <= PS_MAX_SLOTS; slot++) {
        if (maps[slot] && maps_changed[slot]) {
            char p2[64];
            snprintf(p2, sizeof(p2), "/api/rf-mapping-save?slot=%d", slot);
            int mc = 0;
            cJSON *mr = loop_json("POST", p2, maps[slot], &mc);
            cJSON_Delete(mr);
            if (mc != 200) printf("[-] Pairing: saving the keys of slot %d failed (%d)\n", slot, mc);
            pushed = 1;
        }
        cJSON_Delete(maps[slot]);
    }
    if (pushed) {
        char *r = NULL;
        (void)loop_http(S.http_port, "POST", "/api/rf/push-config", "", &r, 3000);
        free(r);
    }
    cJSON_AddStringToObject(result, "backups", PS_BACKUP_SUFFIX);
    cJSON_Delete(new_cmds);
    cJSON_Delete(plugin_names);
    cJSON_Delete(replaces);
    cJSON_Delete(remote_keys);

    /* connected now when the running activity uses it */
    plugin_connect_refresh();

    pthread_mutex_lock(&S.lock);
    if (gen == S.gen) {
        cJSON_Delete(S.result);
        S.result = result;
        result = NULL;
        copy_s(S.stage, sizeof(S.stage), "done");
        copy_s(S.message, sizeof(S.message), "Done");
    }
    pthread_mutex_unlock(&S.lock);
    cJSON_Delete(result);
    publish();
}

/* Devices a network pairing split in two, before pairings merged: a plugin device and an IR
 * device its plugin's replaces_match names that it can join. [{from, from_name, into, into_name,
 * plugin}] */
static cJSON *merge_offers(void) {
    cJSON *out = cJSON_CreateArray();
    cfg_snap_t *snap = NULL;
    const cJSON *root = config_store_devices_acquire(&snap);
    const cJSON *devs = root ? cJSON_GetObjectItemCaseSensitive(root, "devices") : NULL;
    const cJSON *p = NULL;
    cJSON_ArrayForEach(p, devs) {
        char pid[64];
        if (device_is_combined(p) || !plugin_mgr_device_plugin_id(p, pid, sizeof(pid))) continue;
        cJSON *rules = plugin_mgr_get_manifest_item(pid, "replaces_match");
        const cJSON *d = NULL;
        cJSON_ArrayForEach(d, (cJSON_IsArray(rules) ? devs : NULL)) {
            if (d == p || !merge_target_ok(d, pid) || !pair_device_matches(d, rules)) continue;
            char fid[32], iid[32];
            id_of(cJSON_GetObjectItemCaseSensitive(p, "id"), fid, sizeof(fid));
            id_of(cJSON_GetObjectItemCaseSensitive(d, "id"), iid, sizeof(iid));
            cJSON *o = cJSON_CreateObject();
            cJSON_AddStringToObject(o, "from", fid);
            cJSON_AddStringToObject(o, "from_name", json_str(p, "name") ? json_str(p, "name") : fid);
            cJSON_AddStringToObject(o, "into", iid);
            cJSON_AddStringToObject(o, "into_name", json_str(d, "name") ? json_str(d, "name") : iid);
            cJSON_AddStringToObject(o, "plugin", pid);
            cJSON_AddItemToArray(out, o);
        }
        cJSON_Delete(rules);
    }
    config_store_release(&snap);
    return out;
}

static void merge_error(cJSON *result, const char *msg) {
    cJSON_Delete(result);
    set_error(msg);
}

/* Merges plugin device from into the IR device into: into becomes the combined device (from's
 * settings, so no new pairing, and from's commands), everything that used from uses into, and
 * from is deleted. Backups: PS_MERGE_SUFFIX. */
static void job_merge(cJSON *req, unsigned gen) {
    char from[32], into[32], pid[64] = "";
    id_of(cJSON_GetObjectItemCaseSensitive(req, "from"), from, sizeof(from));
    id_of(cJSON_GetObjectItemCaseSensitive(req, "into"), into, sizeof(into));
    set_stage("applying", "Merging the devices");
    cJSON *result = cJSON_CreateObject();
    cJSON *fdev = from[0] ? device_copy(from) : NULL;
    cJSON *idev = into[0] ? device_copy(into) : NULL;
    int ok = fdev && idev && strcmp(from, into) != 0 && !device_is_combined(fdev) &&
             plugin_mgr_device_plugin_id(fdev, pid, sizeof(pid)) && merge_target_ok(idev, pid);
    if (!ok) {
        cJSON_Delete(fdev);
        cJSON_Delete(idev);
        merge_error(result, "These two devices cannot be merged");
        return;
    }
    char path[160];
    backup_file_as(HARMONY_DATA_DIR "/config/devices.json", PS_MERGE_SUFFIX);
    backup_file_as(HARMONY_DATA_DIR "/config/activities.json", PS_MERGE_SUFFIX);
    for (int slot = 1; slot <= PS_MAX_SLOTS; slot++) {
        snprintf(path, sizeof(path), HARMONY_DATA_DIR "/remote_slot%d_map.json", slot);
        backup_file_as(path, PS_MERGE_SUFFIX);
    }

    /* 1. into becomes the combined device */
    cJSON *names = cJSON_CreateArray();
    cJSON *save = merged_device_save(idev, pid, device_plugin_config(fdev, pid),
                                     cJSON_GetObjectItemCaseSensitive(fdev, "commands"), names);
    cJSON_Delete(names);
    int code = 0;
    cJSON *resp = loop_json("POST", "/api/device-save", save, &code);
    cJSON_Delete(save);
    cJSON_Delete(resp);
    cJSON_Delete(fdev);
    cJSON_Delete(idev);
    if (code != 200) {
        char msg[96];
        snprintf(msg, sizeof(msg), "The device could not be saved (%d)", code);
        merge_error(result, msg);
        return;
    }

    /* 2. Activities */
    int n_acts = 0;
    cJSON *acts_all = config_store_activities_copy();
    cJSON *a = NULL;
    cJSON_ArrayForEach(a, cJSON_GetObjectItemCaseSensitive(acts_all, "activities")) {
        if (!retarget_refs(a, from, into)) continue;
        int ac = 0;
        cJSON_Delete(loop_json("POST", "/api/activity-save", a, &ac));
        if (ac == 200) n_acts++;
        else printf("[-] Merge: saving an activity failed (%d)\n", ac);
    }
    cJSON_Delete(acts_all);

    /* 3. Other devices: power sequences and the Bluetooth trigger */
    cJSON *devs_all = config_store_devices_copy();
    cJSON *d = NULL;
    cJSON_ArrayForEach(d, cJSON_GetObjectItemCaseSensitive(devs_all, "devices")) {
        char did[32];
        id_of(cJSON_GetObjectItemCaseSensitive(d, "id"), did, sizeof(did));
        if (!did[0] || strcmp(did, from) == 0) continue;
        cJSON *ds = cJSON_CreateObject();
        int changed = 0;
        const char *seqs[2] = { "powerOnSequence", "powerOffSequence" };
        for (int q = 0; q < 2; q++) {
            cJSON *seq = cJSON_GetObjectItemCaseSensitive(d, seqs[q]);
            if (seq && retarget_refs(seq, from, into)) {
                cJSON_AddItemToObject(ds, seqs[q], cJSON_Duplicate(seq, 1));
                changed = 1;
            }
        }
        if (str_eq(cJSON_GetObjectItemCaseSensitive(d, "btTriggerDeviceId"), from)) {
            cJSON_AddStringToObject(ds, "btTriggerDeviceId", into);
            changed = 1;
        }
        if (changed) {
            cJSON_AddStringToObject(ds, "deviceId", did);
            int dc = 0;
            cJSON_Delete(loop_json("POST", "/api/device-save", ds, &dc));
            if (dc != 200) printf("[-] Merge: saving device %s failed (%d)\n", did, dc);
        }
        cJSON_Delete(ds);
    }
    cJSON_Delete(devs_all);

    /* 4. The keys of every remote: from's page joins into's (from's keys win), every binding moves */
    int n_maps = 0;
    for (int slot = 1; slot <= PS_MAX_SLOTS; slot++) {
        snprintf(path, sizeof(path), HARMONY_DATA_DIR "/remote_slot%d_map.json", slot);
        char *txt = read_file_text(path, PS_MAP_MAX);
        cJSON *m = txt ? cJSON_Parse(txt) : NULL;
        free(txt);
        if (!cJSON_IsObject(m)) {
            cJSON_Delete(m);
            continue;
        }
        int k = 0;
        cJSON *dm = cJSON_GetObjectItemCaseSensitive(m, "devices");
        cJSON *fpage = cJSON_IsObject(dm) ? cJSON_DetachItemFromObjectCaseSensitive(dm, from) : NULL;
        if (fpage) {
            cJSON *ipage = cJSON_GetObjectItemCaseSensitive(dm, into);
            if (!cJSON_IsObject(ipage)) {
                cJSON_DeleteItemFromObjectCaseSensitive(dm, into);
                ipage = cJSON_AddObjectToObject(dm, into);
            }
            cJSON *kb = NULL;
            while ((kb = fpage->child) != NULL) {
                cJSON_DetachItemViaPointer(fpage, kb);
                if (kb->string) cJSON_DeleteItemFromObjectCaseSensitive(ipage, kb->string);
                cJSON_AddItemToObject(ipage, kb->string ? kb->string : "", kb);
            }
            cJSON_Delete(fpage);
            k++;
        }
        k += retarget_refs(m, from, into);
        if (k) {
            char p2[64];
            snprintf(p2, sizeof(p2), "/api/rf-mapping-save?slot=%d", slot);
            int mc = 0;
            cJSON_Delete(loop_json("POST", p2, m, &mc));
            if (mc == 200) n_maps++;
            else printf("[-] Merge: saving the keys of slot %d failed (%d)\n", slot, mc);
        }
        cJSON_Delete(m);
    }

    /* 5. from is unused now */
    cJSON *del = cJSON_CreateObject();
    cJSON_AddStringToObject(del, "deviceId", from);
    int dcode = 0;
    cJSON *dresp = loop_json("POST", "/api/device-delete", del, &dcode);
    cJSON_Delete(del);
    cJSON_Delete(dresp);

    char *r = NULL;
    (void)loop_http(S.http_port, "POST", "/api/rf/push-config", "", &r, 3000);
    free(r);
    plugin_connect_refresh();

    cJSON_AddStringToObject(result, "device_id", into);
    cJSON_AddStringToObject(result, "removed", from);
    cJSON_AddBoolToObject(result, "deleted", dcode == 200);
    cJSON_AddNumberToObject(result, "activities", n_acts);
    cJSON_AddNumberToObject(result, "maps", n_maps);
    cJSON_AddStringToObject(result, "backups", PS_MERGE_SUFFIX);
    pthread_mutex_lock(&S.lock);
    if (gen == S.gen) {
        copy_s(S.device_id, sizeof(S.device_id), into);
        cJSON_Delete(S.result);
        S.result = result;
        result = NULL;
        copy_s(S.stage, sizeof(S.stage), "done");
        copy_s(S.message, sizeof(S.message), dcode == 200 ? "Merged" : "Merged; the old device could not be deleted");
    }
    pthread_mutex_unlock(&S.lock);
    cJSON_Delete(result);
    publish();
}

/* ---- threads: each job runs on its own thread, so a cancel frees the session at once (a step
 * that still waits for its plugin ends later and its result is dropped: gen changed) ---- */

typedef struct {
    enum ps_job job;
    unsigned gen;
    char plugin[64], pin[32];
    cJSON *fin;
} ps_job_t;

static void *job_thread(void *arg) {
    ps_job_t *j = arg;
    switch (j->job) {
        case JOB_DISCOVER: job_discover(j->plugin, j->gen); break;
        case JOB_START: job_start(j->gen); break;
        case JOB_PIN: job_pin(j->pin, j->gen); break;
        case JOB_FINISH: job_finish(j->fin, j->gen); break;
        case JOB_MERGE: job_merge(j->fin, j->gen); break;
        default: break;
    }
    cJSON_Delete(j->fin);
    free(j);
    return NULL;
}

static int spawn(void *(*fn)(void *), void *arg) {
    pthread_t t;
    pthread_attr_t at;
    pthread_attr_init(&at);
    pthread_attr_setdetachstate(&at, PTHREAD_CREATE_DETACHED);
    pthread_attr_setstacksize(&at, 192 * 1024);
    int rc = pthread_create(&t, &at, fn, arg);
    pthread_attr_destroy(&at);
    return rc;
}

/* Ends a session nobody touched for PS_IDLE_END_S: a remote left waiting for a PIN must not stay so */
static void *idle_thread(void *arg) {
    (void)arg;
    while (1) {
        sleep(5);
        pthread_mutex_lock(&S.lock);
        int end = strcmp(S.stage, "idle") != 0 && time(NULL) - S.touched > PS_IDLE_END_S;
        if (end) reset_locked();
        pthread_mutex_unlock(&S.lock);
        if (end) publish();
    }
    return NULL;
}

int pair_session_init(int http_port) {
    S.http_port = http_port > 0 ? http_port : 8089;
    return spawn(idle_thread, NULL) == 0 ? 0 : -1;
}

/* ---- the route ---- */

static void reply_state(int client_fd, int code, const char *error) {
    cJSON *o = pair_session_state();
    if (error && o) {
        cJSON_ReplaceItemInObjectCaseSensitive(o, "ok", cJSON_CreateFalse());
        cJSON_ReplaceItemInObjectCaseSensitive(o, "error", cJSON_CreateString(error));
    }
    send_cjson_resp(client_fd, code, o);
    cJSON_Delete(o);
    close(client_fd);
}

static void client_label(const cJSON *body, char *out, size_t out_sz) {
    const char *c = json_str(body, "client");
    copy_s(out, out_sz, c && c[0] ? c : "web");
    for (char *p = out; *p; p++) {
        if (!isalnum((unsigned char)*p) && *p != ':' && *p != '-' && *p != '_') *p = '_';
    }
}

/* Caller holds the lock: runs a job of the current session on its own thread */
static void queue_locked(enum ps_job job) {
    S.touched = time(NULL);
    ps_job_t *j = calloc(1, sizeof(*j));
    if (!j) return;
    j->job = job;
    j->gen = S.gen;
    copy_s(j->plugin, sizeof(j->plugin), S.job_plugin);
    copy_s(j->pin, sizeof(j->pin), S.job_pin);
    j->fin = S.job_finish;
    S.job_finish = NULL;
    if (spawn(job_thread, j) != 0) {
        cJSON_Delete(j->fin);
        free(j);
        copy_s(S.stage, sizeof(S.stage), "error");
        copy_s(S.error, sizeof(S.error), "Could not start the pairing thread");
    }
}

int http_api_pair_session_handle(int client_fd, const char *method, const char *path,
                                 const char *query, const char *body, const char *req) {
    (void)query;
    (void)req;
    if (strcmp(path, "/api/pair-session") != 0) return 0;
    if (strcmp(method, "GET") == 0) {
        cJSON *o = pair_session_state();
        if (o) cJSON_AddItemToObject(o, "merge_offers", merge_offers());
        send_cjson_resp(client_fd, 200, o);
        cJSON_Delete(o);
        close(client_fd);
        return 1;
    }
    if (strcmp(method, "POST") != 0) {
        send_json_error(client_fd, 405, "GET or POST");
        close(client_fd);
        return 1;
    }
    cJSON *j = body ? cJSON_Parse(body) : NULL;
    const char *action = json_str(j, "action");
    if (!cJSON_IsObject(j) || !action) {
        cJSON_Delete(j);
        reply_state(client_fd, 400, "Give an action: discover, start, pin, finish, merge or cancel");
        return 1;
    }
    int force = cJSON_IsTrue(cJSON_GetObjectItemCaseSensitive(j, "force"));
    char who[24];
    client_label(j, who, sizeof(who));
    const char *err = NULL;
    int code = 200;
    int changed = 0;

    pthread_mutex_lock(&S.lock);
    if (strcmp(action, "cancel") == 0) {
        reset_locked();
        changed = 1;
    } else if (strcmp(action, "discover") == 0 || strcmp(action, "start") == 0) {
        const char *plugin = json_str(j, "plugin");
        const char *host = json_str(j, "host");
        const cJSON *jport = cJSON_GetObjectItemCaseSensitive(j, "port");
        const cJSON *jidx = cJSON_GetObjectItemCaseSensitive(j, "candidate");
        int is_start = strcmp(action, "start") == 0;
        /* a start may pick a candidate of the discovery that is still on screen */
        const cJSON *cand = NULL;
        if (is_start && cJSON_IsNumber(jidx) && S.candidates) cand = cJSON_GetArrayItem(S.candidates, jidx->valueint);
        int continues = is_start && cand && strcmp(S.stage, "choose") == 0;
        if (session_busy_locked() && !force && !continues) {
            err = "Another pairing is running; cancel it or send force: true";
            code = 409;
        } else if (is_start && cJSON_IsNumber(jidx) && !cand) {
            err = "No such candidate";
            code = 400;
        } else if (is_start && !cand && (!plugin || !plugin_mgr_is_safe_id(plugin) || !host || !host[0] ||
                                         strlen(host) >= sizeof(S.host))) {
            err = "Give a candidate, or a plugin and a host";
            code = 400;
        } else if (plugin && !plugin_mgr_is_safe_id(plugin)) {
            err = "Invalid plugin id";
            code = 400;
        } else {
            char c_plugin[64] = "", c_host[64] = "", c_name[128] = "", c_dev[32] = "";
            int c_port = 0;
            if (cand) {
                copy_s(c_plugin, sizeof(c_plugin), json_str(cand, "plugin"));
                copy_s(c_host, sizeof(c_host), json_str(cand, "host"));
                copy_s(c_name, sizeof(c_name), json_str(cand, "name"));
                id_of(cJSON_GetObjectItemCaseSensitive(cand, "device_id"), c_dev, sizeof(c_dev));
                const cJSON *cp = cJSON_GetObjectItemCaseSensitive(cand, "port");
                c_port = cJSON_IsNumber(cp) ? cp->valueint : 0;
            }
            cJSON *keep_cands = continues ? cJSON_Duplicate(S.candidates, 1) : NULL;
            reset_locked();
            S.candidates = keep_cands;
            copy_s(S.started_by, sizeof(S.started_by), who);
            if (!is_start) {
                copy_s(S.job_plugin, sizeof(S.job_plugin), plugin ? plugin : "");
                copy_s(S.stage, sizeof(S.stage), "discovering");
                copy_s(S.message, sizeof(S.message), "Searching the network");
                queue_locked(JOB_DISCOVER);
            } else {
                copy_s(S.plugin, sizeof(S.plugin), cand ? c_plugin : plugin);
                copy_s(S.host, sizeof(S.host), cand ? c_host : host);
                S.port = cand ? c_port : (cJSON_IsNumber(jport) ? jport->valueint : 0);
                if (S.port < 0 || S.port > 65535) S.port = 0;
                if (cand) copy_s(S.device_name, sizeof(S.device_name), c_name);
                if (c_dev[0]) copy_s(S.device_id, sizeof(S.device_id), c_dev);
                else device_for_host(S.plugin, S.host, S.device_id, sizeof(S.device_id), NULL, 0);
                if (S.device_id[0] && !S.device_name[0]) {
                    char n2[128];
                    char d2[32];
                    device_for_host(S.plugin, S.host, d2, sizeof(d2), n2, sizeof(n2));
                    copy_s(S.device_name, sizeof(S.device_name), n2);
                }
                cJSON *dd = plugin_mgr_get_device_definition(S.plugin);
                const char *dn = json_str(dd, "display_name");
                copy_s(S.plugin_name, sizeof(S.plugin_name), dn ? dn : S.plugin);
                if (!S.device_name[0]) copy_s(S.device_name, sizeof(S.device_name), S.plugin_name);
                cJSON_Delete(dd);
                if (!plugin_mgr_is_safe_id(S.plugin) || !S.host[0]) {
                    err = "The candidate has no plugin or address";
                    code = 400;
                    reset_locked();
                } else {
                    copy_s(S.stage, sizeof(S.stage), "pairing");
                    copy_s(S.message, sizeof(S.message), "Starting");
                    queue_locked(JOB_START);
                }
            }
            changed = 1;
        }
    } else if (strcmp(action, "pin") == 0) {
        const char *pin = json_str(j, "pin");
        int valid = pin && pin[0] && strlen(pin) < sizeof(S.job_pin);
        for (const char *p = pin; valid && *p; p++) valid = isalnum((unsigned char)*p);
        if (strcmp(S.stage, "pin_required") != 0) {
            err = "No pairing is waiting for a code";
            code = 409;
        } else if (!valid) {
            err = "Invalid code";
            code = 400;
        } else {
            copy_s(S.job_pin, sizeof(S.job_pin), pin);
            copy_s(S.stage, sizeof(S.stage), "pairing");
            copy_s(S.message, sizeof(S.message), "Checking the code");
            queue_locked(JOB_PIN);
            changed = 1;
        }
    } else if (strcmp(action, "finish") == 0) {
        if (strcmp(S.stage, "paired") != 0) {
            err = "Nothing is paired yet";
            code = 409;
        } else {
            cJSON_Delete(S.job_finish);
            S.job_finish = cJSON_Duplicate(j, 1);
            copy_s(S.stage, sizeof(S.stage), "applying");
            copy_s(S.message, sizeof(S.message), "Saving");
            queue_locked(JOB_FINISH);
            changed = 1;
        }
    } else if (strcmp(action, "merge") == 0) {
        /* a device a pairing split in two becomes one: {"from": plugin device, "into": IR device} */
        char f[32], t[32];
        id_of(cJSON_GetObjectItemCaseSensitive(j, "from"), f, sizeof(f));
        id_of(cJSON_GetObjectItemCaseSensitive(j, "into"), t, sizeof(t));
        if (session_busy_locked() && !force) {
            err = "Another pairing is running; cancel it or send force: true";
            code = 409;
        } else if (!f[0] || !t[0]) {
            err = "Give from and into: the two device ids";
            code = 400;
        } else {
            reset_locked();
            copy_s(S.started_by, sizeof(S.started_by), who);
            S.job_finish = cJSON_Duplicate(j, 1);
            copy_s(S.stage, sizeof(S.stage), "applying");
            copy_s(S.message, sizeof(S.message), "Merging the devices");
            queue_locked(JOB_MERGE);
            changed = 1;
        }
    } else {
        err = "Unknown action";
        code = 400;
    }
    if (!err) S.touched = time(NULL);
    pthread_mutex_unlock(&S.lock);
    cJSON_Delete(j);
    if (changed) publish();
    reply_state(client_fd, code, err);
    return 1;
}
