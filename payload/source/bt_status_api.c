/* hub_btstack's status file in the shape the API answers with (state_watch.h). On its own, so that
 * the remote plugin gateway's test can link it: state_watch.c needs Linux's inotify. */
#include "state_watch.h"

#include <errno.h>
#include <signal.h>
#include <sys/types.h>

void bt_status_strip_link(cJSON *bt) {
    /* each host's link_end and link_ms feed the device state (device_state_feed_bt_status), not
     * the API: a failed reconnect every few seconds would otherwise be a bt_status event each */
    cJSON *hh = NULL;
    cJSON_ArrayForEach(hh, cJSON_GetObjectItemCaseSensitive(bt, "hosts")) {
        cJSON_DeleteItemFromObjectCaseSensitive(hh, "link_end");
        cJSON_DeleteItemFromObjectCaseSensitive(hh, "link_ms");
    }
}

void bt_status_normalize(cJSON *bt) {
    if (!bt || !cJSON_IsObject(bt)) return;
    bt_status_strip_link(bt);
    if (!cJSON_GetObjectItem(bt, "ok")) cJSON_AddBoolToObject(bt, "ok", 1);
    if (!cJSON_GetObjectItem(bt, "running")) {
        int running = 1;
        const cJSON *pid = cJSON_GetObjectItem(bt, "pid");
        if (cJSON_IsNumber(pid) && pid->valueint > 0) {
            running = (kill((pid_t)pid->valueint, 0) == 0 || errno == EPERM);
        }
        cJSON_AddBoolToObject(bt, "running", running);
    }
    const cJSON *host = cJSON_GetObjectItem(bt, "host");
    if (!cJSON_GetObjectItem(bt, "connected")) {
        int connected = cJSON_IsTrue(cJSON_GetObjectItem(host, "connected"));
        const cJSON *h = NULL;
        cJSON_ArrayForEach(h, cJSON_GetObjectItem(bt, "hosts")) {
            if (cJSON_IsTrue(cJSON_GetObjectItem(h, "connected"))) connected = 1;
        }
        cJSON_AddBoolToObject(bt, "connected", connected);
    }
    /* A killed stack can leave the last pairing window in its status file.
     * Clients read both the nested and the top-level indicator. */
    if (cJSON_IsFalse(cJSON_GetObjectItem(bt, "running"))) {
        cJSON_DeleteItemFromObject(bt, "state");
        cJSON_AddStringToObject(bt, "state", "stopped");
        cJSON_DeleteItemFromObject(bt, "pairing");
        cJSON_AddBoolToObject(bt, "pairing", 0);
        cJSON *last = cJSON_GetObjectItem(bt, "host");
        if (cJSON_GetObjectItem(last, "pairing")) cJSON_ReplaceItemInObject(last, "pairing", cJSON_CreateFalse());
    }
    if (!cJSON_GetObjectItem(bt, "pairing")) {
        cJSON_AddBoolToObject(bt, "pairing", cJSON_IsTrue(cJSON_GetObjectItem(host, "pairing")));
    }
}
