#ifndef HARMONY_PLUGIN_MIGRATION_H
#define HARMONY_PLUGIN_MIGRATION_H

/* Switch a plugin and its device settings without a second persistent copy of
 * settings. A write of devices.json is already atomic. Its SHA-256 selects the
 * matching package if power is lost between the two directory renames and that
 * write. The receipt contains no setting values and lives outside the package. */
#include "plugin_config.h"
#include "config_store.h"
#include "atomic_file.h"
#include "sha256.h"
#include "http_util.h"

#define PM_DEVICES HARMONY_PLUGIN_ROOT "/config/devices.json"

struct plugin_edit {
    cfg_snap_t *snapshot;
    const cJSON *previous; /* pinned by snapshot through commit or rollback */
    cJSON *tree;
    char receipt[256];
    char digests[2][65]; /* previous and intended bytes, including string terminators */
    char restore[65]; /* canonical bytes the store will write on rollback */
    size_t bytes;
    int locked, pending, reverting, absent;
};

static void pm_path(char out[256], const char *id) {
    snprintf(out, 256, "%s/.%s.txn", HARMONY_PLUGINS_DIR, id);
}

static int pm_pending(const char *id) {
    char path[256];
    struct stat st;
    pm_path(path, id);
    return !lstat(path, &st) || errno != ENOENT;
}

static int pm_fail(char *err, size_t cap, const char *why) {
    if (err) snprintf(err, cap, "%s", why);
    return -1;
}

/* Printing a large inventory can allocate. Do it once per version, before
 * stopping the old instance, and retain only the digests and larger length. */
static int pm_measure(const cJSON *tree, char digest[65], size_t *largest, char *err, size_t cap) {
    char *text = cJSON_Print(tree);
    if (!text) return pm_fail(err, cap, "Not enough memory to prepare the plugin settings");
    size_t len = strlen(text);
    sha256_hex((const uint8_t *)text, len, digest);
    free(text);
    if (len >= CONFIG_FILE_MAX_BYTES)
        return pm_fail(err, cap, "Updating or restoring devices would exceed the Hub configuration limit");
    if (len > *largest) *largest = len;
    return 0;
}

/* Inspect a retained immutable version. Do not hold a configuration lock over
 * slow flash staging, network I/O or waiting for plugin processes to stop. */
static int pm_plan(struct plugin_edit *e, const char *id, const cJSON *m, const cJSON *rules,
                   int fresh, char *err, size_t cap) {
    const cJSON *current = config_store_devices_acquire(&e->snapshot);
    e->previous = current;
    const cJSON *devices = cJSON_GetObjectItemCaseSensitive(current, "devices"), *dev;
    if (!current || !e->snapshot || !cJSON_IsArray(devices) || !pc_once(current, "devices"))
        return pm_fail(err, cap, "Could not read devices for the plugin update");
    int found = 0;
    cJSON_ArrayForEach(dev, devices) {
        char primary[64];
        const cJSON *plugins = cJSON_GetObjectItemCaseSensitive(dev, "plugins");
        if ((plugin_mgr_device_plugin_id(dev, primary, sizeof(primary)) && !strcmp(primary, id)) ||
            cJSON_GetObjectItemCaseSensitive(plugins, id)) { found = 1; break; }
    }
    if (found && fresh)
        return pm_fail(err, cap, "Saved devices have no installed plugin schema. Restore their matching plugin version first.");
    if (!rules && !fresh) return 0;

    /* A stale or unreadable file can look like an empty inventory. Never
     * advance the schema on that assumption. A genuinely empty Hub may not
     * have written its first devices.json yet. */
    struct stat st;
    if (!devices->child && lstat(PM_DEVICES, &st) && errno == ENOENT) {
        e->absent = 1;
        return 0;
    }

    size_t n = 0;
    char *data = read_file_text_alloc(PM_DEVICES, CONFIG_FILE_MAX_BYTES - 1, &n);
    if (!data || !n) {
        free(data);
        return pm_fail(err, cap, "Cannot verify the saved devices for this update");
    }
    sha256_hex((const uint8_t *)data, n, e->digests[0]);
    e->tree = cJSON_ParseWithLengthOpts(data, n + 1, NULL, 1);
    free(data);
    /* With no devices to change, compare just the inventory. Older files
     * can lack the in-memory commandPorts default. Never rewrite them merely
     * to advance a plugin. Any actual edit requires the whole tree to agree. */
    const cJSON *saved = cJSON_GetObjectItemCaseSensitive(e->tree, "devices");
    if (!e->tree || !pc_once(e->tree, "devices") ||
        !(found ? cJSON_Compare(e->tree, current, 1) : cJSON_Compare(saved, devices, 1)))
        return pm_fail(err, cap, "Saved devices differ from the Hub inventory. Refresh before updating.");
    int changed = found ? pc_apply(e->tree, id, rules, m) : 0;
    if (changed < 0) return pm_fail(err, cap, "Conflicting or invalid plugin settings. Review the affected devices before updating.");
    if (!changed) {
        cJSON_Delete(e->tree);
        e->tree = NULL;
        return 0;
    }
    if (pm_measure(e->tree, e->digests[1], &e->bytes, err, cap) ||
        pm_measure(e->previous, e->restore, &e->bytes, err, cap)) return -1;
    e->bytes += sizeof(e->digests);
    pm_path(e->receipt, id);
    return 0;
}

