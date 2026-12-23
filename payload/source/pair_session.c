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
#include <sys/stat.h>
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

#ifndef HARMONY_DATA_DIR
#define HARMONY_DATA_DIR "/data/harmony"
#endif

enum ps_job { JOB_NONE, JOB_DISCOVER, JOB_START, JOB_PIN, JOB_FINISH, JOB_PICK };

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
    int device_only; /* Pair from saved device controls: no creation or activity edits */
    cJSON *candidates;   /* array */
    cJSON *config;       /* the device's config: host, port and what the pairing learned */
    cJSON *activities;   /* suggestions */
    cJSON *result;
    cJSON *items;        /* what the plugin found, for a pick list */
    int picking;         /* a saved pick-list device: "items" is its list, saved by "pick" */
    int picked_saved;    /* a "pick" was saved */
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
    if (S.items) cJSON_AddItemToObject(o, "items", cJSON_Duplicate(S.items, 1));
    if (S.picking) {
        cJSON_AddBoolToObject(o, "pick", 1);
        cJSON_AddBoolToObject(o, "saved", S.picked_saved);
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
    S.device_only = 0;
    S.pin_length = 0;
    S.message[0] = S.error[0] = S.started_by[0] = '\0';
    S.device_id[0] = S.device_name[0] = '\0';
    cJSON_Delete(S.candidates); S.candidates = NULL;
    cJSON_Delete(S.config); S.config = NULL;
    cJSON_Delete(S.activities); S.activities = NULL;
    cJSON_Delete(S.result); S.result = NULL;
    cJSON_Delete(S.items); S.items = NULL;
    S.picking = S.picked_saved = 0;
    cJSON_Delete(S.job_finish); S.job_finish = NULL;
    S.gen++;
}

/* A plugin response may arrive after cancel or a new start. Test ownership
 * and change state under the same lock, including error and timeout paths. */
