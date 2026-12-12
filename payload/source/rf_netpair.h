#ifndef RF_NETPAIR_H
#define RF_NETPAIR_H

/*
 * The network device pairing session on the remotes (pair_session.c runs it in hub_daemon):
 *  - remotes with a screen that report RF_CAP_NET_PAIR get the state as RF_MSG_PAIR_STATUS and
 *    send their steps as RF_MSG_PAIR_INPUT;
 *  - while the session waits for a code, the number keys of every remote type it (a screenless
 *    remote: OK sends it, Back takes a digit back or cancels); the Hub light shows the stage;
 *  - with no activity running, holding OK for 5 s on a screenless remote searches the network and
 *    pairs the first device found that is not set up yet, then applies the suggested replacements.
 */

#include <stdbool.h>
#include <stdint.h>
#include "rf_proto.h"

#ifdef __cplusplus
extern "C" {
#endif

/* POST /api/rf/pair-state from hub_daemon: the session's state (JSON). Returns 0, -1 bad JSON */
int rf_netpair_set_state(const char *json);
/* A key of a remote, before the key map: returns true when the pairing took it */
bool rf_netpair_key(uint8_t slot, const char *button, const char *action);
/* RF_MSG_PAIR_INPUT from a remote */
void rf_netpair_input(const rf_frame_t *f);

#ifdef __cplusplus
}
#endif

#endif /* RF_NETPAIR_H */
