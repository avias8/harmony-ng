/* Compiled only into test_plugin_mgr. Model a small flash partition without
 * relying on physical media, disk pressure, privileges or a live Hub. */
#include <sys/statvfs.h>
#include <sys/vfs.h>
#include <linux/magic.h>
#include <errno.h>

#define UPDATE_ID "test-projector"
#define UPDATE_DIR ROOT "/plugins/" UPDATE_ID
#define UPDATE_NEW ROOT "/plugins/." UPDATE_ID ".new"
#define UPDATE_OLD ROOT "/plugins/." UPDATE_ID ".old"
#define UPDATE_DATA ROOT "/plugin-data/" UPDATE_ID
#define UPDATE_TGZ ROOT "/test_projector_update.tar.gz"
#define UPDATE_RESERVE (256 * 1024)

static long test_flash = -1;
static int fail_links, fail_switch, fail_restore, die_at;
static int jffs_cost_divisor, window_checks;
static off_t max_staged;

int __real_statfs(const char *, struct statfs *);
int __wrap_statfs(const char *path, struct statfs *fs) {
    if (test_flash < 0 || strcmp(path, ROOT "/plugins")) return __real_statfs(path, fs);
    memset(fs, 0, sizeof(*fs));
    if (jffs_cost_divisor) fs->f_type = JFFS2_SUPER_MAGIC;
    return 0;
}
int __real_statvfs(const char *, struct statvfs *);
int __real_link(const char *, const char *);
int __real_rename(const char *, const char *);
int __wrap_statvfs(const char *path, struct statvfs *v) {
    if (test_flash < 0 || strcmp(path, ROOT "/plugins")) return __real_statvfs(path, v);
    memset(v, 0, sizeof(*v));
    v->f_frsize = 1;
    v->f_bavail = test_flash;
    struct stat st;
    if (jffs_cost_divisor && !stat(UPDATE_NEW "/bin/asset", &st)) {
        unsigned long written = st.st_size / jffs_cost_divisor;
        v->f_bavail = written < test_flash ? test_flash - written : 0;
        if (st.st_size > max_staged) max_staged = st.st_size;
        window_checks++;
    }
    v->f_blocks = 5 * 1024 * 1024;
    return 0;
}
int __wrap_link(const char *a, const char *b) {
    if (fail_links) { errno = EOPNOTSUPP; return -1; }
    return __real_link(a, b);
}
int __wrap_rename(const char *a, const char *b) {
    if ((die_at == 3 && !strcmp(a, UPDATE_DIR) && !strcmp(b, UPDATE_OLD)) ||
        (die_at == 4 && !strcmp(a, UPDATE_NEW) && !strcmp(b, UPDATE_DIR))) _exit(70 + die_at);
    if ((fail_switch && !strcmp(a, UPDATE_NEW)) || (fail_restore && !strcmp(a, UPDATE_OLD))) {
        errno = EIO;
        return -1;
    }
    return __real_rename(a, b);
}

static void check_installed_version(const char *version) {
    cJSON *v = plugin_mgr_get_manifest_item(UPDATE_ID, "version");
    assert(v && !strcmp(cJSON_GetStringValue(v), version));
    cJSON_Delete(v);
    assert(access(UPDATE_DATA "/fixture-state", R_OK) == 0);
}

static void pack_projector(const char *version, int changed) {
    make_src(UPDATE_ID, version, "exec sleep 300");
    FILE *f = fopen(SRC "/bin/asset", "wb");
    assert(f);
    for (int i = 0; i < 600 * 1024; ++i) fputc(i == 600 * 1024 - 1 ? changed : i % 256, f);
    assert(!fclose(f));
    /* Reserved metadata is not package content. */
    write_file(SRC "/disabled", "not a Hub preference", 0);
    write_file(SRC "/.source.json", "{}", 0);
    sh("tar -czf " UPDATE_TGZ " -C " SRC " manifest.json bin disabled .source.json");
}

