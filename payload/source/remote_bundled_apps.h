/* The apps that come with the firmware. remote_ui carries their files and installs them
 * (remote_plugin.c remote_plugin_bundled_install); the Hub grants each the permissions listed
 * here without an install through the Hub (remote_plugin_gateway.c). The permissions match the
 * app's manifest.json (tests/test_bundled_apps.py). */
#ifndef REMOTE_BUNDLED_APPS_H
#define REMOTE_BUNDLED_APPS_H

#include <string.h>

typedef struct {
    const char *id;
    const char *permissions[3]; /* NULL-terminated */
} remote_bundled_app_t;

static const remote_bundled_app_t REMOTE_BUNDLED_APPS[] = {
    { "net-pair", { "plugin.pair", NULL } },
    { "bt-pair", { "bt.pair", "devices.read", NULL } },
};

static inline const remote_bundled_app_t *remote_bundled_app(const char *id) {
    for (size_t i = 0; id && i < sizeof(REMOTE_BUNDLED_APPS) / sizeof(REMOTE_BUNDLED_APPS[0]); i++)
        if (strcmp(REMOTE_BUNDLED_APPS[i].id, id) == 0) return &REMOTE_BUNDLED_APPS[i];
    return NULL;
}

#endif