static int set_stage(unsigned gen, const char *stage, const char *message) {
    pthread_mutex_lock(&S.lock);
    if (gen != S.gen) {
        pthread_mutex_unlock(&S.lock);
        return 0;
    }
    copy_s(S.stage, sizeof(S.stage), stage);
    if (strcmp(stage, "error") == 0) {
        copy_s(S.error, sizeof(S.error), message);
    } else {
        copy_s(S.message, sizeof(S.message), message);
        S.error[0] = '\0';
    }
    pthread_mutex_unlock(&S.lock);
    publish();
    return 1;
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
static int device_for_host(const char *plugin, const char *host, char *out, size_t out_sz,
                           char *name, size_t name_sz, cJSON **config) {
    int ok = 1;
    out[0] = '\0';
    if (name_sz) name[0] = '\0';
    cfg_snap_t *snap = NULL;
    const cJSON *root = config_store_devices_acquire(&snap);
    const cJSON *devs = root ? cJSON_GetObjectItemCaseSensitive(root, "devices") : NULL;
    const cJSON *d = NULL;
    cJSON_ArrayForEach(d, devs) {
        char pid[64];
        if (!plugin_mgr_device_plugin_id(d, pid, sizeof(pid)) || strcmp(pid, plugin) != 0) continue;
        const cJSON *cfg = cJSON_GetObjectItemCaseSensitive(d, "config");
        const char *h = json_str(cfg, "host");
        if (h && strcmp(h, host) == 0) {
            const cJSON *id = cJSON_GetObjectItemCaseSensitive(d, "id");
            if (cJSON_IsString(id)) copy_s(out, out_sz, id->valuestring);
            else if (cJSON_IsNumber(id)) snprintf(out, out_sz, "%d", id->valueint);
            copy_s(name, name_sz, json_str(d, "name"));
            if (config) {
                *config = cJSON_Duplicate(cfg, 1);
                ok = *config != NULL;
            }
            break;
        }
    }
    config_store_release(&snap);
    return ok;
}

/* The plugin's device setting the user fills from a pick list of what the pairing finds
 * (config_fields "picker": {"source": "pairing"}, docs/PLUGINS.md). Returns 0 when none. */
static int pick_field(const char *plugin, char *key, size_t key_sz) {
    cJSON *def = plugin_mgr_get_device_definition(plugin);
    int found = 0;
    const cJSON *f = NULL;
    cJSON_ArrayForEach(f, cJSON_GetObjectItemCaseSensitive(def, "config_fields")) {
        const char *src = json_str(cJSON_GetObjectItemCaseSensitive(f, "picker"), "source");
        const char *k = json_str(f, "key");
        if (!found && k && src && strcmp(src, "pairing") == 0 && strlen(k) < key_sz) {
            copy_s(key, key_sz, k);
            found = 1;
        }
    }
    cJSON_Delete(def);
    return found;
}

static int has_pick_list(const char *plugin) {
    char key[64];
    return pick_field(plugin, key, sizeof(key));
}

/* The next id of a pick-list value ("a, b; left=c d; right=e") and the group it is in. Updates
 * *p; group holds the open group between calls. Returns 0 at the end. */
static int pick_next(const char **p, char group[64], char *id, size_t id_sz) {
    while (**p) {
        *p += strspn(*p, ", \t\r\n");
        if (**p == ';') {
            group[0] = '\0';
            (*p)++;
            continue;
        }
        size_t n = strcspn(*p, ",; \t\r\n=");
        const char *tok = *p;
        *p += n;
        if (**p == '=') {
            snprintf(group, 64, "%.*s", (int)(n < 63 ? n : 63), tok);
            (*p)++;
            continue;
        }
        if (!n) continue;
        snprintf(id, id_sz, "%.*s", (int)n, tok);
        return 1;
    }
    return 0;
}

typedef struct {
    char *out;
    size_t cap, len;
    char group[64];
    int count;
} pick_out_t;

static void pick_put(pick_out_t *o, const char *group, const char *id) {
    int same = o->count && strcmp(o->group, group) == 0;
    int n = snprintf(o->out + o->len, o->cap - o->len, "%s%s%s%s", o->count ? (same ? ", " : "; ") : "",
                     !same && group[0] ? group : "", !same && group[0] ? "=" : "", id);
    if (n < 0 || (size_t)n >= o->cap - o->len) {
        o->out[o->len] = '\0';
        o->cap = o->len + 1; /* full: nothing more goes in */
        return;
    }
    o->len += (size_t)n;
    o->count++;
    copy_s(o->group, sizeof(o->group), group);
}

/* value without the ids of remove and with those of add, as the web app writes it: what stays
 * keeps its place and group, a new id goes at the end outside any group. Unchanged when the ids
 * are the same. Returns 0 when out is too small. */
static int pick_value(const char *value, const cJSON *add, const cJSON *remove, char *out, size_t out_sz) {
    pick_out_t o = { .out = out, .cap = out_sz };
    char group[64] = "", id[64];
    const char *p = value;
    int changed = 0;
    out[0] = '\0';
    while (pick_next(&p, group, id, sizeof(id))) {
        if (list_has(remove, id)) changed = 1;
        else pick_put(&o, group, id);
    }
    const cJSON *a = NULL;
    cJSON_ArrayForEach(a, add) {
        if (!cJSON_IsString(a)) continue;
        char g2[64] = "", id2[64];
        const char *q = value;
        int have = 0;
        while (!have && pick_next(&q, g2, id2, sizeof(id2))) have = strcasecmp(id2, a->valuestring) == 0;
        if (have || list_has(remove, a->valuestring)) continue;
        pick_put(&o, "", a->valuestring);
        changed = 1;
    }
    if (o.cap != out_sz) return 0;
    if (!changed) {
        if (strlen(value) >= out_sz) return 0;
        copy_s(out, out_sz, value);
    }
    return 1;
}

static void pick_item(cJSON *list, const char *id, const cJSON *found, int picked) {
    cJSON *o = cJSON_CreateObject();
    const char *label = json_str(found, "label"), *detail = json_str(found, "detail");
    cJSON_AddStringToObject(o, "id", id);
    cJSON_AddStringToObject(o, "label", label ? label : id);
    if (detail) cJSON_AddStringToObject(o, "detail", detail);
    cJSON_AddBoolToObject(o, "picked", picked);
    cJSON_AddBoolToObject(o, "found", found != NULL);
    cJSON_AddItemToArray(list, o);
}

static const cJSON *item_by_id(const cJSON *items, const char *id) {
    const cJSON *it = NULL;
    cJSON_ArrayForEach(it, items) {
        const char *i = json_str(it, "id");
        if (i && strcasecmp(i, id) == 0) return it;
    }
    return NULL;
}

/* The list of a saved device: what its setting names (ticked), then what else was found */
static cJSON *pick_list(const char *value, const cJSON *found) {
    cJSON *list = cJSON_CreateArray();
    char group[64] = "", id[64];
    const char *p = value;
    while (pick_next(&p, group, id, sizeof(id))) {
        if (!item_by_id(list, id)) pick_item(list, id, item_by_id(found, id), 1);
    }
    const cJSON *f = NULL;
    cJSON_ArrayForEach(f, found) {
        const char *i = json_str(f, "id");
        if (i && !item_by_id(list, i)) pick_item(list, i, f, 0);
    }
    return list;
}

/* Keeps a status's "items" for the session, unless it was cancelled meanwhile */
static void take_items(const cJSON *status, unsigned gen) {
    const cJSON *items = cJSON_GetObjectItemCaseSensitive(status, "items");
    pthread_mutex_lock(&S.lock);
    if (gen == S.gen && cJSON_IsArray(items)) {
        cJSON_Delete(S.items);
        S.items = cJSON_Duplicate(items, 1);
    }
    pthread_mutex_unlock(&S.lock);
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
            device_for_host(d->string, r->host, dev_id, sizeof(dev_id), dev_name, sizeof(dev_name), NULL);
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
                char pid[64];
                int is_same_plugin = plugin_mgr_device_plugin_id(d, pid, sizeof(pid)) && strcmp(pid, plugin) == 0;
                if (!is_same_plugin && pair_device_matches(d, rules)) {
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

/* A saved device is eligible only while its plugin offers a pairing exchange.
 * The remote gets an ID, never the address, credentials or manifest. */
static int pair_target(const cJSON *dev, char plugin[64], const char **host) {
    if (cJSON_IsTrue(cJSON_GetObjectItemCaseSensitive(dev, "hideOnRemote")) ||
        !plugin_mgr_device_plugin_id(dev, plugin, 64) || !plugin_mgr_is_safe_id(plugin)) return 0;
    *host = json_str(cJSON_GetObjectItemCaseSensitive(dev, "config"), "host");
    if (!*host) *host = "";
    if (strlen(*host) >= sizeof(S.host)) return 0;
    /* a pick-list device may have no one address: its plugin searches for what it lists */
    if (!**host && !has_pick_list(plugin)) return 0;
    cJSON *pairing = plugin_mgr_get_manifest_item(plugin, "pairing");
    const cJSON *sup = cJSON_GetObjectItemCaseSensitive(pairing, "supported");
    int ok = cJSON_IsObject(pairing) && (!sup || cJSON_IsTrue(sup));
    cJSON_Delete(pairing);
    return ok;
}

/* pick: also the pick-list devices without an address, for a caller that can show their list */
static cJSON *pairable_ids(int pick) {
    cJSON *ids = cJSON_CreateArray();
    cfg_snap_t *snap = NULL;
    const cJSON *root = config_store_devices_acquire(&snap);
    const cJSON *dev;
    cJSON_ArrayForEach(dev, cJSON_GetObjectItemCaseSensitive(root, "devices")) {
        char id[32], plugin[64];
        const char *host;
        id_of(cJSON_GetObjectItemCaseSensitive(dev, "id"), id, sizeof(id));
        /* Without an address: only for a caller that shows pick lists, or "done" would read as
         * paired with nothing changed */
        if (id[0] && strlen(id) <= 4 && strspn(id, "0123456789") == strlen(id) &&
            pair_target(dev, plugin, &host) && (pick || host[0]))
            cJSON_AddItemToArray(ids, cJSON_CreateString(id));
    }
    config_store_release(&snap);
    return ids;
}

/* Resolve by exact ID, even if two saved devices have the same display name. */
static int load_target_locked(const char *wanted) {
    cfg_snap_t *snap = NULL;
    const cJSON *root = config_store_devices_acquire(&snap);
    const cJSON *dev;
    cJSON_ArrayForEach(dev, cJSON_GetObjectItemCaseSensitive(root, "devices")) {
        char id[32], plugin[64];
        const char *host;
        id_of(cJSON_GetObjectItemCaseSensitive(dev, "id"), id, sizeof(id));
        if (strcmp(id, wanted)) continue;
        if (!pair_target(dev, plugin, &host)) break;
        cJSON *cfg = cJSON_Duplicate(cJSON_GetObjectItemCaseSensitive(dev, "config"), 1);
        if (!cfg) break;
        reset_locked();
        S.device_only = 1;
        S.config = cfg;
        copy_s(S.device_id, sizeof(S.device_id), id);
        copy_s(S.device_name, sizeof(S.device_name), json_str(dev, "name"));
        copy_s(S.plugin, sizeof(S.plugin), plugin);
        copy_s(S.host, sizeof(S.host), host);
        const cJSON *port = cJSON_GetObjectItemCaseSensitive(cfg, "port");
        if (cJSON_IsNumber(port) && port->valueint > 0 && port->valueint <= 65535) S.port = port->valueint;
        config_store_release(&snap);
        return 1;
    }
    config_store_release(&snap);
    return 0;
}

static void job_finish(cJSON *req, unsigned gen);

static void enter_paired(const cJSON *learned, unsigned gen) {
    /* A saved pick-list device keeps what it names: what the plugin learned for that setting
     * (for a client without a list) is not merged in */
    char plug[64], key[64] = "";
    pthread_mutex_lock(&S.lock);
    copy_s(plug, sizeof(plug), S.plugin);
    int saved_device = S.device_only;
    pthread_mutex_unlock(&S.lock);
    int picking = saved_device && pick_field(plug, key, sizeof(key));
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
        if (!it->string || (picking && strcmp(it->string, key) == 0)) continue;
        cJSON_DeleteItemFromObjectCaseSensitive(S.config, it->string);
        cJSON_AddItemToObject(S.config, it->string, cJSON_Duplicate(it, 1));
    }
    const cJSON *h = cJSON_GetObjectItemCaseSensitive(S.config, "host");
    if (!S.device_only && cJSON_IsString(h)) copy_s(S.host, sizeof(S.host), h->valuestring);
    char plugin[64], dev_id[32];
    copy_s(plugin, sizeof(plugin), S.plugin);
    copy_s(dev_id, sizeof(dev_id), S.device_id);
    int device_only = S.device_only;
    pthread_mutex_unlock(&S.lock);

    if (device_only) {
        if (picking) {
            /* what the device controls is the user's choice: nothing is saved until "pick" */
            pthread_mutex_lock(&S.lock);
            /* a remote's built-in screen has no list to show */
            int builtin = strncmp(S.started_by, "device:", 7) == 0 || strncmp(S.started_by, "remote:", 7) == 0;
            if (gen == S.gen && !builtin) {
                const char *value = json_str(S.config, key);
                cJSON *list = pick_list(value ? value : "", S.items);
                cJSON_Delete(S.items);
                S.items = list;
                S.picking = 1;
            }
            pthread_mutex_unlock(&S.lock);
            if (builtin) set_stage(gen, "error", "Choose them in the web app");
            else set_stage(gen, "done", "Search finished");
            return;
        }
        job_finish(NULL, gen); /* keep name, commands and every activity as-is */
        return;
    }
    cJSON *acts = suggest_activities(plugin, dev_id);
    pthread_mutex_lock(&S.lock);
    if (gen == S.gen) {
        cJSON_Delete(S.activities);
        S.activities = acts;
        acts = NULL;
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
    int device_only = S.device_only;
    pthread_mutex_unlock(&S.lock);

    cJSON *pairing = plugin_mgr_get_manifest_item(plugin, "pairing");
    const cJSON *sup = pairing ? cJSON_GetObjectItemCaseSensitive(pairing, "supported") : NULL;
    if (!pairing || (sup && !cJSON_IsTrue(sup))) {
        /* nothing to pair (a Roku answers anyone on the network) */
        cJSON_Delete(pairing);
        if (device_only) set_stage(gen, "error", "Device unavailable");
        else enter_paired(NULL, gen);
        return;
    }
    const cJSON *pl = cJSON_GetObjectItemCaseSensitive(pairing, "pin_length");
    const cJSON *to = cJSON_GetObjectItemCaseSensitive(pairing, "timeout_s");
    int timeout_s = cJSON_IsNumber(to) ? to->valueint : 30;
    if (timeout_s < 5) timeout_s = 5;
    if (timeout_s > 120) timeout_s = 120;
    pthread_mutex_lock(&S.lock);
    if (gen == S.gen) S.pin_length = cJSON_IsNumber(pl) ? pl->valueint : 4;
    pthread_mutex_unlock(&S.lock);
    cJSON_Delete(pairing);

    if (!set_stage(gen, "pairing", "Asking the device to pair")) return;
    cJSON *res = plugin_pair_step(plugin, "start", host, port, NULL);
    const char *stage = json_str(res, "stage");
    const char *msg = json_str(res, "message");
    const cJSON *ok = cJSON_GetObjectItemCaseSensitive(res, "ok");
    if (!res || (ok && !cJSON_IsTrue(ok)) || !stage || strcmp(stage, "error") == 0) {
        set_stage(gen, "error", msg ? msg : "The device did not answer the pairing");
        cJSON_Delete(res);
        return;
    }
    if (strcmp(stage, "done") == 0) {
        take_items(res, gen);
        enter_paired(cJSON_GetObjectItemCaseSensitive(res, "config"), gen);
        cJSON_Delete(res);
        return;
    }
    /* Normalize the PIN prompts used by existing plugins at the session boundary.
     * The direct plugin route still returns the plugin's original status. */
    if (strcmp(stage, "pin") == 0 || strcmp(stage, "need_pin") == 0 ||
        strcmp(stage, "pin_required") == 0) {
        set_stage(gen, "pin_required", msg ? msg : "Enter the code shown on the device");
        cJSON_Delete(res);
        return;
    }
    /* listening or confirm_on_device: the plugin finishes on its own; poll its status */
    int is_listen = strcmp(stage, "listening") == 0;
    set_stage(gen, is_listen ? "listening" : "confirm_on_device",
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
            take_items(st, gen);
            enter_paired(cJSON_GetObjectItemCaseSensitive(st, "config"), gen);
            cJSON_Delete(st);
            return;
        }
        if (sst && strcmp(sst, "error") == 0) {
            set_stage(gen, "error", json_str(st, "message") ? json_str(st, "message") : "Pairing failed");
            cJSON_Delete(st);
            return;
        }
        cJSON_Delete(st);
    }
    set_stage(gen, "error", "The device did not finish pairing in time");
}

static void job_pin(const char *pin, unsigned gen) {
    pthread_mutex_lock(&S.lock);
    char plugin[64], host[64];
    copy_s(plugin, sizeof(plugin), S.plugin);
    copy_s(host, sizeof(host), S.host);
    int port = S.port;
    pthread_mutex_unlock(&S.lock);
    if (!set_stage(gen, "pairing", "Checking the code")) return;
    cJSON *res = plugin_pair_step(plugin, "pin", host, port, pin);
    const char *stage = json_str(res, "stage");
    pthread_mutex_lock(&S.lock);
    int cur = gen == S.gen;
    pthread_mutex_unlock(&S.lock);
    if (cur && stage && strcmp(stage, "done") == 0) {
        take_items(res, gen);
        enter_paired(cJSON_GetObjectItemCaseSensitive(res, "config"), gen);
    } else if (cur) {
        const char *m = json_str(res, "message");
        set_stage(gen, "error", m ? m : "The code was not accepted. Start again for a new code.");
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

/* A new Hub or an unused slot may have no file yet. Never treat an
 * unreadable, truncated or oversized existing file as an empty slot. */
static int backup_file(const char *path) {
    struct stat st;
    if (lstat(path, &st) != 0) return errno == ENOENT;
    if (!S_ISREG(st.st_mode) || st.st_size <= 0) return 0;
    size_t len = 0;
    char *txt = read_file_text_alloc(path, PS_MAP_MAX * 4, &len);
    char bak[256];
    int n = snprintf(bak, sizeof(bak), "%s" PS_BACKUP_SUFFIX, path);
    int ok = txt && len == (size_t)st.st_size && n > 0 && (size_t)n < sizeof(bak)
             && write_file_atomic_sized(bak, txt, len) == 0;
    free(txt);
    return ok;
}

static int backup_pairing_files(void) {
    if (!backup_file(HARMONY_DATA_DIR "/config/devices.json") ||
        !backup_file(HARMONY_DATA_DIR "/config/activities.json")) return 0;
    for (int slot = 1; slot <= PS_MAX_SLOTS; slot++) {
        char path[160];
        snprintf(path, sizeof(path), HARMONY_DATA_DIR "/remote_slot%d_map.json", slot);
        if (!backup_file(path)) return 0;
    }
    return 1;
}

/* A remote with a screen: anything but the Companion and the Smart Control */
static int map_has_screen(const cJSON *map) {
    const char *r = json_str(map, "remote");
    return !(r && (strcasestr(r, "Companion") || strcasestr(r, "Smart Control")));
}

static void job_finish(cJSON *req, unsigned gen) {
    pthread_mutex_lock(&S.lock);
    char plugin[64], dev_id[32];
    copy_s(plugin, sizeof(plugin), S.plugin);
    copy_s(dev_id, sizeof(dev_id), S.device_id);
    cJSON *config = S.config ? cJSON_Duplicate(S.config, 1) : cJSON_CreateObject();
    char expected_host[64] = "";
    if (S.device_only) copy_s(expected_host, sizeof(expected_host), S.host);
    char name[128];
    copy_s(name, sizeof(name), S.device_name[0] ? S.device_name : S.plugin_name);
    pthread_mutex_unlock(&S.lock);
    const char *rname = json_str(req, "name");
    if (rname && rname[0]) copy_s(name, sizeof(name), rname);

    if (!config || !set_stage(gen, "applying", expected_host[0] ? "Saving pairing" : "Saving the device and its activities")) {
        if (!config) set_stage(gen, "error", "Could not copy saved configuration");
        cJSON_Delete(config);
        return;
    }
    if (!backup_pairing_files()) {
        cJSON_Delete(config);
        set_stage(gen, "error", "Backup failed. No device, activity or remote changes were saved.");
        return;
    }
    char path[160];
    cJSON *result = cJSON_CreateObject();

    /* 1. The device */
    cJSON *dev_def = plugin_mgr_get_device_definition(plugin);
    cJSON *save = cJSON_CreateObject();
    int created = !dev_id[0];
    if (!created) cJSON_AddStringToObject(save, "deviceId", dev_id);
    if (expected_host[0]) cJSON_AddStringToObject(save, "expectedPairHost", expected_host);
    else cJSON_AddStringToObject(save, "name", name);
    cJSON_AddStringToObject(save, "plugin", plugin);
    cJSON_AddItemToObject(save, "config", config);
    if (created) {
        char type[96];
        snprintf(type, sizeof(type), "plugin:%s", plugin);
        cJSON_AddStringToObject(save, "type", type);
        const char *mf = json_str(dev_def, "manufacturer");
        if (mf) cJSON_AddStringToObject(save, "manufacturer", mf);
        cJSON *cmds = cJSON_AddArrayToObject(save, "commands");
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
    }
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
        set_stage(gen, "error", msg);
        return;
    }
    cJSON_Delete(resp);
    cJSON_AddStringToObject(result, "device_id", got_id);
    cJSON_AddBoolToObject(result, "created", created);
    pthread_mutex_lock(&S.lock);
    if (gen == S.gen) {
        copy_s(S.device_id, sizeof(S.device_id), got_id);
        copy_s(S.device_name, sizeof(S.device_name), name);
    }
    pthread_mutex_unlock(&S.lock);

    cJSON *new_cmds = device_command_names(got_id);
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
        if (is_replace && (!old[0] || strcmp(old, got_id) == 0)) continue;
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
        if (is_replace) {
            const char *seqs[2] = { "startSequence", "stopSequence" };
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
        if (is_replace && old_idx >= 0) {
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
                k += pair_replace_device_refs(am, old, got_id, replaces, new_cmds, kept);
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
        int k = add_keys(dm, cJSON_GetObjectItemCaseSensitive(remote_keys, "all"), got_id, new_cmds);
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

/* "pick": {"add": [ids], "remove": [ids]} of the list on screen, saved as the device's setting */
static void job_pick(const cJSON *req, unsigned gen) {
    pthread_mutex_lock(&S.lock);
    char plugin[64], dev_id[32];
    copy_s(plugin, sizeof(plugin), S.plugin);
    copy_s(dev_id, sizeof(dev_id), S.device_id);
    pthread_mutex_unlock(&S.lock);
    char key[64] = "", value[1024];
    cJSON *config = NULL;
    cfg_snap_t *snap = NULL;
    const cJSON *root = config_store_devices_acquire(&snap);
    const cJSON *d = NULL;
    cJSON_ArrayForEach(d, cJSON_GetObjectItemCaseSensitive(root, "devices")) {
        char pid[64];
        if (str_eq(cJSON_GetObjectItemCaseSensitive(d, "id"), dev_id) &&
            plugin_mgr_device_plugin_id(d, pid, sizeof(pid)) && strcmp(pid, plugin) == 0)
            config = cJSON_Duplicate(cJSON_GetObjectItemCaseSensitive(d, "config"), 1);
    }
    config_store_release(&snap);
    const cJSON *add = cJSON_GetObjectItemCaseSensitive(req, "add");
    const cJSON *remove = cJSON_GetObjectItemCaseSensitive(req, "remove");
    const char *stored = config && pick_field(plugin, key, sizeof(key)) ? json_str(config, key) : NULL;
    if (!config || !key[0] || !pick_value(stored ? stored : "", add, remove, value, sizeof(value))) {
        cJSON_Delete(config);
        set_stage(gen, "error", "The device changed or its list is too long. Nothing was saved.");
        return;
    }
    cJSON_DeleteItemFromObjectCaseSensitive(config, key);
    cJSON_AddStringToObject(config, key, value);
    if (!backup_file(HARMONY_DATA_DIR "/config/devices.json")) {
        cJSON_Delete(config);
        set_stage(gen, "error", "Backup failed. Nothing was saved.");
        return;
    }
    cJSON *save = cJSON_CreateObject();
    cJSON_AddStringToObject(save, "deviceId", dev_id);
    cJSON_AddStringToObject(save, "plugin", plugin);
    cJSON_AddItemToObject(save, "config", config);
    int code = 0;
    cJSON *resp = loop_json("POST", "/api/device-save", save, &code);
    cJSON_Delete(save);
    cJSON_Delete(resp);
    if (code != 200) {
        set_stage(gen, "error", "The device could not be saved");
        return;
    }
    pthread_mutex_lock(&S.lock);
    if (gen == S.gen) {
        cJSON *it = NULL;
        cJSON_ArrayForEach(it, S.items) {
            const char *id = json_str(it, "id");
            if (!id || (!list_has(add, id) && !list_has(remove, id))) continue;
            cJSON_ReplaceItemInObjectCaseSensitive(it, "picked", cJSON_CreateBool(!list_has(remove, id)));
        }
        S.picked_saved = 1;
    }
    pthread_mutex_unlock(&S.lock);
    set_stage(gen, "done", "Saved");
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
        case JOB_PICK: job_pick(j->fin, j->gen); break;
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

static cJSON *state_with_error(const char *error) {
    cJSON *o = pair_session_state();
    if (error && o) {
        cJSON_ReplaceItemInObjectCaseSensitive(o, "ok", cJSON_CreateFalse());
        cJSON_ReplaceItemInObjectCaseSensitive(o, "error", cJSON_CreateString(error));
    }
    return o;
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

int pair_session_request(const cJSON *j, cJSON **out) {
    const char *action = json_str(j, "action");
    if (!cJSON_IsObject(j) || !action) {
        *out = state_with_error("Give an action: discover, start, pin, pick, finish or cancel");
        return 400;
    }
    int force = cJSON_IsTrue(cJSON_GetObjectItemCaseSensitive(j, "force"));
    char who[24];
    client_label(j, who, sizeof(who));
    const char *err = NULL;
    int code = 200;
    int changed = 0;

    pthread_mutex_lock(&S.lock);
    const char *target = json_str(j, "device_id");
    if (!strcmp(action, "pair_device")) {
        if (session_busy_locked()) {
            code = 409;
            err = "Another pairing is running";
        } else if (!target || !*target || strlen(target) > 4 || strspn(target, "0123456789") != strlen(target) ||
                   !load_target_locked(target)) {
            code = 400;
            err = "Device unavailable";
        } else {
            copy_s(S.started_by, sizeof(S.started_by), who);
            copy_s(S.stage, sizeof(S.stage), "pairing");
            copy_s(S.message, sizeof(S.message), "Connecting");
            queue_locked(JOB_START);
            changed = 1;
        }
    } else if ((target && (!S.device_only || strcmp(target, S.device_id) || strcmp(who, S.started_by))) ||
               (S.device_only && !target && (!strcmp(action, "pin") || !strcmp(action, "pick")))) {
        code = 409;
        err = "Pairing changed";
    } else if (strcmp(action, "cancel") == 0) {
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
                /* Match again on selection. The device may have changed since discovery.
                 * Preserve user settings and overlay only values supplied by this pairing. */
                int loaded = device_for_host(S.plugin, S.host, S.device_id, sizeof(S.device_id),
                                             S.device_name, sizeof(S.device_name), &S.config);
                if (!S.device_name[0] && cand) copy_s(S.device_name, sizeof(S.device_name), c_name);
                if (!S.port && S.config) {
                    const cJSON *saved = cJSON_GetObjectItemCaseSensitive(S.config, "port");
                    if (cJSON_IsNumber(saved) && saved->valueint > 0 && saved->valueint <= 65535)
                        S.port = saved->valueint;
                }
                cJSON *dd = plugin_mgr_get_device_definition(S.plugin);
                const char *dn = json_str(dd, "display_name");
                copy_s(S.plugin_name, sizeof(S.plugin_name), dn ? dn : S.plugin);
                if (!S.device_name[0]) copy_s(S.device_name, sizeof(S.device_name), S.plugin_name);
                cJSON_Delete(dd);
                if (!loaded || (c_dev[0] && strcmp(c_dev, S.device_id) != 0)) {
                    err = loaded ? "The selected device changed. Search again." : "Could not copy saved configuration";
                    code = loaded ? 409 : 500;
                    reset_locked();
                } else if (!plugin_mgr_is_safe_id(S.plugin) || !S.host[0]) {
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
    } else if (strcmp(action, "pick") == 0) {
        /* only ids of the list on screen */
        int valid = 1;
        const char *lists[2] = { "add", "remove" };
        for (int l = 0; l < 2; l++) {
            const cJSON *ids = cJSON_GetObjectItemCaseSensitive(j, lists[l]), *id = NULL;
            valid &= !ids || cJSON_IsArray(ids);
            cJSON_ArrayForEach(id, ids) valid &= cJSON_IsString(id) && item_by_id(S.items, id->valuestring) != NULL;
        }
        if (strcmp(S.stage, "done") != 0 || !S.picking) {
            err = "No list is waiting for a choice";
            code = 409;
        } else if (!valid) {
            err = "Not in the list";
            code = 400;
        } else {
            cJSON_Delete(S.job_finish);
            S.job_finish = cJSON_Duplicate(j, 1);
            copy_s(S.stage, sizeof(S.stage), "applying");
            copy_s(S.message, sizeof(S.message), "Saving");
            queue_locked(JOB_PICK);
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
    } else {
        err = "Unknown action";
        code = 400;
    }
    if (!err) S.touched = time(NULL);
    pthread_mutex_unlock(&S.lock);
    if (changed) publish();
    *out = state_with_error(err);
    return code;
}

cJSON *pair_session_devices(void) { return pairable_ids(1); }

int http_api_pair_session_handle(int client_fd, const char *method, const char *path,
                                 const char *query, const char *body, const char *req) {
    (void)req;
    if (!strcmp(path, "/api/pair-session/devices") && !strcmp(method, "GET")) {
        cJSON *ids = pairable_ids(query && strstr(query, "pick=1"));
        send_cjson_resp(client_fd, 200, ids);
        cJSON_Delete(ids);
        close(client_fd);
        return 1;
    }
    if (strcmp(path, "/api/pair-session") != 0) return 0;
    if (strcmp(method, "GET") == 0) {
        cJSON *state = pair_session_state();
        send_cjson_resp(client_fd, 200, state);
        cJSON_Delete(state);
        close(client_fd);
        return 1;
    }
    if (strcmp(method, "POST") != 0) {
        send_json_error(client_fd, 405, "GET or POST");
        close(client_fd);
        return 1;
    }
    cJSON *j = body ? cJSON_Parse(body) : NULL, *out = NULL;
    int code = pair_session_request(j, &out);
    cJSON_Delete(j);
    send_cjson_resp(client_fd, code, out);
    cJSON_Delete(out);
    close(client_fd);
    return 1;
}