static void check_storage_case(int jffs) {
    jffs_cost_divisor = jffs;
    cJSON *obj = plugin_mgr_get_storage_json();
    assert(obj && cJSON_IsTrue(cJSON_GetObjectItemCaseSensitive(obj, "reuse_unchanged")));
    assert(cJSON_GetNumberValue(cJSON_GetObjectItemCaseSensitive(obj, "reserve_bytes")) == UPDATE_RESERVE);
    assert(cJSON_GetNumberValue(cJSON_GetObjectItemCaseSensitive(obj, "free_bytes")) == test_flash);
    cJSON *window = cJSON_GetObjectItemCaseSensitive(obj, "update_window_bytes");
    if (jffs) assert(cJSON_GetNumberValue(window) == 64 * 1024);
    else assert(!window);
    cJSON_Delete(obj);
    jffs_cost_divisor = 0;
}

static void test_space_updates(void) {
    char err[256];
    struct stat before, after;
    test_flash = UPDATE_RESERVE;
    check_storage_case(0);
    check_storage_case(1);
    pack_projector("1", 0);
    test_flash = UPDATE_RESERVE + 4096;
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    assert(strstr(err, "flash") && access(UPDATE_DIR, F_OK));
    test_flash = -1;
    assert(!plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)));
    assert(!stat(UPDATE_DIR "/bin/asset", &before));
    assert(access(UPDATE_DIR "/disabled", F_OK) && access(UPDATE_DIR "/.source.json", F_OK));
    write_file(UPDATE_DATA "/fixture-state", "synthetic", 0);
    int pid = installed_field(UPDATE_ID, "pid");
    assert(pid > 1);

    /* Same length but one different byte. No credit and no stop. */
    test_flash = UPDATE_RESERVE + 4096;
    pack_projector("2", 1);
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    assert(strstr(err, "flash") && installed_field(UPDATE_ID, "pid") == pid);
    check_installed_version("1");
    pack_projector("2", 0);
    /* A pre-existing link makes reuse unsafe even with identical contents. */
    assert(!link(UPDATE_DIR "/bin/asset", ROOT "/alias"));
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    assert(strstr(err, "flash") && installed_field(UPDATE_ID, "pid") == pid);
    assert(!unlink(ROOT "/alias"));
    test_flash = 0;
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    assert(strstr(err, "flash") && installed_field(UPDATE_ID, "pid") == pid);
    assert(access(UPDATE_NEW, F_OK) && access(UPDATE_OLD, F_OK));
    check_installed_version("1");
    test_flash = UPDATE_RESERVE + 4096;
    fail_links = 1;
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    assert(strstr(err, "flash") && installed_field(UPDATE_ID, "pid") == pid);
    fail_links = 0;
    test_flash = UPDATE_RESERVE - 1;
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    assert(strstr(err, "flash") && installed_field(UPDATE_ID, "pid") == pid);
    test_flash = UPDATE_RESERVE + 4096;
    assert(!plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)));
    check_installed_version("2");
    assert(!stat(UPDATE_DIR "/bin/asset", &after) && before.st_ino == after.st_ino && after.st_nlink == 1);
    assert(installed_field(UPDATE_ID, "pid") > 1);
    assert(access(UPDATE_NEW, F_OK) && access(UPDATE_OLD, F_OK));

    /* A failed switch rolls back. A failed rollback must never erase the only copy. */
    pack_projector("3", 0);
    fail_switch = 1;
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    check_installed_version("2");
    assert(installed_field(UPDATE_ID, "pid") > 1);
    fail_restore = 1;
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    assert(access(UPDATE_DIR, F_OK) && !access(UPDATE_OLD, F_OK));
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0 && !access(UPDATE_OLD, F_OK));
    assert(!plugin_mgr_init() && !access(UPDATE_OLD, F_OK));
    fail_switch = fail_restore = 0;
    assert(!plugin_mgr_init());
    check_installed_version("2");
    assert(!plugin_mgr_stop(UPDATE_ID));
    assert(!plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)));
    assert(!plugin_mgr_is_running(UPDATE_ID) && installed_field(UPDATE_ID, "stopped") == 1);
    check_installed_version("3");
    test_flash = -1;
    fail_links = 1;
    assert(!plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)));
    fail_links = 0;
    assert(!stat(UPDATE_DIR "/bin/asset", &after) && before.st_ino != after.st_ino);
    /* A changed monolithic payload. Mock observed free bytes, never a
     * production compression prediction. A full-cost copy stops in flight. */
    test_flash = UPDATE_RESERVE + 384 * 1024;
    pack_projector("4", 1);
    jffs_cost_divisor = 1;
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    assert(strstr(err, "batches") && window_checks >= 6 && max_staged == 384 * 1024);
    check_installed_version("3");
    assert(access(UPDATE_NEW, F_OK) && access(UPDATE_OLD, F_OK));
    jffs_cost_divisor = 2;
    window_checks = 0;
    assert(!plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)));
    check_installed_version("4");
    assert(window_checks >= 10 && max_staged == 600 * 1024);
    assert(!plugin_mgr_is_running(UPDATE_ID));
    jffs_cost_divisor = 0;
    test_flash = -1;
    puts("[+] Simulated JFFS2: 600 KiB changed payload with 384 KiB budget; actual-cost progress and stop.");
    assert(!plugin_mgr_uninstall(UPDATE_ID));
    unlink(UPDATE_TGZ);
    printf("[+] 600 KiB reused with 4 KiB above reserve; full copy fallback, state, stop and rollback checked.\n");
}