/* The caller holds the per-plugin lock. Check both the retained snapshot
 * and on-disk bytes again after staging, even for a plan with zero matches. */
static int pm_begin(struct plugin_edit *e, char *err, size_t cap) {
    if (!e->snapshot) return 0;
    if (config_store_lock_for_write()) return pm_fail(err, cap, "The Hub is applying a catalog. Try again later.");
    e->locked = 1;
    cfg_snap_t *latest = NULL;
    config_store_devices_acquire(&latest);
    int same = latest == e->snapshot;
    config_store_release(&latest);
    if (!same) return pm_fail(err, cap, "Devices changed during this update. Refresh before retrying.");
    if (e->absent) {
        struct stat st;
        if (!lstat(PM_DEVICES, &st) || errno != ENOENT)
            return pm_fail(err, cap, "Saved devices changed during this update. Refresh before retrying.");
    }
    if (!e->digests[0][0]) return 0;
    char hex[65];
    if (file_sha256_hex(PM_DEVICES, hex) || strcmp(hex, e->digests[0]))
        return pm_fail(err, cap, "Saved devices changed during this update. Refresh before retrying.");
    if (!e->tree) return 0;
    if (atomic_file_write(e->receipt, e->digests, sizeof(e->digests)))
        return pm_fail(err, cap, "Could not prepare plugin recovery on flash");
    e->pending = 1;
    return 0;
}

/* Never let a second normalization, allocation failure or concurrent writer
 * silently change something outside the planned corrections. */
static int pm_validate(const char *out, size_t len, void *ctx) {
    struct plugin_edit *e = ctx;
    char hex[65];
    sha256_hex((const uint8_t *)out, len, hex);
    return strcmp(hex, e->digests[!e->reverting]) || file_sha256_hex(PM_DEVICES, hex) ||
           strcmp(hex, e->digests[e->reverting]) || plugin_space(len, NULL, 0);
}

/* The previous file may have been imported in a different layout. Restore
 * the pinned tree through the same store. Before that write, record the exact
 * bytes the store should produce and retire the failed version as a recovery
 * choice. A cut during rollback must not discard the old package on reboot. */
static int pm_revert(struct plugin_edit *e) {
    char rollback[2][65] = {{0}};
    memcpy(rollback[0], e->restore, sizeof(e->restore));
    if (atomic_file_write(e->receipt, rollback, sizeof(rollback))) return -1;
    memcpy(e->digests[0], rollback[0], sizeof(rollback[0]));
    cJSON *old = cJSON_Duplicate(e->previous, 1);
    if (!old) return -1;
    e->reverting = 1;
    if (!config_store_save_devices_checked(old, pm_validate, e)) return 0;
    cJSON_Delete(old);
    return -1;
}

static int pm_clear(struct plugin_edit *e) {
    if (!e->pending) return 0;
    if (unlink(e->receipt)) return -1;
    atomic_file_sync_dir(e->receipt);
    e->pending = 0;
    return 0;
}

static void pm_finish(struct plugin_edit *e) {
    if (e->locked) config_store_unlock();
    config_store_release(&e->snapshot);
    cJSON_Delete(e->tree);
}

/* Return -1 on an unrecognized state. Keep both trees and prevent activation
 * instead of guessing which version is safe to run with these settings. */
static int pm_recover(const char *id, const char *dest, const char *nw, const char *old) {
    if (!pm_pending(id)) return 0;
    struct plugin_edit e = {0};
    pm_path(e.receipt, id);
    struct stat st;
    if (lstat(e.receipt, &st) || !S_ISREG(st.st_mode) || st.st_size != sizeof(e.digests)) return -1;
    FILE *f = fopen(e.receipt, "rb");
    if (!f) return -1;
    int ok = fread(e.digests, sizeof(e.digests), 1, f) == 1;
    fclose(f);
    char hex[65];
    if (!ok || file_sha256_hex(PM_DEVICES, hex)) return -1;
    if (!memcmp(hex, e.digests[0], sizeof(hex))) {
        if (!lstat(old, &st)) {
            if (!S_ISDIR(st.st_mode)) return -1;
            if (!lstat(dest, &st)) {
                if (!S_ISDIR(st.st_mode) || !lstat(nw, &st) || errno != ENOENT || rename(dest, nw)) return -1;
            } else if (errno != ENOENT) return -1;
            if (rename(old, dest)) return -1;
            atomic_file_sync_dir(dest);
        } else if (errno != ENOENT) return -1;
    } else if (memcmp(hex, e.digests[1], sizeof(hex))) return -1;
    if (lstat(dest, &st) || !S_ISDIR(st.st_mode)) return -1;
    e.pending = 1;
    return pm_clear(&e);
}

#endif
