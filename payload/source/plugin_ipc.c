#define _GNU_SOURCE
#include "plugin_ipc.h"
#include "plugin_mgr.h"
#include "device_state.h"
#include "config_store.h"
#include "orchestrator.h"
#include "hub_events.h"
#include "rf_proto.h"
#include "cJSON.h"

#include <arpa/inet.h>
#include <errno.h>
#include <fcntl.h>
#include <netinet/in.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <time.h>
#include <unistd.h>

#define PLUGIN_IPC_MAX_PENDING 64
#define PLUGIN_IPC_REQ_TTL_MS 15000
#define PLUGIN_IPC_MAX_POLL_BATCH 64

typedef struct {
    int used;
    int done;
    int ok;
    int want_data;
    char id[PLUGIN_IPC_REQ_ID_MAX];
    char plugin_id[64];
    char device_id[64];
    char command[64];
    char reason[PLUGIN_IPC_REASON_MAX];
    char *data_json;
    long long created_ms;
    plugin_ipc_reply_fn fn; /* who is told (plugin_ipc_on_reply), NULL: somebody asks */
    void *arg;
} plugin_ipc_req_t;

static void clear_req_slot_locked(plugin_ipc_req_t **rp) {
    if (!rp || !*rp) return;
    free((*rp)->data_json);
    free(*rp);
    *rp = NULL;
}

static int s_fd = -1;
static char s_sock_path[128];
static pthread_mutex_t s_lock = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t s_cond = PTHREAD_COND_INITIALIZER;
static int s_cond_init = 0;
static plugin_ipc_req_t *s_reqs[PLUGIN_IPC_MAX_PENDING];
static uint64_t s_next_id = 1;
static unsigned s_run_tag = 0;
static __thread int t_track_wait = 0; /* 1 tracked, 2 only with a free slot */
static __thread int t_track_data = 0;
static plugin_ipc_mqtt_handler_t s_mqtt_handler = NULL;

void plugin_ipc_set_mqtt_handler(plugin_ipc_mqtt_handler_t handler) {
    s_mqtt_handler = handler;
}

void plugin_ipc_track_begin(void) {
    t_track_wait = 1;
    t_track_data = 0;
}

void plugin_ipc_track_begin_data(void) {
    t_track_wait = 1;
    t_track_data = 1;
}

void plugin_ipc_track_spare(void) {
    t_track_wait = 2;
}

void plugin_ipc_track_end(void) {
    t_track_wait = 0;
    t_track_data = 0;
}

static long long mono_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (long long)ts.tv_sec * 1000LL + (long long)(ts.tv_nsec / 1000000L);
}

static void ensure_cond_init_locked(void) {
    if (s_cond_init) return;
    pthread_condattr_t attr;
    pthread_condattr_init(&attr);
    pthread_condattr_setclock(&attr, CLOCK_MONOTONIC);
    pthread_cond_init(&s_cond, &attr);
    pthread_condattr_destroy(&attr);
    s_cond_init = 1;
}

static void sanitize_reason(const char *in, char *out, size_t out_sz) {
    if (!out || out_sz == 0) return;
    out[0] = '\0';
    if (!in) return;
    size_t j = 0;
    for (size_t i = 0; in[i] && j + 1 < out_sz; i++) {
        unsigned char c = (unsigned char)in[i];
        if (c < 0x20 || c == 0x7f) continue;
        out[j++] = (char)c;
    }
    out[j] = '\0';
}

int plugin_ipc_init(void) {
    pthread_mutex_lock(&s_lock);
    ensure_cond_init_locked();
    for (int i = 0; i < PLUGIN_IPC_MAX_PENDING; i++) {
        clear_req_slot_locked(&s_reqs[i]);
    }
    pthread_mutex_unlock(&s_lock);

    if (s_fd >= 0) {
        close(s_fd);
        s_fd = -1;
    }

    mkdir(HARMONY_PLUGINS_RUN_DIR, 0755);
    snprintf(s_sock_path, sizeof(s_sock_path), "%s/%s", HARMONY_PLUGINS_RUN_DIR, PLUGIN_IPC_SOCK_NAME);
    unlink(s_sock_path);

    int fd = socket(AF_UNIX, SOCK_DGRAM, 0);
    if (fd < 0) return -1;

    int flags = fcntl(fd, F_GETFL, 0);
    if (flags >= 0) fcntl(fd, F_SETFL, flags | O_NONBLOCK);
    fcntl(fd, F_SETFD, FD_CLOEXEC);

    int rcvbuf = 65536;
    setsockopt(fd, SOL_SOCKET, SO_RCVBUF, &rcvbuf, sizeof(rcvbuf));

    struct sockaddr_un sun;
    memset(&sun, 0, sizeof(sun));
    sun.sun_family = AF_UNIX;
    if (strlen(s_sock_path) >= sizeof(sun.sun_path)) {
        close(fd);
        return -1;
    }
    snprintf(sun.sun_path, sizeof(sun.sun_path), "%s", s_sock_path);

    if (bind(fd, (struct sockaddr *)&sun, sizeof(sun)) != 0) {
        close(fd);
        return -1;
    }
    chmod(s_sock_path, 0666);
    s_fd = fd;
    return 0;
}

/* Ends one request with a listener that waited max_ms or longer (-1: any) without its reply; 0 when
 * there is none */
static int tell_overdue(long long max_ms) {
    long long now = mono_ms();
    plugin_ipc_reply_fn fn = NULL;
    void *arg = NULL;
    pthread_mutex_lock(&s_lock);
    for (int i = 0; i < PLUGIN_IPC_MAX_PENDING && !fn; i++) {
        plugin_ipc_req_t *r = s_reqs[i];
        if (!r || !r->used || !r->fn || now - r->created_ms < max_ms) continue;
        fn = r->fn;
        arg = r->arg;
        clear_req_slot_locked(&s_reqs[i]);
    }
    pthread_mutex_unlock(&s_lock);
    if (fn) fn(arg, -1, "", NULL);
    return fn != NULL;
}