#include "../payload/source/config_store.h"
#include "../payload/source/atomic_file.h"

#define SETTINGS ROOT "/config/devices.json"
#define RECEIPT ROOT "/plugins/." UPDATE_ID ".txn"
#define CATALOG RUN "/marketplace_cache.json"

/* The integration harness exercises the real store. This double lets us stop
 * the manager exactly on either side of the same atomic write. */
struct cfg_snap { int held; cJSON *tree; };
static struct cfg_snap saved, concurrent;
static int refuse_lock, config_locked, change_generation, refuse_save, alter_save;
static int saves;

int config_store_lock_for_write(void) {
    assert(!config_locked);
    if (refuse_lock) return -1;
    config_locked = 1;
    return 0;
}

void config_store_unlock(void) { assert(config_locked); config_locked = 0; }

const cJSON *config_store_devices_acquire(cfg_snap_t **snap) {
    struct cfg_snap *s = config_locked && change_generation ? &concurrent : &saved;
    if (!s->held) s->tree = config_store_devices_copy();
    if (!s->tree) return NULL;
    *snap = s;
    s->held++;
    return s->tree;
}

void config_store_release(cfg_snap_t **snap) {
    if (!*snap) return;
    assert((*snap)->held > 0);
    if (!--(*snap)->held) { cJSON_Delete((*snap)->tree); (*snap)->tree = NULL; }
    *snap = NULL;
}

int config_store_save_devices_checked(cJSON *tree, config_store_check_t check, void *ctx) {
    assert(config_locked && check);
    if (alter_save) cJSON_AddBoolToObject(tree, "unrelated", 1);
    char *data = cJSON_Print(tree);
    assert(data);
    int rc = check(data, strlen(data), ctx);
    if (alter_save) assert(rc != 0);
    if (refuse_save) rc = -1;
    if (!rc) {
        if (saves == 1 && die_at == 5) _exit(75);
        if (die_at == 1) _exit(71);
        rc = atomic_file_write_str(SETTINGS, data);
        if (die_at == 2) _exit(72);
        if (saves == 1 && die_at == 6) _exit(76);
    }
    free(data);
    if (!rc) { saves++; cJSON_Delete(tree); }
    return rc;
}

#define OLD_DEVICE "{\"devices\":[{\"id\":7,\"plugin\":\"" UPDATE_ID "\",\"config\":{\"host\":\"demo\"}," \
                   "\"plugins\":{\"" UPDATE_ID "\":{\"host\":\"demo\"},\"other\":{\"host\":\"other\"}}," \
                   "\"learned\":[42]}]}"
#define NEW_DEVICE "{\"devices\":[{\"id\":7,\"plugin\":\"" UPDATE_ID "\",\"config\":{\"address\":\"demo\"}," \
                   "\"plugins\":{\"" UPDATE_ID "\":{\"address\":\"demo\"},\"other\":{\"host\":\"other\"}}," \
                   "\"learned\":[42]}]}"

static void check_devices(const char *expected) {
    cJSON *tree = config_store_devices_copy(), *want = cJSON_Parse(expected);
    assert(want && cJSON_Compare(tree, want, 1));
    cJSON_Delete(tree);
    cJSON_Delete(want);
    assert(!saved.held && !concurrent.held && !config_locked);
}

