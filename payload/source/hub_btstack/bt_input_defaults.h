#ifndef HARMONY_BT_INPUT_DEFAULTS_H
#define HARMONY_BT_INPUT_DEFAULTS_H

/* What a remote input plugin's keys do before anyone maps them (docs/API.md 6.2d). For a key the
 * remote map does not bind, in the running activity only:
 *  1. passthrough: the plugin's key codes are a console's own (code_space) and a device of the
 *     activity has a command with that code: that command;
 *  2. the plugin's remote_definition.default_bindings give the key its command names, best first:
 *     a. what a Harmony remote's map sends for a key of that name to a device of the activity;
 *     b. else the first of the names the activity's main device has (id_main_score()), or for a
 *        volume key its sound device.
 * Nothing is saved: the map holds only what people chose, and a plugin update can improve this.
 *
 * All keys of the activity are worked out at once and kept until the activity or a file they come
 * from changes: a key press then costs a few stat() calls. Header only: bt_remote.c is its one
 * user, and the tests build that file as it is. */
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <sys/stat.h>
#include "cJSON.h"
#include "../plugin_defs.h"
#include "../remote_slots.h"

#ifndef INPUT_PLUGINS_DIR
#define INPUT_PLUGINS_DIR "/data/harmony/plugins" /* HARMONY_PLUGINS_DIR of plugin_mgr.h */
#endif
#ifndef SLOT_MAP_FMT
#define SLOT_MAP_FMT "/data/harmony/remote_slot%d_map.json"
#endif
#define ID_JSON_MAX 1000000 /* devices.json and activities.json stay below it (3.6) */

static cJSON *id_load(const char *path) {
    FILE *f = fopen(path, "r");
    if (!f) return NULL;
    cJSON *root = NULL;
    char *buf = NULL;
    long sz = fseek(f, 0, SEEK_END) == 0 ? ftell(f) : -1;
    if (sz > 0 && sz <= ID_JSON_MAX && fseek(f, 0, SEEK_SET) == 0 && (buf = malloc((size_t)sz + 1))) {
        buf[fread(buf, 1, (size_t)sz, f)] = '\0';
        root = cJSON_Parse(buf);
    }
    free(buf);
    fclose(f);
    return root;
}

static const char *id_str(const cJSON *o, const char *field) {
    const char *s = cJSON_GetStringValue(cJSON_GetObjectItemCaseSensitive(o, field));
    return s ? s : "";
}

/* An id, a number in older files, as text */
static void id_text(const cJSON *j, char *out, size_t len) {
    if (cJSON_IsNumber(j)) snprintf(out, len, "%ld", (long)j->valuedouble);
    else snprintf(out, len, "%s", cJSON_IsString(j) ? j->valuestring : "");
}

static const cJSON *id_find(const cJSON *list, const char *id) {
    const cJSON *o;
    char have[64];
    cJSON_ArrayForEach(o, list) {
        id_text(cJSON_GetObjectItemCaseSensitive(o, "id"), have, sizeof(have));
        if (have[0] && strcmp(have, id) == 0) return o;
    }
    return NULL;
}

static const cJSON *id_command(const cJSON *dev, const char *name) {
    const cJSON *c;
    cJSON_ArrayForEach(c, cJSON_GetObjectItemCaseSensitive(dev, "commands")) {
        if (name[0] && strcasecmp(id_str(c, "name"), name) == 0) return c;
    }
    return NULL;
}

/* The device's first command of a key's list of names */
static const cJSON *id_first_command(const cJSON *dev, const cJSON *names) {
    const cJSON *n;
    cJSON_ArrayForEach(n, names) {
        const cJSON *c = cJSON_IsString(n) ? id_command(dev, n->valuestring) : NULL;
        if (c) return c;
    }
    return NULL;
}

static bool id_is_volume(const cJSON *names) {
    const char *n = cJSON_GetStringValue(cJSON_GetArrayItem(names, 0));
    return n && (strncasecmp(n, "Volume", 6) == 0 || strcasecmp(n, "Mute") == 0);
}

