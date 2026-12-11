#ifndef RF_CONFIG_PUSH_H
#define RF_CONFIG_PUSH_H

#include "rf_state.h"

#ifdef __cplusplus
extern "C" {
#endif

void *config_push_worker(void *arg);
/* A push runs, or the one that ran is about to run again (POST /api/rf/restart waits) */
bool rf_config_push_active(void);
/* A push skipped while a remote update was prepared or sent is started once the update ended
 * without installing (an installed update makes the remote ask for a push itself). Called once a second
 * from the main loop; 1 when it started the push. */
int rf_config_push_retry_skipped(void);
/* The RF_MSG_DEVICE_CMD_META frames of one device for one remote: its layout (from dev_obj and
 * dev_cmds), the group of each item of cmd_list and whether a nav key reaches it. emit gets each
 * 25-byte payload; returns the number of frames. The caller holds g_map_lock (map: the slot's). */
struct cJSON;
int rf_device_meta_frames(struct cJSON *map, uint8_t slot, int dev_index, const char *dev_id,
                          const struct cJSON *dev_obj, const struct cJSON *dev_cmds, const struct cJSON *cmd_list,
                          int from_sbtns, void (*emit)(void *ctx, const uint8_t *payload), void *ctx);

#ifdef __cplusplus
}
#endif

#endif /* RF_CONFIG_PUSH_H */