static void interrupt_update(const char *sha, int when) {
    pid_t p = fork();
    assert(p >= 0);
    if (!p) {
        char err[256];
        if (when >= 5) assert(!plugin_mgr_set_enabled(UPDATE_ID, 1));
        die_at = when;
        plugin_mgr_install_archive(UPDATE_TGZ, sha, err, sizeof(err));
        _exit(1);
    }
    int status;
    assert(waitpid(p, &status, 0) == p && WIFEXITED(status) && WEXITSTATUS(status) == 70 + when);
    assert(!access(RECEIPT, F_OK));
    assert((access(UPDATE_OLD, F_OK) == 0) == (when != 3));
    assert((access(UPDATE_DIR, F_OK) == 0) == (when != 4));
}

static void pack_release(char sha[65]) {
    char cat[512];
    pack(UPDATE_TGZ);
    file_sha(UPDATE_TGZ, sha);
    snprintf(cat, sizeof(cat), "[{\"id\":\"" UPDATE_ID "\",\"version\":\"2\","
             "\"repository\":\"https://example.invalid/catalog.json\",\"download_url\":\"https://example.invalid/v2.tar.gz\","
             "\"sha256\":\"%s\"}]", sha);
    write_file(CATALOG, cat, 0);
}

static void test_config_updates(void) {
    char err[256], sha[65];
    const char *release =
        "{\"id\":\"" UPDATE_ID "\",\"version\":\"2\",\"entrypoint\":\"bin/drv\","
        "\"needs\":[\"config-migrations-v1\"],\"config_schema\":1,"
        "\"device_definition\":{\"config_fields\":[{\"key\":\"address\",\"type\":\"string\"}]},"
        "\"config_migrations\":[{\"from\":0,\"changes\":[{\"key\":\"host\",\"rename_to\":\"address\"}]}]}";
    make_src(UPDATE_ID, "1", "exec sleep 300");
    pack(UPDATE_TGZ);
    assert(!plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)));
    assert(!plugin_mgr_set_enabled(UPDATE_ID, 0));
    write_file(UPDATE_DATA "/fixture-state", "synthetic", 0);
    write_file(SETTINGS, OLD_DEVICE, 0);
    write_file(SRC "/manifest.json", release, 0);
    pack_release(sha);
    /* An untracked install and an unsigned upload cannot silently rewrite a device. */
    assert(plugin_mgr_install_archive(UPDATE_TGZ, sha, err, sizeof(err)) < 0 && strstr(err, "repository"));
    write_file(UPDATE_DIR "/.source.json",
               "{\"dev\":false,\"repository\":\"https://example.invalid/catalog.json\",\"url\":\"https://example.invalid/v1.tar.gz\"}", 0);
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    check_installed_version("1");
    check_devices(OLD_DEVICE);

    int *faults[] = { &refuse_lock, &change_generation, &alter_save, &refuse_save, &fail_switch };
    for (unsigned i = 0; i < sizeof(faults) / sizeof(*faults); i++) {
        *faults[i] = 1;
        assert(plugin_mgr_install_archive(UPDATE_TGZ, sha, err, sizeof(err)) < 0);
        *faults[i] = 0;
        check_devices(OLD_DEVICE);
        check_installed_version("1");
        assert(!saves && access(RECEIPT, F_OK) && access(UPDATE_NEW, F_OK) && access(UPDATE_OLD, F_OK));
    }
    test_flash = UPDATE_RESERVE + strlen(release) + 10;
    assert(plugin_mgr_install_archive(UPDATE_TGZ, sha, err, sizeof(err)) < 0 && strstr(err, "flash"));
    test_flash = -1;
    check_devices(OLD_DEVICE);
    check_installed_version("1");

    /* A rename can shrink devices.json when both keys already have the
     * same value. Budget the larger file needed after a failed launch. */
    const char *before = "{\"devices\":[{\"id\":7,\"plugin\":\"" UPDATE_ID
                         "\",\"config\":{\"host\":\"demo\",\"address\":\"demo\"}}]}";
    cJSON *smaller = cJSON_Parse("{\"devices\":[{\"id\":7,\"plugin\":\"" UPDATE_ID
                                 "\",\"config\":{\"address\":\"demo\"}}]}");
    char *formatted = cJSON_Print(smaller);
    assert(formatted);
    write_file(SETTINGS, before, 0);
    test_flash = UPDATE_RESERVE + strlen(release) + strlen(formatted) + 130;
    free(formatted);
    cJSON_Delete(smaller);
    assert(plugin_mgr_install_archive(UPDATE_TGZ, sha, err, sizeof(err)) < 0 && strstr(err, "flash"));
    test_flash = -1;
    check_installed_version("1");
    check_devices(before);
    assert(!saves && access(RECEIPT, F_OK));
    write_file(SETTINGS, OLD_DEVICE, 0);

    for (int when = 3; when <= 4; ++when) {
        interrupt_update(sha, when);
        assert(!plugin_mgr_init());
        assert(access(RECEIPT, F_OK) && access(UPDATE_OLD, F_OK) && access(UPDATE_NEW, F_OK));
        check_devices(OLD_DEVICE);
        check_installed_version("1");
        assert(!plugin_mgr_init()); /* repeat recovery is a no-op */
        check_installed_version("1");
    }

    interrupt_update(sha, 1);
    write_file(SETTINGS, "{\"devices\":[]}", 0);
    assert(!plugin_mgr_init());
    assert(!access(RECEIPT, F_OK) && !access(UPDATE_OLD, F_OK));
    assert(plugin_mgr_start(UPDATE_ID) == PLUGIN_ERR_BUSY);
    assert(plugin_mgr_uninstall(UPDATE_ID) == PLUGIN_ERR_BUSY);
    write_file(SETTINGS, OLD_DEVICE, 0);
    assert(!plugin_mgr_init());
    assert(access(RECEIPT, F_OK) && access(UPDATE_OLD, F_OK));
    check_devices(OLD_DEVICE);
    check_installed_version("1");

    /* A power loss during a failed launch must not promote the failed
     * executable just because the first devices.json write was complete. */
    write_file(SRC "/bin/drv", "bad fixture executable", 1);
    pack_release(sha);
    for (int when = 5; when <= 6; ++when) {
        interrupt_update(sha, when);
        if (when == 5) {
            assert(!plugin_mgr_init());
            assert(!access(RECEIPT, F_OK) && !access(UPDATE_OLD, F_OK));
            assert(installed_field(UPDATE_ID, "update_pending") == 1);
            assert(!plugin_mgr_is_running(UPDATE_ID));
            check_devices(NEW_DEVICE);
            /* Simulate restoring the exact expected prior device snapshot. */
            cJSON *prior = cJSON_Parse(OLD_DEVICE);
            char *text = cJSON_Print(prior);
            assert(text && !atomic_file_write_str(SETTINGS, text));
            free(text);
            cJSON_Delete(prior);
        }
        assert(!plugin_mgr_init());
        assert(access(RECEIPT, F_OK) && access(UPDATE_OLD, F_OK));
        check_devices(OLD_DEVICE);
        check_installed_version("1");
        assert(plugin_mgr_is_running(UPDATE_ID));
        assert(!plugin_mgr_set_enabled(UPDATE_ID, 0));
    }
    write_file(SRC "/bin/drv", "#!/bin/sh\nexec sleep 300\n", 1);
    pack_release(sha);

    interrupt_update(sha, 2);
    assert(!plugin_mgr_init());
    assert(access(RECEIPT, F_OK) && access(UPDATE_OLD, F_OK));
    check_devices(NEW_DEVICE);
    check_installed_version("2");
    assert(!plugin_mgr_install_archive(UPDATE_TGZ, sha, err, sizeof(err)));
    assert(!saves && !plugin_mgr_is_running(UPDATE_ID) && !access(UPDATE_DIR "/disabled", F_OK));
    check_devices(NEW_DEVICE);
    assert(!plugin_mgr_uninstall(UPDATE_ID));

    /* A fresh, unrelated installation must not treat surviving records as v0. */
    assert(plugin_mgr_install_archive(UPDATE_TGZ, sha, err, sizeof(err)) < 0 && strstr(err, "schema"));
    check_devices(NEW_DEVICE);
    write_file(SETTINGS, "{\"devices\":[]}", 0);
    assert(!plugin_mgr_install_archive(UPDATE_TGZ, sha, err, sizeof(err)));
    check_devices("{\"devices\":[]}");
    assert(!saves && !plugin_mgr_uninstall(UPDATE_ID));
    unlink(SETTINGS);
    unlink(CATALOG);
    unlink(UPDATE_TGZ);
    puts("[+] Source, config budget, stale inventory, save failure and crash recovery before/after atomic save.");
}