int plugin_ipc_fd(void) {
    return s_fd;
}

void plugin_ipc_shutdown(void) {
    if (s_fd >= 0) {
        close(s_fd);
        s_fd = -1;
    }
    if (s_sock_path[0]) {
        unlink(s_sock_path);
        s_sock_path[0] = '\0';
    }
    while (tell_overdue(-1)) {
    }
    pthread_mutex_lock(&s_lock);
    for (int i = 0; i < PLUGIN_IPC_MAX_PENDING; i++) {
        if (s_reqs[i] && s_reqs[i]->used && !s_reqs[i]->done) {
            s_reqs[i]->done = 1;
            s_reqs[i]->ok = 0;
            snprintf(s_reqs[i]->reason, sizeof(s_reqs[i]->reason), "hub shutting down");
        }
    }
    if (s_cond_init) pthread_cond_broadcast(&s_cond);
    pthread_mutex_unlock(&s_lock);
}

int plugin_ipc_alloc_req(const char *plugin_id, const char *device_id, const char *command,
                         char *out_id, size_t out_sz) {
    if (!plugin_id || !plugin_id[0] || !out_id || out_sz < 4) return -1;

    long long now = mono_ms();
    pthread_mutex_lock(&s_lock);
    ensure_cond_init_locked();

    if (s_run_tag == 0) {
        s_run_tag = ((unsigned)time(NULL) ^ (unsigned)getpid());
        if (s_run_tag == 0) s_run_tag = 1;
    }
    uint64_t seq = s_next_id++;
    snprintf(out_id, out_sz, "%u-%llu", s_run_tag, (unsigned long long)seq);

    if (!t_track_wait) {
        pthread_mutex_unlock(&s_lock);
        return 0;
    }

    int slot = -1;
    int oldest_slot = 0;
    long long oldest_ms = 0;
    for (int i = 0; i < PLUGIN_IPC_MAX_PENDING; i++) {
        if (!s_reqs[i] || !s_reqs[i]->used) {
            slot = i;
            break;
        }
        if (now - s_reqs[i]->created_ms > PLUGIN_IPC_REQ_TTL_MS) {
            slot = i;
            break;
        }
        if (oldest_ms == 0 || s_reqs[i]->created_ms < oldest_ms) {
            oldest_ms = s_reqs[i]->created_ms;
            oldest_slot = i;
        }
    }
    if (slot < 0 && t_track_wait == 2) {
        pthread_mutex_unlock(&s_lock);
        return 0;
    }
    if (slot < 0) slot = oldest_slot;

    plugin_ipc_req_t *r = calloc(1, sizeof(*r)); /* first: the old request keeps its slot without it */
    if (!r) {
        pthread_mutex_unlock(&s_lock);
        return -1;
    }
    plugin_ipc_reply_fn old_fn = (s_reqs[slot] && s_reqs[slot]->used) ? s_reqs[slot]->fn : NULL;
    void *old_arg = s_reqs[slot] ? s_reqs[slot]->arg : NULL;
    clear_req_slot_locked(&s_reqs[slot]);
    s_reqs[slot] = r;
    r->used = 1;
    r->done = 0;
    r->want_data = t_track_data ? 1 : 0;
    r->created_ms = now;
    snprintf(r->id, sizeof(r->id), "%s", out_id);
    snprintf(r->plugin_id, sizeof(r->plugin_id), "%s", plugin_id);
    snprintf(r->device_id, sizeof(r->device_id), "%s", device_id ? device_id : "");
    snprintf(r->command, sizeof(r->command), "%s", command ? command : "");

    pthread_mutex_unlock(&s_lock);
    if (old_fn) old_fn(old_arg, -1, "", NULL);
    return 0;
}

int plugin_ipc_on_reply(const char *req_id, plugin_ipc_reply_fn fn, void *arg) {
    int rc = -1;
    pthread_mutex_lock(&s_lock);
    for (int i = 0; req_id && req_id[0] && i < PLUGIN_IPC_MAX_PENDING; i++) {
        if (!s_reqs[i] || !s_reqs[i]->used || strcmp(s_reqs[i]->id, req_id) != 0) continue;
        s_reqs[i]->fn = fn;
        s_reqs[i]->arg = arg;
        rc = 0;
        break;
    }
    pthread_mutex_unlock(&s_lock);
    return rc;
}

static int wait_reply_impl(const char *req_id, int timeout_ms, int max_timeout_ms,
                           int *out_ok, char *out_reason, size_t reason_sz,
                           char **out_data_json) {
    if (out_data_json) *out_data_json = NULL;
    if (!req_id || !req_id[0]) return -1;
    if (timeout_ms <= 0) timeout_ms = 2000;
    if (timeout_ms > max_timeout_ms) timeout_ms = max_timeout_ms;

    struct timespec deadline;
    clock_gettime(CLOCK_MONOTONIC, &deadline);
    deadline.tv_sec += timeout_ms / 1000;
    deadline.tv_nsec += (long)(timeout_ms % 1000) * 1000000L;
    if (deadline.tv_nsec >= 1000000000L) {
        deadline.tv_sec++;
        deadline.tv_nsec -= 1000000000L;
    }

    int rc = -1;
    pthread_mutex_lock(&s_lock);
    ensure_cond_init_locked();
    for (;;) {
        int found = -1;
        for (int i = 0; i < PLUGIN_IPC_MAX_PENDING; i++) {
            if (s_reqs[i] && s_reqs[i]->used && strcmp(s_reqs[i]->id, req_id) == 0) {
                found = i;
                break;
            }
        }
        if (found < 0) break;
        if (s_reqs[found]->done) {
            if (out_ok) *out_ok = s_reqs[found]->ok;
            if (out_reason && reason_sz > 0) {
                snprintf(out_reason, reason_sz, "%s", s_reqs[found]->reason);
            }
            if (out_data_json && s_reqs[found]->data_json) {
                *out_data_json = s_reqs[found]->data_json;
                s_reqs[found]->data_json = NULL;
            }
            clear_req_slot_locked(&s_reqs[found]);
            rc = 0;
            break;
        }
        int wr = pthread_cond_timedwait(&s_cond, &s_lock, &deadline);
        if (wr == ETIMEDOUT) {
            /* Clean up slot on timeout if still present */
            for (int i = 0; i < PLUGIN_IPC_MAX_PENDING; i++) {
                if (s_reqs[i] && s_reqs[i]->used && strcmp(s_reqs[i]->id, req_id) == 0) {
                    clear_req_slot_locked(&s_reqs[i]);
                    break;
                }
            }
            if (out_ok) *out_ok = 0;
            if (out_reason && reason_sz > 0) snprintf(out_reason, reason_sz, "plugin reply timed out");
            rc = -1;
            break;
        }
    }
    pthread_mutex_unlock(&s_lock);
    return rc;
}

