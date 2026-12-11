/* RF_MSG_DEVICE_CMD_META frames (rf_config_push.c rf_device_meta_frames()): the device's layout,
 * each command's group, and the hidden bit on the commands a nav key of the remote reaches while
 * the device is open, found as a key press finds them (the remote map's device entry, then the
 * device's own command or an alias). All hub_rf sources, main renamed; devices.json in the mock
 * /data. */
#undef main
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include "rf_state.h"
#include "rf_keymap.h"
#include "rf_config_push.h"
#include "device_layouts.h"
#include "cJSON.h"

static int g_fail = 0;
#define CHECK(c, msg) do { if (c) printf("  PASS %s\n", msg); else { printf("  FAIL %s\n", msg); g_fail++; } } while (0)

static uint8_t g_frames[16][25];
static int g_nframes = 0;
static void emit(void *ctx, const uint8_t *p) {
    (void)ctx;
    if (g_nframes < 16) memcpy(g_frames[g_nframes], p, 25);
    g_nframes++;
}

static int layout_id(const char *id) {
    for (int i = 0; i < dl_layout_count; i++) if (strcmp(dl_layouts[i].id, id) == 0) return i;
    return -1;
}
static int group_id(const char *id) {
    for (int i = 0; i < dl_group_count; i++) if (strcmp(dl_groups[i].id, id) == 0) return i;
    return -1;
}

/* meta byte of command k of the last run */
static uint8_t meta_of(int k) {
    int f = k / RF_DEVICE_META_PER_FRAME;
    return g_frames[f][5 + k % RF_DEVICE_META_PER_FRAME];
}

static const cJSON *device(cJSON *root, const char *id) {
    cJSON *d = NULL;
    cJSON_ArrayForEach(d, cJSON_GetObjectItem(root, "devices")) {
        if (strcmp(cJSON_GetObjectItem(d, "id")->valuestring, id) == 0) return d;
    }
    return NULL;
}

static int run(cJSON *map, cJSON *root, int dev_index, const char *id, const cJSON *list, int from_sbtns) {
    const cJSON *d = device(root, id);
    g_nframes = 0;
    memset(g_frames, 0, sizeof(g_frames));
    return rf_device_meta_frames(map, 1, dev_index, id, d, cJSON_GetObjectItem((cJSON *)d, "commands"),
                                 list ? list : cJSON_GetObjectItem((cJSON *)d, "commands"), from_sbtns, emit, NULL);
}

static int index_of(const cJSON *list, const char *name) {
    int i = 0;
    const cJSON *c = NULL;
    cJSON_ArrayForEach(c, list) {
        const cJSON *n = cJSON_IsString(c) ? c : cJSON_GetObjectItem(c, "name");
        if (!n) n = cJSON_GetObjectItem(c, "command");
        if (n && strcmp(n->valuestring, name) == 0) return i;
        i++;
    }
    return -1;
}

static const char *DEVICES =
    "{\"devices\": ["
    " {\"id\": \"2\", \"name\": \"Sony Blu-ray Player\", \"manufacturer\": \"Sony\", \"model\": \"BDP-S580\", \"type\": \"IR\","
    "  \"commands\": [{\"name\": \"PowerToggle\"}, {\"name\": \"DirectionUp\"}, {\"name\": \"DirectionDown\"}, {\"name\": \"DirectionLeft\"},"
    "   {\"name\": \"DirectionRight\"}, {\"name\": \"Select\"}, {\"name\": \"Return\"}, {\"name\": \"Home\"}, {\"name\": \"TopMenu\"},"
    "   {\"name\": \"Play\"}, {\"name\": \"Pause\"}, {\"name\": \"1\"}, {\"name\": \"Netflix\"}, {\"name\": \"Qriocity\"}]},"
    " {\"id\": \"1\", \"name\": \"Microsoft Xbox One\", \"manufacturer\": \"Microsoft\", \"model\": \"Xbox One\", \"type\": \"IR\","
    "  \"commands\": [{\"name\": \"A\"}, {\"name\": \"OK\"}, {\"name\": \"Back\"}, {\"name\": \"DirectionUp\"}, {\"name\": \"Play\"}]},"
    " {\"id\": \"9\", \"name\": \"Big\", \"type\": \"IR\", \"commands\": []}"
    "]}";

