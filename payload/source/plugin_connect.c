/* Connected while needed: connect and disconnect datagrams to plugins (plugin_connect.h) */
#define _GNU_SOURCE
#include "plugin_connect.h"
#include "plugin_mgr.h"
#include "config_store.h"
#include "orchestrator.h"
#include "hw_action.h"

#include <stdio.h>
#include <string.h>
#include <pthread.h>

#define PC_MAX 16

static pthread_mutex_t s_lock = PTHREAD_MUTEX_INITIALIZER;
static struct { char dev[32]; char plugin[64]; } s_conn[PC_MAX];
static int s_n;

static void id_text(const cJSON *j, char *out, size_t sz) {
    out[0] = '\0';
    if (cJSON_IsString(j)) snprintf(out, sz, "%s", j->valuestring);
    else if (cJSON_IsNumber(j)) snprintf(out, sz, "%d", j->valueint);
}

static int plugin_wants_connect(const char *plugin) {
    cJSON *c = plugin_mgr_get_manifest_item(plugin, "connect");
    int yes = cJSON_IsString(c) && strcmp(c->valuestring, "activity") == 0;
    cJSON_Delete(c);
    return yes;
}

static void send_cmd(const char *plugin, const char *dev_id, const char *cmd) {
    cfg_snap_t *snap = NULL;
    const cJSON *root = config_store_devices_acquire(&snap);
    const cJSON *d = NULL, *dev = NULL;
    cJSON_ArrayForEach(d, cJSON_GetObjectItemCaseSensitive(root, "devices")) {
        char id[32];
        id_text(cJSON_GetObjectItemCaseSensitive(d, "id"), id, sizeof(id));
        if (strcmp(id, dev_id) == 0) dev = d;
    }
    const cJSON *name = dev ? cJSON_GetObjectItemCaseSensitive(dev, "name") : NULL;
    const cJSON *cfg = dev ? cJSON_GetObjectItemCaseSensitive(dev, "config") : NULL;
    printf("[*] Plugin %s: %s device %s\n", plugin, cmd, dev_id);
    hw_plugin_command_send(plugin, dev_id, cJSON_IsString(name) ? name->valuestring : "", cmd,
                           HW_BTN_ACTION_TAP, 0, cfg ? cfg : dev);
    config_store_release(&snap);
}

/* The plugin devices with "connect": "activity" that activity act_id uses (act_id NULL: none) */
static int wanted_devices(const char *act_id, char devs[][32], char plugins[][64], int max) {
    if (!act_id || !act_id[0] || strcmp(act_id, ORCH_POWEROFF_ID) == 0) return 0;
    int n = 0;
    cfg_snap_t *as = NULL, *ds = NULL;
    const cJSON *aroot = config_store_activities_acquire(&as);
    const cJSON *droot = config_store_devices_acquire(&ds);
    const cJSON *a = NULL;
    cJSON_ArrayForEach(a, cJSON_GetObjectItemCaseSensitive(aroot, "activities")) {
        char aid[32];
        id_text(cJSON_GetObjectItemCaseSensitive(a, "id"), aid, sizeof(aid));
        if (strcmp(aid, act_id) != 0) continue;
        const cJSON *u = NULL;
        cJSON_ArrayForEach(u, cJSON_GetObjectItemCaseSensitive(a, "deviceIds")) {
            char uid[32];
            id_text(u, uid, sizeof(uid));
            const cJSON *d = NULL;
            cJSON_ArrayForEach(d, cJSON_GetObjectItemCaseSensitive(droot, "devices")) {
                char did[32], pid[64];
                id_text(cJSON_GetObjectItemCaseSensitive(d, "id"), did, sizeof(did));
                if (strcmp(did, uid) != 0 || !plugin_mgr_device_plugin_id(d, pid, sizeof(pid))) continue;
                if (n < max && plugin_wants_connect(pid)) {
                    snprintf(devs[n], 32, "%s", uid);
                    snprintf(plugins[n], 64, "%s", pid);
                    n++;
                }
            }
        }
    }
    config_store_release(&as);
    config_store_release(&ds);
    return n;
}

static void apply(const char *act_id) {
    char devs[PC_MAX][32], plugins[PC_MAX][64];
    int n = wanted_devices(act_id, devs, plugins, PC_MAX);
    pthread_mutex_lock(&s_lock);
    /* disconnect what is no longer wanted */
    for (int i = 0; i < s_n;) {
        int keep = 0;
        for (int k = 0; k < n; k++) keep |= strcmp(s_conn[i].dev, devs[k]) == 0;
        if (keep) {
            i++;
            continue;
        }
        send_cmd(s_conn[i].plugin, s_conn[i].dev, "disconnect");
        s_conn[i] = s_conn[--s_n];
    }
    for (int k = 0; k < n; k++) {
        int have = 0;
        for (int i = 0; i < s_n; i++) have |= strcmp(s_conn[i].dev, devs[k]) == 0;
        if (have || s_n >= PC_MAX) continue;
        send_cmd(plugins[k], devs[k], "connect");
        snprintf(s_conn[s_n].dev, sizeof(s_conn[s_n].dev), "%s", devs[k]);
        snprintf(s_conn[s_n].plugin, sizeof(s_conn[s_n].plugin), "%s", plugins[k]);
        s_n++;
    }
    pthread_mutex_unlock(&s_lock);
}

void plugin_connect_event_sink(const hub_event_t *ev, void *user) {
    (void)user;
    if (!ev || ev->type != HUB_EV_ACTIVITY_STATE || !ev->payload) return;
    const cJSON *st = cJSON_GetObjectItemCaseSensitive(ev->payload, "stateName");
    const cJSON *act = cJSON_GetObjectItemCaseSensitive(ev->payload, "activity");
    if (!cJSON_IsString(st)) return;
    /* connect as the start begins (the start sequence may already send keys); a stop or another
     * activity disconnects what the new state does not use */
    if (strcmp(st->valuestring, "starting") == 0 || strcmp(st->valuestring, "running") == 0) {
        apply(cJSON_IsString(act) ? act->valuestring : NULL);
    } else if (strcmp(st->valuestring, "idle") == 0) {
        apply(NULL);
    }
}

void plugin_connect_refresh(void) {
    orch_state_t s = orch_get_state();
    if (s == ORCH_STATE_RUNNING || s == ORCH_STATE_STARTING) apply(orch_get_current_activity());
}