int plugin_ipc_wait_reply(const char *req_id, int timeout_ms, int *out_ok,
                          char *out_reason, size_t reason_sz) {
    return wait_reply_impl(req_id, timeout_ms, 2000, out_ok, out_reason, reason_sz, NULL);
}

int plugin_ipc_wait_reply_data(const char *req_id, int timeout_ms, int *out_ok,
                               char *out_reason, size_t reason_sz, char **out_data_json) {
    return wait_reply_impl(req_id, timeout_ms, PLUGIN_IPC_REQ_TTL_MS,
                           out_ok, out_reason, reason_sz, out_data_json);
}

int plugin_ipc_check_reply(const char *req_id, int *out_ok, char *out_reason, size_t reason_sz) {
    if (!req_id || !req_id[0]) return -1;
    int rc = -1;
    pthread_mutex_lock(&s_lock);
    for (int i = 0; i < PLUGIN_IPC_MAX_PENDING; i++) {
        if (!s_reqs[i] || !s_reqs[i]->used || strcmp(s_reqs[i]->id, req_id) != 0) continue;
        rc = 1;
        if (s_reqs[i]->done) {
            if (out_ok) *out_ok = s_reqs[i]->ok;
            if (out_reason && reason_sz > 0) snprintf(out_reason, reason_sz, "%s", s_reqs[i]->reason);
            clear_req_slot_locked(&s_reqs[i]);
            rc = 0;
        }
        break;
    }
    pthread_mutex_unlock(&s_lock);
    return rc;
}

int plugin_ipc_take_back(const char *req_id) {
    int heard = 0;
    if (!req_id || !req_id[0]) return 0;
    pthread_mutex_lock(&s_lock);
    for (int i = 0; i < PLUGIN_IPC_MAX_PENDING; i++) {
        if (s_reqs[i] && s_reqs[i]->used && strcmp(s_reqs[i]->id, req_id) == 0) {
            heard = s_reqs[i]->fn != NULL;
            clear_req_slot_locked(&s_reqs[i]);
            break;
        }
    }
    pthread_mutex_unlock(&s_lock);
    return heard;
}

void plugin_ipc_forget(const char *req_id) {
    (void)plugin_ipc_take_back(req_id);
}

/* Ends a tracked request with its result; one that is not known (any more) does nothing */
static void request_end(const char *req_id, int ok, const char *reason, const cJSON *data) {
    plugin_ipc_reply_fn fn = NULL;
    void *arg = NULL;
    pthread_mutex_lock(&s_lock);
    for (int i = 0; i < PLUGIN_IPC_MAX_PENDING; i++) {
        if (s_reqs[i] && s_reqs[i]->used && !s_reqs[i]->done && strcmp(s_reqs[i]->id, req_id) == 0) {
            s_reqs[i]->done = 1;
            s_reqs[i]->ok = ok;
            snprintf(s_reqs[i]->reason, sizeof(s_reqs[i]->reason), "%s", reason);
            fn = s_reqs[i]->fn;
            arg = s_reqs[i]->arg;
            if (s_reqs[i]->want_data && data && !fn) {
                free(s_reqs[i]->data_json);
                s_reqs[i]->data_json = cJSON_PrintUnformatted(data);
            }
            if (fn) clear_req_slot_locked(&s_reqs[i]);
            if (s_cond_init) pthread_cond_broadcast(&s_cond);
            break;
        }
    }
    pthread_mutex_unlock(&s_lock);
    if (fn) fn(arg, ok, reason, data);
}

void plugin_ipc_fail(const char *req_id, const char *reason) {
    if (req_id && req_id[0]) request_end(req_id, 0, reason ? reason : "", NULL);
}

static void handle_reply_datagram(const cJSON *obj) {
    const cJSON *jid = cJSON_GetObjectItemCaseSensitive(obj, "id");
    const cJSON *jok = cJSON_GetObjectItemCaseSensitive(obj, "ok");
    if (!cJSON_IsString(jid) || !jid->valuestring || !jid->valuestring[0]) return;
    if (!cJSON_IsBool(jok)) return;

    const cJSON *jreason = cJSON_GetObjectItemCaseSensitive(obj, "reason");
    char reason[PLUGIN_IPC_REASON_MAX];
    sanitize_reason(cJSON_IsString(jreason) ? jreason->valuestring : NULL, reason, sizeof(reason));
    request_end(jid->valuestring, cJSON_IsTrue(jok) ? 1 : 0, reason, cJSON_GetObjectItemCaseSensitive(obj, "data"));
}