int main(void) {
    printf("[-] Device command meta frames...\n");
    mkdir("/data", 0755);
    mkdir("/data/harmony", 0755);
    mkdir("/data/harmony/config", 0755);
    FILE *fp = fopen("/data/harmony/config/devices.json", "w");
    if (!fp) {
        printf("FAILED: cannot write devices.json\n");
        return 1;
    }
    fputs(DEVICES, fp);
    fclose(fp);
    rf_keymap_invalidate_devices_cache();
    cJSON *root = cJSON_Parse(DEVICES);

    /* 1. Blu-ray, no map: the nav keys reach the commands of their names; Back reaches Return (alias) */
    const cJSON *bd = cJSON_GetObjectItem((cJSON *)device(root, "2"), "commands");
    int n = run(NULL, root, 3, "2", NULL, 0);
    CHECK(n == 1 && g_frames[0][0] == 3 && g_frames[0][1] == 0 && g_frames[0][2] == 14, "one frame: device 3, from 0, 14 commands");
    CHECK(g_frames[0][3] == layout_id("bluray") && g_frames[0][4] == dl_table_id, "layout bluray, the Hub's table id");
    const char *hidden[] = { "DirectionUp", "DirectionDown", "DirectionLeft", "DirectionRight", "Select", "Return" };
    int all_hidden = 1;
    for (int i = 0; i < 6; i++) if (!(meta_of(index_of(bd, hidden[i])) & DL_META_HIDDEN)) all_hidden = 0;
    CHECK(all_hidden, "the d-pad, Select and Return (by Back) are hidden");
    CHECK(!(meta_of(index_of(bd, "Home")) & DL_META_HIDDEN) && !(meta_of(index_of(bd, "Play")) & DL_META_HIDDEN),
          "Home and Play stay");
    CHECK((meta_of(index_of(bd, "Play")) & DL_META_GROUP_MASK) == group_id("playback") &&
          (meta_of(index_of(bd, "TopMenu")) & DL_META_GROUP_MASK) == group_id("menus") &&
          (meta_of(index_of(bd, "1")) & DL_META_GROUP_MASK) == group_id("numbers") &&
          (meta_of(index_of(bd, "Netflix")) & DL_META_GROUP_MASK) == group_id("apps") &&
          (meta_of(index_of(bd, "DirectionUp")) & DL_META_GROUP_MASK) == group_id("nav"),
          "each command's group");

    /* 2. The remote's map sends Exit to Home and Up to Play on this device: those are hidden, and
          DirectionUp, which no key reaches now, comes back */
    cJSON *map = cJSON_Parse("{\"devices\": {\"2\": {\"Exit\": {\"command\": \"Home\"}, \"DirectionUp\": {\"command\": \"Play\"}}}}");
    run(map, root, 3, "2", NULL, 0);
    CHECK((meta_of(index_of(bd, "Home")) & DL_META_HIDDEN) && (meta_of(index_of(bd, "Play")) & DL_META_HIDDEN),
          "keys mapped in the remote map hide their commands");
    CHECK(!(meta_of(index_of(bd, "DirectionUp")) & DL_META_HIDDEN), "a command its key no longer reaches stays");

    /* 3. Xbox: no Select command (its OK is named OK) and no alias: OK stays; Back is hidden */
    const cJSON *xb = cJSON_GetObjectItem((cJSON *)device(root, "1"), "commands");
    run(NULL, root, 0, "1", NULL, 0);
    CHECK(g_frames[0][3] == layout_id("console"), "the Xbox is a console");
    CHECK(!(meta_of(index_of(xb, "OK")) & DL_META_HIDDEN) && (meta_of(index_of(xb, "Back")) & DL_META_HIDDEN),
          "OK, which no key reaches, stays; Back is hidden");
    CHECK((meta_of(index_of(xb, "A")) & DL_META_GROUP_MASK) == group_id("gamepad"), "A is a controller button");

    /* 4. The user's own screen buttons: their order (no layout), the hidden bit by their command */
    cJSON *sb = cJSON_Parse("[{\"label\": \"Up\", \"command\": \"DirectionUp\"}, {\"label\": \"Disc menu\", \"command\": \"TopMenu\"},"
                            " {\"label\": \"Only a label\"}]");
    run(NULL, root, 3, "2", sb, 1);
    CHECK(g_frames[0][3] == DL_KEEP_ORDER && g_frames[0][2] == 3, "screen buttons keep their order");
    CHECK((meta_of(0) & DL_META_HIDDEN) && (meta_of(0) & DL_META_GROUP_MASK) == group_id("nav"), "a screen button for Up is hidden");
    CHECK(!(meta_of(1) & DL_META_HIDDEN) && (meta_of(2) & DL_META_GROUP_MASK) == dl_more_group, "the others stay");

    /* 5. 45 commands: three frames of 20, 20 and 5 */
    cJSON *big = cJSON_CreateArray();
    for (int i = 0; i < 45; i++) {
        char nm[16];
        snprintf(nm, sizeof(nm), "Cmd%d", i);
        cJSON *o = cJSON_CreateObject();
        cJSON_AddStringToObject(o, "name", nm);
        cJSON_AddItemToArray(big, o);
    }
    n = run(NULL, root, 5, "9", big, 0);
    CHECK(n == 3 && g_frames[1][1] == 20 && g_frames[1][2] == 20 && g_frames[2][1] == 40 && g_frames[2][2] == 5,
          "45 commands: frames from 0, 20 and 40");
    CHECK(run(NULL, root, 5, "9", cJSON_GetObjectItem((cJSON *)device(root, "9"), "commands"), 0) == 0, "no commands: no frame");

    cJSON_Delete(big);
    cJSON_Delete(sb);
    cJSON_Delete(map);
    cJSON_Delete(root);
    if (g_fail) {
        printf("FAILED: %d check(s)\n", g_fail);
        return 1;
    }
    printf("[+] Device command meta frames: all checks passed\n");
    return 0;
}
