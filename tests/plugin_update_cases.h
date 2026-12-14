/* Compiled only into test_plugin_mgr. Model a small flash partition without
 * relying on physical media, disk pressure, privileges or a live Hub. */
#include <sys/statvfs.h>
#include <errno.h>

#define UPDATE_ID "test-projector"
#define UPDATE_DIR ROOT "/plugins/" UPDATE_ID
#define UPDATE_NEW ROOT "/plugins/." UPDATE_ID ".new"
#define UPDATE_OLD ROOT "/plugins/." UPDATE_ID ".old"
#define UPDATE_DATA ROOT "/plugin-data/" UPDATE_ID
#define UPDATE_TGZ "/tmp/test_projector_update.tar.gz"
#define UPDATE_RESERVE (256 * 1024)

static long test_flash = -1;
static int fail_links, fail_switch, fail_restore;
int __real_statvfs(const char *, struct statvfs *);
int __real_link(const char *, const char *);
int __real_rename(const char *, const char *);
int __wrap_statvfs(const char *path, struct statvfs *v) {
    if (test_flash < 0 || strcmp(path, ROOT "/plugins")) return __real_statvfs(path, v);
    memset(v, 0, sizeof(*v));
    v->f_frsize = 1;
    v->f_bavail = test_flash;
    v->f_blocks = 5 * 1024 * 1024;
    return 0;
}
int __wrap_link(const char *a, const char *b) {
    if (fail_links) { errno = EOPNOTSUPP; return -1; }
    return __real_link(a, b);
}
int __wrap_rename(const char *a, const char *b) {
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

static void test_space_updates(void) {
    char err[256];
    struct stat before, after;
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
    assert(!plugin_mgr_uninstall(UPDATE_ID));
    unlink(UPDATE_TGZ);
    printf("[+] 600 KiB reused with 4 KiB above reserve; full copy fallback, state, stop and rollback checked.\n");
}
