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

#define UPPER ROOT "/upper"
#define START_FAILED_MARK ".start-failed" /* as in plugin_mgr.c */

static long test_flash = -1;
static int fail_links, fail_switch, fail_restore, fail_forks, fail_mark, cut_after_failed_start, die_at;
static int jffs_cost_divisor, window_checks;
/* As on the 6.18 Hub: the plugins folder is reached through an overlay whose upper layer
 * (UPPER, named in PLUGIN_MOUNTINFO_PATH) is the flash. */
static int overlay_root;
/* What the flash loses once the staged copy is complete (links, folders, metadata) */
static long staged_cost;
static off_t max_staged;

int __real_statfs(const char *, struct statfs *);
int __wrap_statfs(const char *path, struct statfs *fs) {
    int upper = overlay_root && !strcmp(path, UPPER);
    if (test_flash < 0 || (strcmp(path, ROOT "/plugins") && !upper)) return __real_statfs(path, fs);
    memset(fs, 0, sizeof(*fs));
    if (overlay_root && !upper) fs->f_type = OVERLAYFS_SUPER_MAGIC;
    else if (jffs_cost_divisor) fs->f_type = JFFS2_SUPER_MAGIC;
    return 0;
}
pid_t __real_fork(void);
pid_t __wrap_fork(void) {
    if (fail_forks > 0) {
        fail_forks--;
        errno = EAGAIN;
        return -1;
    }
    return __real_fork();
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
    if (staged_cost && !stat(UPDATE_NEW "/bin/asset", &st) && st.st_size >= 600 * 1024)
        v->f_bavail = v->f_bavail > (unsigned long)staged_cost ? v->f_bavail - staged_cost : 0;
    v->f_blocks = 5 * 1024 * 1024;
    return 0;
}
int __wrap_link(const char *a, const char *b) {
    if (fail_links) { errno = EOPNOTSUPP; return -1; }
    return __real_link(a, b);
}
int __wrap_rename(const char *a, const char *b) {
    /* a power cut once the version that did not start left <id> (the child stops here) */
    if (cut_after_failed_start && !strcmp(a, UPDATE_DIR) && !strcmp(b, UPDATE_NEW)) {
        if (__real_rename(a, b)) _exit(1);
        _exit(42);
    }
    if ((die_at == 3 && !strcmp(a, UPDATE_DIR) && !strcmp(b, UPDATE_OLD)) ||
        (die_at == 4 && !strcmp(a, UPDATE_NEW) && !strcmp(b, UPDATE_DIR))) _exit(70 + die_at);
    if (fail_mark && strstr(b, "/" START_FAILED_MARK)) {
        fail_mark--;
        errno = ENOSPC;
        return -1;
    }
    if ((fail_switch && !strcmp(a, UPDATE_NEW)) || (fail_restore && !strcmp(a, UPDATE_OLD))) {
        errno = EIO;
        return -1;
    }
    return __real_rename(a, b);
}

static void check_installed_version_no_state(const char *version) {
    cJSON *v = plugin_mgr_get_manifest_item(UPDATE_ID, "version");
    assert(v && !strcmp(cJSON_GetStringValue(v), version));
    cJSON_Delete(v);
}