/* A TV or a receiver shows or plays what another device sends it: it has inputs to pick */
static bool id_has_inputs(const cJSON *dev) {
    const char *type = id_str(dev, "type");
    if (strcasecmp(type, "TV") == 0 || strcasestr(type, "television") || strcasestr(type, "receiver")) return true;
    int inputs = 0;
    const cJSON *c;
    cJSON_ArrayForEach(c, cJSON_GetObjectItemCaseSensitive(dev, "commands")) {
        const char *n = id_str(c, "name");
        if (strncasecmp(n, "Input", 5) == 0 || strncasecmp(n, "HDMI", 4) == 0) inputs++;
    }
    return inputs >= 2;
}

/* The main device takes the arrows; a source goes before a TV or receiver, then the one with a
 * command for more of the plugin's keys. A tie stays with the activity's order. */
static int id_main_score(const cJSON *dev, const cJSON *defaults) {
    int keys = 0;
    const cJSON *names;
    cJSON_ArrayForEach(names, defaults) {
        if (!id_is_volume(names) && id_first_command(dev, names)) keys++;
    }
    if (!keys) return 0;
    bool arrows = id_command(dev, "DirectionUp") || id_command(dev, "Up");
    return keys + (arrows ? 1000 : 0) + (id_has_inputs(dev) ? 0 : 500);
}

/* Volume belongs to a receiver or soundbar, then a TV, then a source */
static int id_volume_score(const cJSON *dev, bool main) {
    const char *type = id_str(dev, "type");
    if (!id_command(dev, "VolumeUp")) return 0;
    if (main || (id_command(dev, "DirectionUp") && !id_has_inputs(dev))) return 1;
    return strcasecmp(type, "TV") == 0 || strcasestr(type, "television") ? 2 : 3;
}

static cJSON *id_binding(const char *dev_id, const cJSON *cmd) {
    static const char *const fields[] = { "transport", "plugin" };
    char id[64];
    cJSON *b = cJSON_CreateObject();
    cJSON_AddStringToObject(b, "action", "device_cmd");
    cJSON_AddStringToObject(b, "deviceId", dev_id);
    cJSON_AddStringToObject(b, "command", id_str(cmd, "name"));
    id_text(cJSON_GetObjectItemCaseSensitive(cmd, "id"), id, sizeof(id));
    if (id[0]) cJSON_AddStringToObject(b, "commandId", id);
    for (size_t i = 0; i < sizeof(fields) / sizeof(fields[0]); i++) {
        if (id_str(cmd, fields[i])[0]) cJSON_AddStringToObject(b, fields[i], id_str(cmd, fields[i]));
    }
    return b;
}

#define ID_MAX_DEVS 16
typedef struct {
    int n;
    struct { char id[64]; const cJSON *dev; } d[ID_MAX_DEVS];
} id_devs_t;

/* What one of the names is bound to in a Harmony remote's map for the activity: a command of a
 * device in it. A key bound to anything else (a layer, another activity) says nothing here. */
static cJSON *id_from_slot_map(const cJSON *map, const char *act_id, const cJSON *names, const id_devs_t *devs) {
    const cJSON *acts = cJSON_GetObjectItemCaseSensitive(map, "activities"), *n;
    if (!cJSON_IsObject(acts)) acts = map;
    const cJSON *base = cJSON_GetObjectItemCaseSensitive(acts, "-1");
    if (!base) base = cJSON_GetObjectItemCaseSensitive(acts, "default");
    cJSON_ArrayForEach(n, names) {
        if (!cJSON_IsString(n)) continue;
        const cJSON *b = cJSON_GetObjectItemCaseSensitive(cJSON_GetObjectItemCaseSensitive(acts, act_id), n->valuestring);
        if (!b) b = cJSON_GetObjectItemCaseSensitive(base, n->valuestring);
        const char *act = id_str(b, "action")[0] ? id_str(b, "action") : id_str(b, "type");
        if (act[0] && strcmp(act, "device_cmd") != 0 && strcmp(act, "command") != 0) continue;
        const cJSON *jd = cJSON_GetObjectItemCaseSensitive(b, "deviceId");
        if (!jd) jd = cJSON_GetObjectItemCaseSensitive(b, "targetDevice");
        char dev_id[64];
        id_text(jd, dev_id, sizeof(dev_id));
        for (int i = 0; dev_id[0] && i < devs->n; i++) {
            if (strcmp(devs->d[i].id, dev_id) != 0) continue;
            char cid[64];
            id_text(cJSON_GetObjectItemCaseSensitive(b, "commandId"), cid, sizeof(cid));
            const cJSON *c = cid[0] ? id_find(cJSON_GetObjectItemCaseSensitive(devs->d[i].dev, "commands"), cid) : NULL;
            if (!c) c = id_command(devs->d[i].dev, id_str(b, "command"));
            if (c) return id_binding(dev_id, c);
        }
    }
    return NULL;
}

