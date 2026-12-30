#ifndef HTTP_API_PLUGINS_H
#define HTTP_API_PLUGINS_H

#ifdef __cplusplus
extern "C" {
#endif

int http_api_plugins_handle(int client_fd, const char *method, const char *path,
                            const char *query, const char *body, const char *req);

#include "cJSON.h"
/* Whether a pairing request names a safe plugin id, a host when the plugin's pairing needs one,
 * and a port 0 to 65535 (0: the plugin's own) */
int plugin_pair_args_ok(const char *id, const char *act, const char *host, int port);
/* One pairing step (act "start", "pin" or "status"); blocks up to 15 s. The plugin's status with
 * its config filtered to the manifest's config_fields; "ok" false on a failure. Caller frees. */
cJSON *plugin_pair_step(const char *id, const char *act, const char *host, int port, const char *pin);

/* 1 when this is a GET of a plugin's setup page with a ticket from POST /api/plugins/:id/setup-page
 * that still holds: the request is let in without a sign-in. The ticket is used up. */
int http_api_plugins_take_page_ticket(const char *method, const char *path, const char *query);

#ifdef __cplusplus
}
#endif

#endif /* HTTP_API_PLUGINS_H */