static void check_installed_version(const char *version) {
    check_installed_version_no_state(version);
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

static void check_storage_case(int jffs, int overlay) {
    jffs_cost_divisor = jffs;
    overlay_root = overlay;
    cJSON *obj = plugin_mgr_get_storage_json();
    assert(obj && cJSON_IsTrue(cJSON_GetObjectItemCaseSensitive(obj, "reuse_unchanged")));
    assert(cJSON_GetNumberValue(cJSON_GetObjectItemCaseSensitive(obj, "reserve_bytes")) == UPDATE_RESERVE);
    assert(cJSON_GetNumberValue(cJSON_GetObjectItemCaseSensitive(obj, "free_bytes")) == test_flash);
    cJSON *window = cJSON_GetObjectItemCaseSensitive(obj, "update_window_bytes");
    if (jffs && overlay != 2) assert(cJSON_GetNumberValue(window) == 64 * 1024);
    else assert(!window);
    cJSON_Delete(obj);
    jffs_cost_divisor = overlay_root = 0;
}

static void write_mountinfo(int mode) {
    char text[1536];
    if (mode == 0) {
        /* Prefix without a slash boundary must not match ROOT/plugins. */
        snprintf(text, sizeof(text),
                 "21 1 0:19 / %s/plugin rw - overlay overlay rw,lowerdir=/rom,upperdir=" UPPER ",workdir=/w\n",
                 ROOT);
    } else if (mode == 1) {
        snprintf(text, sizeof(text),
                 "21 1 0:19 / /srv rw - overlay overlay rw,lowerdir=/rom,upperdir=/decoy,workdir=/w\n"
                 "22 1 0:20 / / rw,relatime - overlay overlay rw,lowerdir=/rom,upperdir=" UPPER ",workdir=" ROOT "/work\n");
    } else {
        /* Longer mount point wins even when / and a false prefix come first. */
        snprintf(text, sizeof(text),
                 "20 1 0:18 / / rw - overlay overlay rw,lowerdir=/rom,upperdir=/decoy-root,workdir=/w\n"
                 "21 1 0:19 / %s/plugin rw - overlay overlay rw,lowerdir=/rom,upperdir=/decoy-prefix,workdir=/w\n"
                 "22 1 0:20 / %s/plugins rw - overlay overlay rw,lowerdir=/rom,upperdir=" UPPER ",workdir=" ROOT "/work\n",
                 ROOT, ROOT);
    }
    write_file(PLUGIN_MOUNTINFO_PATH, text, 0);
}

static void test_space_updates(void) {
    char err[256];
    struct stat before, after;
    test_flash = UPDATE_RESERVE;
    write_mountinfo(1);
    check_storage_case(0, 0);
    check_storage_case(1, 0);
    check_storage_case(0, 1);
    check_storage_case(1, 1);
    write_mountinfo(2);
    check_storage_case(1, 1);
    write_mountinfo(0);
    check_storage_case(1, 2); /* prefix without slash boundary must not match ROOT/plugins */
    write_mountinfo(1);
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

    /* A successful fork is not an acknowledgement that the new image ran. */
    pack_projector("3", 0);
    write_file(SRC "/bin/drv", "not an executable image", 1);
    sh("tar -czf " UPDATE_TGZ " -C " SRC " manifest.json bin");
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    assert(strstr(err, "could not start"));
    assert(access(UPDATE_NEW, F_OK) && access(UPDATE_OLD, F_OK));
    check_installed_version("2");
    assert(installed_field(UPDATE_ID, "pid") > 1);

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
    overlay_root = 1;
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
    jffs_cost_divisor = overlay_root = 0;
    test_flash = -1;
    puts("[+] Simulated JFFS2 under an overlay: 600 KiB changed payload with 384 KiB budget; actual-cost progress and stop.");
    /* Uninstall cleans leftover staging folders/files too. */
    write_file(UPDATE_NEW, "leftover-new", 0);
    write_file(UPDATE_OLD, "leftover-old", 0);
    assert(!plugin_mgr_uninstall(UPDATE_ID));
    assert(access(UPDATE_NEW, F_OK) && access(UPDATE_OLD, F_OK));
    unlink(UPDATE_TGZ);
    printf("[+] 600 KiB reused with 4 KiB above reserve; full copy fallback, state, stop and rollback checked.\n");
}

static int pid_of_update(void) { return installed_field(UPDATE_ID, "pid"); }

static void no_leftovers(void) {
    assert(access(UPDATE_NEW, F_OK) && access(UPDATE_OLD, F_OK));
    assert(access(UPDATE_DIR "/" START_FAILED_MARK, F_OK));
}

static void set_version(const char *dir, const char *version) {
    char cmd[512];
    snprintf(cmd, sizeof(cmd), "sed -i 's/\"version\": \"[^\"]*\"/\"version\": \"%s\"/' %s/manifest.json",
             version, dir);
    sh(cmd);
}

/* One case per rule of the staged update that the cases above do not reach. */
static void test_update_rules(void) {
    char err[256];
    struct stat before, after;

    /* A first install never takes the batch path, even on JFFS2 with room for a batch. */
    pack_projector("1", 0);
    test_flash = UPDATE_RESERVE + 128 * 1024;
    jffs_cost_divisor = 1;
    window_checks = 0;
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    assert(strstr(err, "KB to write") && !strstr(err, "batches") && !window_checks);
    assert(access(UPDATE_DIR, F_OK) && access(UPDATE_NEW, F_OK));
    jffs_cost_divisor = 0;
    test_flash = -1;

    /* Non-directory leftovers cannot be recovered into a plugin and are removed by the next install;
     * an unrecoverable target refuses the install and says what to check. */
    write_file(UPDATE_DIR, "not a folder", 0);
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    assert(strstr(err, "check the plugin folder"));
    assert(!unlink(UPDATE_DIR));

    /* A non-directory .old leftover is cleared automatically before a first install whose start
     * fails stays installed and not running. */
    write_file(UPDATE_OLD, "not a folder", 0);
    write_file(UPDATE_NEW, "not a folder", 0);
    fail_forks = 1;
    assert(!plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)));
    assert(access(UPDATE_OLD, F_OK) && access(UPDATE_NEW, F_OK) && !fail_forks && !plugin_mgr_is_running(UPDATE_ID));
    check_installed_version_no_state("1");
    assert(!plugin_mgr_start(UPDATE_ID) && pid_of_update() > 1);
    write_file(UPDATE_DATA "/fixture-state", "synthetic", 0);

    /* Sharing needs the installed file to be 0755: a 0644 one is copied, not linked. */
    assert(!chmod(UPDATE_DIR "/bin/asset", 0644) && !stat(UPDATE_DIR "/bin/asset", &before));
    pack_projector("2", 0);
    assert(!plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)));
    check_installed_version("2");
    assert(!stat(UPDATE_DIR "/bin/asset", &after) && after.st_ino != before.st_ino);
    assert((after.st_mode & 07777) == 0755);
    no_leftovers();

    /* A shared file edited while the old version stops is caught by the check after the stop:
     * the stop's trap rewrites the first byte of the linked asset in place. */
    make_src(UPDATE_ID, "3", "trap 'printf Z 1<> " UPDATE_DIR "/bin/asset; exit 0' TERM\nsleep 300 & wait");
    sh("cp " UPDATE_DIR "/bin/asset " SRC "/bin/asset");
    sh("tar -czf " UPDATE_TGZ " -C " SRC " manifest.json bin");
    assert(!plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)));
    check_installed_version("3");
    int pid = pid_of_update();
    make_src(UPDATE_ID, "4", "exec sleep 300");
    sh("cp " UPDATE_DIR "/bin/asset " SRC "/bin/asset");
    sh("tar -czf " UPDATE_TGZ " -C " SRC " manifest.json bin");
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    assert(strstr(err, "changed during update"));
    check_installed_version("3");
    assert(pid_of_update() > 1 && pid_of_update() != pid);
    no_leftovers();

    /* An update whose new version cannot start goes back even when writing .start-failed fails. */
    pack_projector("5", 0);
    fail_forks = 1;
    fail_mark = 1;
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    assert(strstr(err, "installed version was put back") && !fail_forks && !fail_mark);
    check_installed_version("3");
    assert(pid_of_update() > 1);
    no_leftovers();

    /* Normal rollback path when .start-failed succeeds. */
    fail_forks = 1;
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    assert(strstr(err, "could not start") && !fail_forks);
    check_installed_version("3");
    assert(pid_of_update() > 1);
    no_leftovers();

    /* A power cut right after the version that did not start left <id>: recovery puts the
     * installed version back, not the marked one. A child stands for hub_daemon. */
    pid_t cut = fork();
    if (!cut) {
        fail_forks = 1;
        cut_after_failed_start = 1;
        plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err));
        _exit(1);
    }
    int status;
    assert(cut > 0 && waitpid(cut, &status, 0) == cut && WIFEXITED(status) && WEXITSTATUS(status) == 42);
    assert(access(UPDATE_DIR, F_OK) && !access(UPDATE_NEW, F_OK) && !access(UPDATE_OLD, F_OK));
    /* The child stopped the plugin without waiting for its end: still alive, it would not be started
     * again below, and its pid would go away in the middle of the next case. */
    for (int i = 0; i < 500 && plugin_mgr_is_running(UPDATE_ID); i++) usleep(20000);
    assert(!plugin_mgr_is_running(UPDATE_ID));
    /* An unconfigured plugin stays stopped on init; add a device referencing it so recovery restarts it. */
    unlink(ROOT "/config/devices.json");
    assert(!plugin_mgr_init());
    check_installed_version("3");
    no_leftovers();
    assert(!plugin_mgr_is_running(UPDATE_ID));
    plugin_mgr_watchdog_tick();
    assert(!plugin_mgr_is_running(UPDATE_ID));
    mkdir(ROOT "/config", 0755);
    write_file(ROOT "/config/devices.json",
               "{\"devices\": [{\"id\": \"proj1\", \"name\": \"Projector\", \"plugin\": \"" UPDATE_ID "\"}]}", 0);
    assert(!plugin_mgr_init());
    check_installed_version("3");
    no_leftovers();
    assert(pid_of_update() > 1);

    /* The reserve is checked again once the copy is written: it costs more than its bytes. */
    pid = pid_of_update();
    test_flash = UPDATE_RESERVE + 700 * 1024;
    staged_cost = 704 * 1024;
    pack_projector("5", 1);
    assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
    assert(strstr(err, "flash") && pid_of_update() == pid);
    check_installed_version("3");
    no_leftovers();
    staged_cost = 0;
    test_flash = -1;

    /* Both failed renames leave only .old: the next install puts it back first. */
    assert(!plugin_mgr_stop(UPDATE_ID));
    assert(!__real_rename(UPDATE_DIR, UPDATE_OLD));
    pack_projector("6", 0);
    assert(!plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)));
    check_installed_version("6");
    no_leftovers();

    /* A power cut while an update goes back: recovery keeps the version that ran, never the
     * marked one that did not start. First with both trees out of place, then before the
     * marked tree left <id>. */
    assert(!__real_rename(UPDATE_DIR, UPDATE_OLD));
    sh("cp -a " UPDATE_OLD " " UPDATE_NEW);
    set_version(UPDATE_NEW, "7");
    write_file(UPDATE_NEW "/" START_FAILED_MARK, "", 0);
    assert(!plugin_mgr_init());
    check_installed_version("6");
    no_leftovers();
    assert(!plugin_mgr_stop(UPDATE_ID));
    assert(!__real_rename(UPDATE_DIR, UPDATE_OLD));
    sh("cp -a " UPDATE_OLD " " UPDATE_DIR);
    set_version(UPDATE_DIR, "7");
    write_file(UPDATE_DIR "/" START_FAILED_MARK, "", 0);
    assert(!mkdir(UPDATE_NEW, 0755));
    write_file(UPDATE_NEW "/leftover", "x", 0);
    assert(!plugin_mgr_init());
    check_installed_version("6");
    no_leftovers();

    /* No entrypoint in the reserved "disabled" name. */
    const char *eps[] = {"disabled", "disabled/drv"};
    for (int i = 0; i < 2; i++) {
        char cmd[512];
        make_src("test-reserved-ep", "1", "exec sleep 300");
        snprintf(cmd, sizeof(cmd),
                 "mkdir -p " SRC "/disabled && cp " SRC "/bin/drv " SRC "/disabled/drv && "
                 "sed -i 's#\"bin/drv\"#\"%s\"#' " SRC "/manifest.json && "
                 "tar -czf " UPDATE_TGZ " -C " SRC " manifest.json bin disabled",
                 eps[i]);
        sh(cmd);
        assert(plugin_mgr_install_archive(UPDATE_TGZ, NULL, err, sizeof(err)) < 0);
        assert(strstr(err, "valid entrypoint") && access(ROOT "/plugins/test-reserved-ep", F_OK));
    }

    /* Uninstall cleans leftover staging folders/files too. */
    write_file(UPDATE_NEW, "leftover-new", 0);
    write_file(UPDATE_OLD, "leftover-old", 0);
    assert(!plugin_mgr_uninstall(UPDATE_ID));
    assert(access(UPDATE_NEW, F_OK) && access(UPDATE_OLD, F_OK));
    unlink(UPDATE_TGZ);
    puts("[+] Update rules: first install, leftovers, failed starts, 0755 sharing, recheck, reserve, recovery.");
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