/* A command of the activity's devices with the console's code of this key */
static cJSON *id_passthrough(int code, const id_devs_t *devs) {
    char want[8];
    if (code < 0) return NULL;
    snprintf(want, sizeof(want), "%s%02X", CLASSIC_OUTPUT_PREFIX, code & 0xFF);
    for (int i = 0; i < devs->n; i++) {
        const cJSON *c;
        cJSON_ArrayForEach(c, cJSON_GetObjectItemCaseSensitive(devs->d[i].dev, "commands")) {
            const char *k = id_str(c, "keyCode")[0] ? id_str(c, "keyCode") : id_str(c, "raw");
            if (id_str(c, "name")[0] && strcasecmp(k, want) == 0) return id_binding(devs->d[i].id, c);
        }
    }
    return NULL;
}

/* {"<button>": binding, ...} for the activity; ps3_code: bt_classic_input_ps3_code() */
static cJSON *id_build(const cJSON *def, const char *act_id, const cJSON *acts, const cJSON *all_devs,
                       cJSON *const slot_maps[REMOTE_SLOT_MAX], int (*ps3_code)(const char *)) {
    cJSON *table = cJSON_CreateObject();
    const cJSON *act = id_find(cJSON_GetObjectItemCaseSensitive(acts, "activities"), act_id), *j;
    const cJSON *defaults = cJSON_GetObjectItemCaseSensitive(def, "default_bindings");
    id_devs_t devs = { 0 };
    cJSON_ArrayForEach(j, cJSON_GetObjectItemCaseSensitive(act, "deviceIds")) {
        if (devs.n == ID_MAX_DEVS) break;
        id_text(j, devs.d[devs.n].id, sizeof(devs.d[0].id));
        const cJSON *d = id_find(cJSON_GetObjectItemCaseSensitive(all_devs, "devices"), devs.d[devs.n].id);
        /* lights and the like never get a default key (12.1) */
        if (d && strcasecmp(id_str(d, "type"), "HomeAssistant") != 0) devs.d[devs.n++].dev = d;
    }
    int main_i = -1, vol_i = -1, best = 0;
    for (int i = 0; i < devs.n; i++) {
        int s = id_main_score(devs.d[i].dev, defaults);
        if (s > best) { best = s; main_i = i; }
    }
    best = 0;
    for (int i = 0; i < devs.n; i++) {
        int s = id_volume_score(devs.d[i].dev, i == main_i);
        if (s > best) { best = s; vol_i = i; }
    }
    cJSON_ArrayForEach(j, cJSON_GetObjectItemCaseSensitive(def, "buttons")) {
        const char *btn = cJSON_GetStringValue(j);
        if (!btn || cJSON_GetObjectItemCaseSensitive(table, btn)) continue;
        cJSON *b = id_passthrough(ps3_code(btn), &devs);
        const cJSON *names = cJSON_GetObjectItemCaseSensitive(defaults, btn);
        for (int s = 0; !b && names && s < REMOTE_SLOT_MAX; s++) b = id_from_slot_map(slot_maps[s], act_id, names, &devs);
        int i = names && id_is_volume(names) ? vol_i : main_i;
        const cJSON *c = !b && names && i >= 0 ? id_first_command(devs.d[i].dev, names) : NULL;
        if (c) b = id_binding(devs.d[i].id, c);
        if (b) cJSON_AddItemToObject(table, btn, b);
    }
    return table;
}

