/*
 * hci_transport_linux.h - BTstack Linux HCI transport interface
 */

#ifndef HCI_TRANSPORT_LINUX_H
#define HCI_TRANSPORT_LINUX_H

#include "hci_transport.h"

#if defined __cplusplus
extern "C" {
#endif

const hci_transport_t * hci_transport_linux_instance(void);
/* The controller's Command Complete reports the opcode and status, not the
 * scan mask. Remember the actual write, which may lag the GAP request. */
extern uint8_t hci_linux_scan_mask;
void log_msg(const char *msg);
void hub_bt_log_debug(const char *msg);
bool is_debug_log_enabled(void);

#if defined __cplusplus
}
#endif

#endif /* HCI_TRANSPORT_LINUX_H */