static void handle_state_datagram(const cJSON *obj) {
    const char *reporter = cJSON_GetStringValue(cJSON_GetObjectItemCaseSensitive(obj, "reporter"));
    if (!reporter || !plugin_mgr_is_safe_id(reporter) || strcmp(reporter, "ha") == 0) {
        return;
    }
    cJSON *ans = NULL;
    int code = device_state_report(obj, DEVICE_STATE_SENDER_PLUGIN, &ans);
    if (code != 200) {
        const char *err = ans ? cJSON_GetStringValue(cJSON_GetObjectItemCaseSensitive(ans, "error")) : NULL;
        printf("[!] Plugin '%s' state report rejected (%d): %s\n", reporter, code, err ? err : "unknown error");
    } else if (ans) {
        const cJSON *rej = cJSON_GetObjectItemCaseSensitive(ans, "rejected");
        if (cJSON_IsArray(rej) && cJSON_GetArraySize(rej) > 0) {
            const cJSON *first = cJSON_GetArrayItem(rej, 0);
            const char *dev = first ? cJSON_GetStringValue(cJSON_GetObjectItemCaseSensitive(first, "device")) : NULL;
            const char *err = first ? cJSON_GetStringValue(cJSON_GetObjectItemCaseSensitive(first, "error")) : NULL;
            printf("[!] Plugin '%s' state report: %d entry(s) rejected (first %s: %s)\n",
                   reporter, cJSON_GetArraySize(rej), dev ? dev : "?", err ? err : "?");
        }
        /* entries applied with input null: the plugin has no answer to read, so the log says it */
        const cJSON *drop = cJSON_GetObjectItemCaseSensitive(ans, "inputs_dropped");
        if (cJSON_IsArray(drop) && cJSON_GetArraySize(drop) > 0) {
            const cJSON *first = cJSON_GetArrayItem(drop, 0);
            const char *dev = first ? cJSON_GetStringValue(cJSON_GetObjectItemCaseSensitive(first, "device")) : NULL;
            const char *err = first ? cJSON_GetStringValue(cJSON_GetObjectItemCaseSensitive(first, "error")) : NULL;
            printf("[!] Plugin '%s' state report: input of %d device(s) dropped, input null (first %s: %s)\n",
                   reporter, cJSON_GetArraySize(drop), dev ? dev : "?", err ? err : "?");
        }
        /* and entries applied without some of their command states */
        const cJSON *cdrop = cJSON_GetObjectItemCaseSensitive(ans, "commands_dropped");
        if (cJSON_IsArray(cdrop) && cJSON_GetArraySize(cdrop) > 0) {
            const cJSON *first = cJSON_GetArrayItem(cdrop, 0);
            const char *dev = first ? cJSON_GetStringValue(cJSON_GetObjectItemCaseSensitive(first, "device")) : NULL;
            const char *err = first ? cJSON_GetStringValue(cJSON_GetObjectItemCaseSensitive(first, "error")) : NULL;
            printf("[!] Plugin '%s' state report: commands of %d device(s) dropped (first %s: %s)\n",
                   reporter, cJSON_GetArraySize(cdrop), dev ? dev : "?", err ? err : "?");
        }
    }
    cJSON_Delete(ans);
}

static void handle_now_playing_datagram(const cJSON *obj);

/* ---- Generic Per-Device Now Playing table (plugins/API -> Hub -> /ws + hub_rf -> RF remotes) ---- */
#define NP_MAX_DEVS      32
#define NP_STALE_MS      (15LL * 60LL * 1000LL)

typedef struct {
    int used;
    int state;              /* RF_NP_STOPPED..RF_NP_LOADING */
    char device_id[32];
    char device_name[64];
    char reporter[64];
    char title[128];
    char artist[128];
    char album[128];
    char app[64];
    uint32_t elapsed_s;
    uint32_t duration_s;
    long long updated_mono_ms;
    time_t updated_ts;
} hub_now_playing_t;

static pthread_mutex_t s_np_lock = PTHREAD_MUTEX_INITIALIZER;
static hub_now_playing_t s_np_devs[NP_MAX_DEVS];
static hub_now_playing_t s_np_last_sent;
static char s_np_last_act[32] = "";
static int s_np_has_sent = 0;

static const char *np_state_name(int st) {
    switch (st) {
    case RF_NP_PLAYING: return "playing";
    case RF_NP_PAUSED:  return "paused";
    case RF_NP_LOADING: return "loading";
    default:            return "stopped";
    }
}

static int parse_np_state(const cJSON *v) {
    if (cJSON_IsNumber(v)) {
        int n = v->valueint;
        return (n >= RF_NP_STOPPED && n <= RF_NP_LOADING) ? n : RF_NP_STOPPED;
    }
    const char *s = cJSON_GetStringValue(v);
    if (!s) return RF_NP_STOPPED;
    if (strcasecmp(s, "playing") == 0) return RF_NP_PLAYING;
    if (strcasecmp(s, "paused") == 0) return RF_NP_PAUSED;
    if (strcasecmp(s, "loading") == 0 || strcasecmp(s, "seeking") == 0) return RF_NP_LOADING;
    return RF_NP_STOPPED;
}

static void np_id_text(const cJSON *j, char *out, size_t sz) {
    out[0] = '\0';
    if (cJSON_IsString(j) && j->valuestring) snprintf(out, sz, "%s", j->valuestring);
    else if (cJSON_IsNumber(j)) snprintf(out, sz, "%d", j->valueint);
}

static void np_copy_clean_str(char *dst, size_t dst_sz, const char *s) {
    if (!dst || dst_sz == 0) return;
    dst[0] = '\0';
    if (!s) return;
    size_t j = 0;
    for (size_t i = 0; s[i] && j + 1 < dst_sz; i++) {
        unsigned char c = (unsigned char)s[i];
        if (c < 0x20 || c == 0x7f) continue;
        dst[j++] = (char)c;
    }
    dst[j] = '\0';
}

static void np_copy_clean(char *dst, size_t dst_sz, const cJSON *obj, const char *key) {
    const char *s = cJSON_GetStringValue(cJSON_GetObjectItemCaseSensitive(obj, key));
    np_copy_clean_str(dst, dst_sz, s);
}

