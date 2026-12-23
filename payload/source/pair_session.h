#ifndef PAIR_SESSION_H
#define PAIR_SESSION_H

/*
 * The pairing session (docs/API.md 12.x, docs/PLUGINS.md "Pairing session"): one guided setup
 * of a network device at a time, shared by every client and remote.
 *
 *   discover -> choose -> pair (PIN, confirm on the device, or none) -> paired ->
 *   finish (create or update the device, replace a device in activities or add it, map keys,
 *   push the remotes) -> done
 *
 * Slow steps (discovery, a pairing step, the finish) run on the session's own thread; the
 * route answers at once with the state and every change goes out as the event "pair_session"
 * (WebSocket, MQTT) and to hub_rf (POST /api/rf/pair-state), which shows it on screen remotes
 * and takes PIN digits from the number keys of screenless ones.
 */

#include "cJSON.h"

#ifdef __cplusplus
extern "C" {
#endif

/* Starts the session thread. port: the daemon's own HTTP port (the finish saves through it) */
int pair_session_init(int http_port);

/* POST /api/pair-session and GET /api/pair-session; returns 1 when the path was handled */
int http_api_pair_session_handle(int client_fd, const char *method, const char *path,
                                 const char *query, const char *body, const char *req);

/* POST /api/pair-session with its body parsed (may be NULL): also the remote plugin gateway's
 * plugin.pair.* services. Returns the HTTP code, *out the state (caller frees). */
int pair_session_request(const cJSON *in, cJSON **out);

/* GET /api/pair-session/devices: the ids of the saved devices that can pair again (caller frees) */
cJSON *pair_session_devices(void);

/* The current state (caller frees) */
cJSON *pair_session_state(void);

/* For the tests and the finish: the activity edits as pure functions on JSON.
 * Replace old_id by new_id in an activity's map entry or steps: every object whose "deviceId" is
 * old_id gets new_id and its command translated by `replaces` (an object, may be NULL), when
 * new_cmds (an array of command names) holds the translated command; otherwise it stays and its
 * key (or command) is added to kept (an array, may be NULL). Returns the number changed. */
int pair_replace_device_refs(cJSON *node, const char *old_id, const char *new_id, const cJSON *replaces,
                             const cJSON *new_cmds, cJSON *kept);
/* Adds the plugin's remote_keys to an activity's map entry (an object): keys it lacks from
 * "all", and with screen set the "touchpad" keys and the "screen" buttons. Returns the count. */
int pair_add_remote_keys(cJSON *act_map, const cJSON *remote_keys, const char *dev_id, const cJSON *dev_cmds,
                         int screen);
/* Whether a device (devices.json entry) matches one of the manifest's replaces_match rules */
int pair_device_matches(const cJSON *dev, const cJSON *rules);

#ifdef __cplusplus
}
#endif

#endif /* PAIR_SESSION_H */
