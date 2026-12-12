#ifndef PLUGIN_CONNECT_H
#define PLUGIN_CONNECT_H

/*
 * Connected while needed (docs/PLUGINS.md "connect"): a plugin whose manifest says
 * "connect": "activity" gets the datagram command "connect" for each of its devices when an
 * activity that uses the device starts, and "disconnect" when the device is no longer in the
 * running activity (another activity, or Off). A plugin with a slow session setup (the Apple TV's
 * pair-verify) pays it at the activity start instead of at the first key. Like the Bluetooth
 * hosts' connect step, but the plugin keeps its own connection.
 */

#include "orchestrator.h"

#ifdef __cplusplus
extern "C" {
#endif

/* Synchronous transition start and completion, before any start commands. */
void plugin_connect_activity(const char *target, orch_state_t state);
/* Recomputes from the running activity now (after a device was added to it); any thread */
void plugin_connect_refresh(void);

#ifdef __cplusplus
}
#endif

#endif /* PLUGIN_CONNECT_H */