static cJSON *np_entry_to_json(const hub_now_playing_t *e) {
    cJSON *o = cJSON_CreateObject();
    if (!o) return NULL;
    cJSON_AddStringToObject(o, "state", np_state_name(e->state));
    cJSON_AddNumberToObject(o, "state_code", e->state);
    cJSON_AddStringToObject(o, "reporter", e->reporter);
    cJSON_AddStringToObject(o, "device_id", e->device_id);
    cJSON_AddStringToObject(o, "device", e->device_id);
    cJSON_AddStringToObject(o, "device_name", e->device_name);
    cJSON_AddStringToObject(o, "title", e->title);
    cJSON_AddStringToObject(o, "artist", e->artist);
    cJSON_AddStringToObject(o, "album", e->album);
    cJSON_AddStringToObject(o, "app", e->app);
    cJSON_AddNumberToObject(o, "elapsed_s", e->elapsed_s);
    cJSON_AddNumberToObject(o, "duration_s", e->duration_s);
    cJSON_AddNumberToObject(o, "updated_ts", (double)e->updated_ts);
    return o;
}

static int np_state_priority(int st) {
    if (st == RF_NP_PLAYING) return 3;
    if (st == RF_NP_LOADING) return 2;
    if (st == RF_NP_PAUSED)  return 1;
    return 0;
}

/* Resolves which device's media should be shown for the currently running activity.
 * Returns 1 if an active entry was found (copied to *out), 0 if stopped/none. */
static int np_resolve_active_locked(hub_now_playing_t *out) {
    memset(out, 0, sizeof(*out));
    orch_status_t ost;
    orch_get_status(&ost);
    const char *act_id = (ost.state == ORCH_STATE_STARTING || ost.state == ORCH_STATE_RUNNING) ? ost.target : ost.activity;
    if (!act_id || !act_id[0] || strcmp(act_id, ORCH_POWEROFF_ID) == 0 || ost.state == ORCH_STATE_IDLE) {
        return 0;
    }

    char act_devs[MAX_IR_DEVICES][32];
    int act_dev_n = 0;
    cfg_snap_t *as = NULL;
    const cJSON *aroot = config_store_activities_acquire(&as);
    const cJSON *a = NULL;
    cJSON_ArrayForEach(a, cJSON_GetObjectItemCaseSensitive(aroot, "activities")) {
        char aid[32];
        np_id_text(cJSON_GetObjectItemCaseSensitive(a, "id"), aid, sizeof(aid));
        if (strcmp(aid, act_id) != 0) continue;
        const cJSON *d = NULL;
        cJSON_ArrayForEach(d, cJSON_GetObjectItemCaseSensitive(a, "deviceIds")) {
            if (act_dev_n >= MAX_IR_DEVICES) break;
            np_id_text(d, act_devs[act_dev_n], sizeof(act_devs[0]));
            if (act_devs[act_dev_n][0]) act_dev_n++;
        }
        break;
    }
    config_store_release(&as);

    int best = -1, best_pri = 0;
    long long best_ms = -1;
    for (int i = 0; i < NP_MAX_DEVS; i++) {
        if (!s_np_devs[i].used || s_np_devs[i].state == RF_NP_STOPPED) continue;
        int in_act = 0;
        for (int k = 0; k < act_dev_n; k++) {
            if (strcmp(s_np_devs[i].device_id, act_devs[k]) == 0) { in_act = 1; break; }
        }
        if (!in_act) continue;
        int pri = np_state_priority(s_np_devs[i].state);
        if (pri > best_pri || (pri == best_pri && s_np_devs[i].updated_mono_ms > best_ms)) {
            best = i; best_pri = pri; best_ms = s_np_devs[i].updated_mono_ms;
        }
    }
    if (best < 0) return 0;
    *out = s_np_devs[best];
    return 1;
}

static cJSON *np_snapshot_locked(const char *filter_dev) {
    hub_now_playing_t active;
    (void)np_resolve_active_locked(&active);
    cJSON *o = np_entry_to_json(&active);
    if (!o) return NULL;
    cJSON *arr = cJSON_AddArrayToObject(o, "devices");
    if (arr) {
        for (int i = 0; i < NP_MAX_DEVS; i++) {
            if (!s_np_devs[i].used) continue;
            if (filter_dev && filter_dev[0] && strcmp(s_np_devs[i].device_id, filter_dev) != 0) continue;
            cJSON *item = np_entry_to_json(&s_np_devs[i]);
            if (item) cJSON_AddItemToArray(arr, item);
        }
    }
    return o;
}

static void *np_rf_post_worker(void *arg) {
    char *body = (char *)arg;
    if (!body) return NULL;
    int fd = socket(AF_INET, SOCK_STREAM, 0);
    if (fd >= 0) {
        struct timeval tv = { 1, 0 };
        setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &tv, sizeof(tv));
        setsockopt(fd, SOL_SOCKET, SO_SNDTIMEO, &tv, sizeof(tv));
        struct sockaddr_in sin;
        memset(&sin, 0, sizeof(sin));
        sin.sin_family = AF_INET;
        sin.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
        sin.sin_port = htons(8092);
        if (connect(fd, (struct sockaddr *)&sin, sizeof(sin)) == 0) {
            char hdr[256];
            int blen = (int)strlen(body);
            int hl = snprintf(hdr, sizeof(hdr),
                "POST /api/rf/now-playing HTTP/1.1\r\nHost: 127.0.0.1:8092\r\n"
                "Content-Type: application/json\r\nContent-Length: %d\r\nConnection: close\r\n\r\n",
                blen);
            if (hl > 0) {
                (void)send(fd, hdr, (size_t)hl, MSG_NOSIGNAL);
                (void)send(fd, body, (size_t)blen, MSG_NOSIGNAL);
            }
        }
        close(fd);
    }
    free(body);
    return NULL;
}