/* The default binding of btn in act_id, NULL for none. It belongs to the table: use it before the
 * next call. */
static cJSON *input_default_binding(const char *btn, const char *act_id, int (*ps3_code)(const char *)) {
    enum { F_OWNER, F_MANIFEST, F_ACTS, F_DEVS, F_SLOTS, F_COUNT = F_SLOTS + REMOTE_SLOT_MAX };
    static struct { bool there; dev_t dev; ino_t ino; struct timespec mtime; off_t size; } seen[F_COUNT], now[F_COUNT];
    static char seen_act[32], paths[F_COUNT][160];
    static cJSON *table;
    if (!act_id[0] || strcmp(act_id, "-1") == 0) return NULL;

    char owner[64] = "";
    FILE *f = fopen(CLASSIC_OWNER_PATH, "r");
    if (f) {
        if (!fgets(owner, sizeof(owner), f)) owner[0] = '\0';
        owner[strcspn(owner, "\r\n")] = '\0';
        fclose(f);
    }
    if (!owner[0] || owner[0] == '.' || strchr(owner, '/')) return NULL;
    snprintf(paths[F_OWNER], sizeof(paths[0]), "%s", CLASSIC_OWNER_PATH);
    snprintf(paths[F_MANIFEST], sizeof(paths[0]), "%s/%s/manifest.json", INPUT_PLUGINS_DIR, owner);
    snprintf(paths[F_ACTS], sizeof(paths[0]), "%s", ACTIVITIES_FILE);
    snprintf(paths[F_DEVS], sizeof(paths[0]), "%s", DEVICES_FILE);
    for (int i = 0; i < REMOTE_SLOT_MAX; i++) snprintf(paths[F_SLOTS + i], sizeof(paths[0]), SLOT_MAP_FMT, i + 1);
    memset(now, 0, sizeof(now));
    for (int i = 0; i < F_COUNT; i++) {
        struct stat st;
        if (stat(paths[i], &st) != 0) continue;
        now[i].there = true;
        now[i].dev = st.st_dev;
        now[i].ino = st.st_ino;
        now[i].mtime = st.st_mtim;
        now[i].size = st.st_size;
    }
    if (!table || strcmp(seen_act, act_id) != 0 || memcmp(seen, now, sizeof(now)) != 0) {
        cJSON *slot_maps[REMOTE_SLOT_MAX];
        cJSON *m = id_load(paths[F_MANIFEST]), *acts = id_load(ACTIVITIES_FILE), *devs = id_load(DEVICES_FILE);
        for (int i = 0; i < REMOTE_SLOT_MAX; i++) slot_maps[i] = id_load(paths[F_SLOTS + i]);
        cJSON_Delete(table);
        table = id_build(cJSON_GetObjectItemCaseSensitive(m, "remote_definition"), act_id, acts, devs, slot_maps, ps3_code);
        for (int i = 0; i < REMOTE_SLOT_MAX; i++) cJSON_Delete(slot_maps[i]);
        cJSON_Delete(devs);
        cJSON_Delete(acts);
        cJSON_Delete(m);
        memcpy(seen, now, sizeof(now));
        snprintf(seen_act, sizeof(seen_act), "%s", act_id);
    }
    return cJSON_GetObjectItemCaseSensitive(table, btn);
}

static int id_no_ps3_code(const char *name) { (void)name; return -1; }

/* Built-in default bindings for keyboard Consumer Control keys (vol_up, home, play_pause, ...),
 * reusing id_build() so Volume/Mute go to the activity's receiver/TV and Home/Media go to the
 * active main device (e.g. Apple TV Companion Link). */
static cJSON *keyboard_default_binding(const char *btn, const char *act_id) {
    static const struct { const char *btn; const char *names[5]; } k_kbd_defs[] = {
        { "vol_up",       { "VolumeUp", NULL } },
        { "vol_down",     { "VolumeDown", NULL } },
        { "mute",         { "Mute", NULL } },
        { "home",         { "Home", "Menu", NULL } },
        { "back",         { "Back", "Menu", "Return", "Exit", NULL } },
        { "play_pause",   { "PlayPause", "Play", "Pause", NULL } },
        { "next_track",   { "SkipForward", "NextTrack", "Next", "FastForward", NULL } },
        { "prev_track",   { "SkipBack", "SkipBackward", "PreviousTrack", "Previous", "Rewind", NULL } },
        { "fast_forward", { "FastForward", "SkipForward", NULL } },
        { "rewind",       { "Rewind", "SkipBackward", NULL } },
        { "stop",         { "Stop", "Pause", NULL } },
        { "assistant",    { "Siri", "Search", "VoiceSearch", NULL } },
        { "search",       { "Search", "Siri", "VoiceSearch", NULL } },
        { "lock",         { "Screensaver", "Sleep", NULL } },
        { "power",        { "Screensaver", NULL } },
    };
    static cJSON *def_obj;
    if (!def_obj) {
        def_obj = cJSON_CreateObject();
        cJSON *btns = cJSON_AddArrayToObject(def_obj, "buttons");
        cJSON *db = cJSON_AddObjectToObject(def_obj, "default_bindings");
        for (size_t i = 0; i < sizeof(k_kbd_defs) / sizeof(k_kbd_defs[0]); i++) {
            cJSON_AddItemToArray(btns, cJSON_CreateString(k_kbd_defs[i].btn));
            cJSON *arr = cJSON_AddArrayToObject(db, k_kbd_defs[i].btn);
            for (int k = 0; k_kbd_defs[i].names[k]; k++)
                cJSON_AddItemToArray(arr, cJSON_CreateString(k_kbd_defs[i].names[k]));
        }
    }
    enum { KF_ACTS, KF_DEVS, KF_SLOTS, KF_COUNT = KF_SLOTS + REMOTE_SLOT_MAX };
    static struct { bool there; dev_t dev; ino_t ino; struct timespec mtime; off_t size; } seen[KF_COUNT], now[KF_COUNT];
    static char seen_act[32], paths[KF_COUNT][160];
    static cJSON *table;
    if (!btn || !btn[0] || !act_id || !act_id[0] || strcmp(act_id, "-1") == 0) return NULL;
    snprintf(paths[KF_ACTS], sizeof(paths[0]), "%s", ACTIVITIES_FILE);
    snprintf(paths[KF_DEVS], sizeof(paths[0]), "%s", DEVICES_FILE);
    for (int i = 0; i < REMOTE_SLOT_MAX; i++) snprintf(paths[KF_SLOTS + i], sizeof(paths[0]), SLOT_MAP_FMT, i + 1);
    memset(now, 0, sizeof(now));
    for (int i = 0; i < KF_COUNT; i++) {
        struct stat st;
        if (stat(paths[i], &st) != 0) continue;
        now[i].there = true;
        now[i].dev = st.st_dev;
        now[i].ino = st.st_ino;
        now[i].mtime = st.st_mtim;
        now[i].size = st.st_size;
    }
    if (!table || strcmp(seen_act, act_id) != 0 || memcmp(seen, now, sizeof(now)) != 0) {
        cJSON *slot_maps[REMOTE_SLOT_MAX];
        cJSON *acts = id_load(ACTIVITIES_FILE), *devs = id_load(DEVICES_FILE);
        for (int i = 0; i < REMOTE_SLOT_MAX; i++) slot_maps[i] = id_load(paths[KF_SLOTS + i]);
        cJSON_Delete(table);
        table = id_build(def_obj, act_id, acts, devs, slot_maps, id_no_ps3_code);
        for (int i = 0; i < REMOTE_SLOT_MAX; i++) cJSON_Delete(slot_maps[i]);
        cJSON_Delete(devs);
        cJSON_Delete(acts);
        memcpy(seen, now, sizeof(now));
        snprintf(seen_act, sizeof(seen_act), "%s", act_id);
    }
    return cJSON_GetObjectItemCaseSensitive(table, btn);
}
#endif