static void np_dispatch_update_locked(const hub_now_playing_t *active, int force_full) {
    int same_meta = s_np_has_sent &&
        s_np_last_sent.state == active->state &&
        strcmp(s_np_last_sent.device_id, active->device_id) == 0 &&
        strcmp(s_np_last_sent.title, active->title) == 0 &&
        strcmp(s_np_last_sent.artist, active->artist) == 0 &&
        strcmp(s_np_last_sent.app, active->app) == 0;
    int time_only = (!force_full && same_meta && active->state != RF_NP_STOPPED &&
                     (s_np_last_sent.elapsed_s != active->elapsed_s || s_np_last_sent.duration_s != active->duration_s));
    int rf_changed = force_full || !same_meta || time_only;

    s_np_last_sent = *active;
    s_np_has_sent = 1;

    cJSON *ev = np_snapshot_locked(NULL);
    char *rf_body = NULL;
    if (rf_changed) {
        cJSON *ro = np_entry_to_json(active);
        if (ro) {
            if (time_only) cJSON_AddBoolToObject(ro, "time_only", 1);
            rf_body = cJSON_PrintUnformatted(ro);
            cJSON_Delete(ro);
        }
    }

    if (ev) hub_events_emit(HUB_EV_NOW_PLAYING, ev);
    if (rf_body) {
        pthread_t th;
        pthread_attr_t attr;
        pthread_attr_init(&attr);
        pthread_attr_setdetachstate(&attr, PTHREAD_CREATE_DETACHED);
        pthread_attr_setstacksize(&attr, 64 * 1024);
        if (pthread_create(&th, &attr, np_rf_post_worker, rf_body) != 0) free(rf_body);
        pthread_attr_destroy(&attr);
    }
}

/* Resolves raw device_id / host hint against devices.json and checks plugin ownership. */
static int np_resolve_device(const char *reporter, const char *raw_id, const char *raw_host,
                             int is_plugin, char out_id[32], char out_name[64]) {
    out_id[0] = '\0';
    out_name[0] = '\0';
    cfg_snap_t *ds = NULL;
    const cJSON *droot = config_store_devices_acquire(&ds);
    const cJSON *devs = cJSON_GetObjectItemCaseSensitive(droot, "devices");

    int found = 0;
    const cJSON *solo = NULL;
    int owned_count = 0;
    const cJSON *d = NULL;
    cJSON_ArrayForEach(d, devs) {
        char did[32], pid[64] = "";
        np_id_text(cJSON_GetObjectItemCaseSensitive(d, "id"), did, sizeof(did));
        int owns = plugin_mgr_device_plugin_id(d, pid, sizeof(pid)) && reporter && strcmp(pid, reporter) == 0;
        if (owns) { owned_count++; solo = d; }

        /* 1. Exact device_id match */
        if (raw_id && raw_id[0] && strcmp(did, raw_id) == 0) {
            if (is_plugin && !owns) { found = -1; break; }
            snprintf(out_id, 32, "%s", did);
            np_copy_clean(out_name, 64, d, "name");
            found = 1;
            break;
        }
        /* 2. Host / IP match for plugin devices */
        const char *hint = (raw_host && raw_host[0]) ? raw_host : raw_id;
        if (hint && hint[0] && (!is_plugin || owns)) {
            const cJSON *cfg = cJSON_GetObjectItemCaseSensitive(d, "config");
            const char *h1 = cJSON_GetStringValue(cJSON_GetObjectItemCaseSensitive(cfg ? cfg : d, "host"));
            const char *h2 = cJSON_GetStringValue(cJSON_GetObjectItemCaseSensitive(cfg ? cfg : d, "ip_address"));
            if ((h1 && strcmp(h1, hint) == 0) || (h2 && strcmp(h2, hint) == 0)) {
                snprintf(out_id, 32, "%s", did);
                np_copy_clean(out_name, 64, d, "name");
                found = 1;
                break;
            }
        }
    }
    /* 3. If plugin sent no device hint and owns exactly one device, bind to it */
    if (found == 0 && is_plugin && owned_count == 1 && solo) {
        np_id_text(cJSON_GetObjectItemCaseSensitive(solo, "id"), out_id, 32);
        np_copy_clean(out_name, 64, solo, "name");
        found = 1;
    }
    config_store_release(&ds);
    return found;
}

int plugin_ipc_set_now_playing(const char *reporter, const cJSON *np_obj, int is_plugin) {
    if (!np_obj || !cJSON_IsObject(np_obj)) return -1;
    char raw_id[64] = "", raw_host[64] = "";
    np_id_text(cJSON_GetObjectItemCaseSensitive(np_obj, "device_id"), raw_id, sizeof(raw_id));
    if (!raw_id[0]) np_copy_clean(raw_id, sizeof(raw_id), np_obj, "device");
    np_copy_clean(raw_host, sizeof(raw_host), np_obj, "host");

    char dev_id[32] = "", dev_name[64] = "";
    int rc = np_resolve_device(reporter, raw_id, raw_host, is_plugin, dev_id, dev_name);
    if (rc < 0) {
        printf("[!] Plugin '%s' media report rejected: device '%s' belongs to another plugin\n",
               reporter ? reporter : "?", raw_id);
        return -1;
    }
    if (rc == 0) {
        if (is_plugin) return -1;
        /* Allow non-plugin API tests with an explicit device_id */
        snprintf(dev_id, sizeof(dev_id), "%s", raw_id[0] ? raw_id : "api");
        snprintf(dev_name, sizeof(dev_name), "%s", dev_id);
    }

    hub_now_playing_t next;
    memset(&next, 0, sizeof(next));
    next.used = 1;
    next.state = parse_np_state(cJSON_GetObjectItemCaseSensitive(np_obj, "state"));
    snprintf(next.device_id, sizeof(next.device_id), "%s", dev_id);
    snprintf(next.device_name, sizeof(next.device_name), "%s", dev_name);
    snprintf(next.reporter, sizeof(next.reporter), "%s", reporter ? reporter : "api");
    if (next.state != RF_NP_STOPPED) {
        np_copy_clean(next.title, sizeof(next.title), np_obj, "title");
        np_copy_clean(next.artist, sizeof(next.artist), np_obj, "artist");
        if (!next.artist[0]) np_copy_clean(next.artist, sizeof(next.artist), np_obj, "subtitle");
        np_copy_clean(next.album, sizeof(next.album), np_obj, "album");
        np_copy_clean(next.app, sizeof(next.app), np_obj, "app");
        const cJSON *je = cJSON_GetObjectItemCaseSensitive(np_obj, "elapsed_s");
        const cJSON *jd = cJSON_GetObjectItemCaseSensitive(np_obj, "duration_s");
        if (cJSON_IsNumber(je) && je->valuedouble > 0) next.elapsed_s = (uint32_t)je->valuedouble;
        if (cJSON_IsNumber(jd) && jd->valuedouble > 0) next.duration_s = (uint32_t)jd->valuedouble;
    }
    next.updated_mono_ms = mono_ms();
    next.updated_ts = time(NULL);

    pthread_mutex_lock(&s_np_lock);
    int slot = -1, free_slot = -1;
    for (int i = 0; i < NP_MAX_DEVS; i++) {
        if (s_np_devs[i].used && strcmp(s_np_devs[i].device_id, dev_id) == 0) { slot = i; break; }
        if (!s_np_devs[i].used && free_slot < 0) free_slot = i;
    }
    if (slot < 0) slot = free_slot;
    if (slot >= 0) {
        if (next.state == RF_NP_STOPPED) memset(&s_np_devs[slot], 0, sizeof(s_np_devs[slot]));
        else s_np_devs[slot] = next;
    }
    hub_now_playing_t active;
    (void)np_resolve_active_locked(&active);
    np_dispatch_update_locked(&active, 0);
    pthread_mutex_unlock(&s_np_lock);
    return 0;
}

void plugin_ipc_clear_plugin_now_playing(const char *plugin_id) {
    if (!plugin_id || !plugin_id[0]) return;
    pthread_mutex_lock(&s_np_lock);
    int cleared = 0;
    for (int i = 0; i < NP_MAX_DEVS; i++) {
        if (s_np_devs[i].used && strcmp(s_np_devs[i].reporter, plugin_id) == 0) {
            memset(&s_np_devs[i], 0, sizeof(s_np_devs[i]));
            cleared = 1;
        }
    }
    if (cleared) {
        hub_now_playing_t active;
        (void)np_resolve_active_locked(&active);
        np_dispatch_update_locked(&active, 0);
    }
    pthread_mutex_unlock(&s_np_lock);
}

void plugin_ipc_on_activity_change(void) {
    pthread_mutex_lock(&s_np_lock);
    hub_now_playing_t active;
    (void)np_resolve_active_locked(&active);
    np_dispatch_update_locked(&active, 1);
    pthread_mutex_unlock(&s_np_lock);
}

cJSON *plugin_ipc_get_now_playing(const char *device_id) {
    pthread_mutex_lock(&s_np_lock);
    cJSON *o = np_snapshot_locked(device_id);
    pthread_mutex_unlock(&s_np_lock);
    return o;
}

static void handle_now_playing_datagram(const cJSON *obj) {
    const char *reporter = cJSON_GetStringValue(cJSON_GetObjectItemCaseSensitive(obj, "reporter"));
    const cJSON *np = cJSON_GetObjectItemCaseSensitive(obj, "now_playing");
    if (!np) np = cJSON_GetObjectItemCaseSensitive(obj, "media");
    if (!reporter || !plugin_mgr_is_safe_id(reporter) || !cJSON_IsObject(np)) return;
    plugin_ipc_set_now_playing(reporter, np, 1);
}

static void mqtt_warn_throttled(const char *reporter, const char *why) {
    static struct {
        char id[64];
        long long ms;
    } warned[16];
    long long now = mono_ms();
    int k = 0;
    for (int i = 0; i < 16; i++) {
        if (strcmp(warned[i].id, reporter) == 0) { k = i; break; }
        if (warned[i].ms < warned[k].ms) k = i;
    }
    if (strcmp(warned[k].id, reporter) != 0 || !warned[k].ms || now - warned[k].ms >= 60000) {
        printf("[!] Plugin '%s' mqtt_publish refused: %s\n", reporter, why);
        snprintf(warned[k].id, sizeof(warned[k].id), "%s", reporter);
        warned[k].ms = now ? now : 1;
    }
}

static void handle_mqtt_datagram(const cJSON *obj) {
    const char *reporter = cJSON_GetStringValue(cJSON_GetObjectItemCaseSensitive(obj, "reporter"));
    if (!reporter || !plugin_mgr_is_safe_id(reporter)) return;

    const cJSON *jtop = cJSON_GetObjectItemCaseSensitive(obj, "topic");
    if (!cmd_mqtt_topic_ok(jtop)) {
        mqtt_warn_throttled(reporter, "topic must be 1..255 bytes without control characters or wildcards (+, #)");
        return;
    }
    const cJSON *jpl = cJSON_GetObjectItemCaseSensitive(obj, "payload");
    if (jpl && !cJSON_IsNull(jpl) && !cmd_mqtt_payload_ok(jpl)) {
        mqtt_warn_throttled(reporter, "payload must be a string up to 2048 bytes without control characters");
        return;
    }
    const cJSON *joff = cJSON_GetObjectItemCaseSensitive(obj, "offPayload");
    if (joff && !cJSON_IsNull(joff) && !cmd_mqtt_payload_ok(joff)) {
        mqtt_warn_throttled(reporter, "offPayload must be a string up to 2048 bytes without control characters");
        return;
    }
    int mode = CMD_MQTT_MODE_PUBLISH; /* IPC defaults to single publish */
    const cJSON *jmode = cJSON_GetObjectItemCaseSensitive(obj, "mode");
    if (jmode && !cJSON_IsNull(jmode) && !(cJSON_IsString(jmode) && !jmode->valuestring[0])) {
        int m = cJSON_IsString(jmode) ? cmd_mqtt_mode_from_name(jmode->valuestring) : -1;
        if (m < 0) {
            mqtt_warn_throttled(reporter, "mode must be publish or pulse");
            return;
        }
        mode = m;
    }
    int pulse_ms = 1000;
    const cJSON *jpms = cJSON_GetObjectItemCaseSensitive(obj, "pulseMs");
    if (jpms && !cJSON_IsNull(jpms)) {
        if (!cmd_mqtt_pulse_ok(jpms, &pulse_ms)) {
            mqtt_warn_throttled(reporter, "pulseMs must be an integer between 1 and 60000");
            return;
        }
    }
    int qos = 0;
    const cJSON *jq = cJSON_GetObjectItemCaseSensitive(obj, "qos");
    if (jq && !cJSON_IsNull(jq)) {
        if (!cmd_mqtt_qos_ok(jq, &qos)) {
            mqtt_warn_throttled(reporter, "qos must be 0 or 1");
            return;
        }
    }
    int retain = 0;
    const cJSON *jr = cJSON_GetObjectItemCaseSensitive(obj, "retain");
    if (jr && !cJSON_IsNull(jr)) {
        if (!cJSON_IsBool(jr)) {
            mqtt_warn_throttled(reporter, "retain must be a boolean");
            return;
        }
        retain = cJSON_IsTrue(jr) ? 1 : 0;
    }

    if (!s_mqtt_handler) {
        mqtt_warn_throttled(reporter, "MQTT handler not registered");
        return;
    }

    cmd_mqtt_opts_t opts;
    memset(&opts, 0, sizeof(opts));
    opts.topic = jtop->valuestring;
    opts.payload = (jpl && cJSON_IsString(jpl)) ? jpl->valuestring : NULL;
    opts.off_payload = (joff && cJSON_IsString(joff)) ? joff->valuestring : NULL;
    opts.mode = mode;
    opts.pulse_ms = pulse_ms;
    opts.qos = qos;
    opts.retain = retain;
    opts.expand = 0; /* literal topic/payload from plugin binaries */

    int rc = s_mqtt_handler(reporter, &opts);
    if (rc == -3) {
        mqtt_warn_throttled(reporter, "topic is subscribed by the Hub");
    } else if (rc != 0) {
        mqtt_warn_throttled(reporter, "MQTT broker not connected or disabled");
    }
}

void plugin_ipc_poll(void) {
    if (s_fd < 0) return;

    char buf[PLUGIN_IPC_MAX_DGRAM + 1];
    for (int i = 0; i < PLUGIN_IPC_MAX_POLL_BATCH; i++) {
        ssize_t n = recvfrom(s_fd, buf, PLUGIN_IPC_MAX_DGRAM, 0, NULL, NULL);
        if (n < 0) {
            if (errno == EAGAIN || errno == EWOULDBLOCK || errno == EINTR) break;
            break;
        }
        if (n == 0) continue;
        buf[n] = '\0';

        cJSON *obj = cJSON_ParseWithLength(buf, (size_t)n);
        if (!obj || !cJSON_IsObject(obj)) {
            cJSON_Delete(obj);
            continue;
        }

        const char *action = cJSON_GetStringValue(cJSON_GetObjectItemCaseSensitive(obj, "action"));
        if (action && strcmp(action, "mqtt_publish") == 0) {
            handle_mqtt_datagram(obj);
        } else if (cJSON_GetObjectItemCaseSensitive(obj, "id")) {
            handle_reply_datagram(obj);
        } else if (cJSON_GetObjectItemCaseSensitive(obj, "reporter") &&
                   (cJSON_GetObjectItemCaseSensitive(obj, "now_playing") ||
                    cJSON_GetObjectItemCaseSensitive(obj, "media"))) {
            handle_now_playing_datagram(obj);
        } else if (cJSON_GetObjectItemCaseSensitive(obj, "reporter") &&
                   cJSON_GetObjectItemCaseSensitive(obj, "states")) {
            handle_state_datagram(obj);
        }
        cJSON_Delete(obj);
    }
}

void plugin_ipc_tick(void) {
    while (tell_overdue(PLUGIN_IPC_REPLY_MAX_MS)) {
    }
    long long now = mono_ms();
    pthread_mutex_lock(&s_lock);
    for (int i = 0; i < PLUGIN_IPC_MAX_PENDING; i++) {
        if (s_reqs[i] && s_reqs[i]->used && !s_reqs[i]->done && now - s_reqs[i]->created_ms > PLUGIN_IPC_REQ_TTL_MS) {
            clear_req_slot_locked(&s_reqs[i]);
        }
    }
    pthread_mutex_unlock(&s_lock);

    orch_status_t ost;
    orch_get_status(&ost);
    const char *cur_act = (ost.state == ORCH_STATE_STARTING || ost.state == ORCH_STATE_RUNNING) ? ost.target : ost.activity;
    if (!cur_act || ost.state == ORCH_STATE_IDLE) cur_act = ORCH_POWEROFF_ID;

    pthread_mutex_lock(&s_np_lock);
    int expired = 0;
    for (int i = 0; i < NP_MAX_DEVS; i++) {
        if (s_np_devs[i].used && now - s_np_devs[i].updated_mono_ms > NP_STALE_MS) {
            memset(&s_np_devs[i], 0, sizeof(s_np_devs[i]));
            expired = 1;
        }
    }
    int act_changed = (strcmp(s_np_last_act, cur_act) != 0);
    if (act_changed) snprintf(s_np_last_act, sizeof(s_np_last_act), "%s", cur_act);
    if (expired || act_changed) {
        hub_now_playing_t active;
        (void)np_resolve_active_locked(&active);
        np_dispatch_update_locked(&active, act_changed ? 1 : 0);
    }
    pthread_mutex_unlock(&s_np_lock);
}
