/* What a remote input plugin's keys do before anyone maps them (hub_btstack/bt_input_defaults.h,
 * docs/API.md 6.2d): with the ps3-bd-remote manifest, in activities of different devices. */
#define _GNU_SOURCE
#define TEST_DIR "/tmp/hng_bt_input_defaults_test"
#define HARMONY_PLUGINS_RUN_DIR TEST_DIR
#define INPUT_PLUGINS_DIR TEST_DIR "/plugins"
#define SLOT_MAP_FMT TEST_DIR "/remote_slot%d_map.json"
#define DEVICES_FILE TEST_DIR "/devices.json"
#define ACTIVITIES_FILE TEST_DIR "/activities.json"
#include <unistd.h>
#include "../payload/source/hub_btstack/bt_input_defaults.h"

static int s_fail;
static cJSON *s_manifest;
static bool s_ps3_codes = true;

static int code_of(const char *btn) {
    const cJSON *k;
    if (!s_ps3_codes) return -1;
    cJSON_ArrayForEach(k, cJSON_GetObjectItemCaseSensitive(cJSON_GetObjectItemCaseSensitive(s_manifest, "remote_definition"), "buttons"))
        if (strcmp(k->valuestring, btn) == 0) return (int)strtol(k->string, NULL, 16);
    return -1;
}

static void put(const char *path, const char *text) {
    char tmp[256];
    snprintf(tmp, sizeof(tmp), "%s.new", path); /* another inode, as the Hub's saves */
    FILE *f = fopen(tmp, "w");
    if (!f || fputs(text, f) < 0) exit(2);
    fclose(f);
    rename(tmp, path);
}

/* want: "<device> <command>", or "" for nothing */
static void expect(const char *act, const char *btn, const char *want, const char *why) {
    char got[128] = "";
    const cJSON *b = input_default_binding(btn, act, code_of);
    if (b) snprintf(got, sizeof(got), "%s %s", id_str(b, "deviceId"), id_str(b, "command"));
    bool ok = strcmp(got, want) == 0;
    printf("%s activity %s, %s: \"%s\"%s%s (%s)\n", ok ? "  ok " : "[-] FAIL", act, btn, got, ok ? "" : ", want ", ok ? "" : want, why);
    if (!ok) s_fail = 1;
}

#define ARROWS "{\"name\":\"DirectionUp\"},{\"name\":\"DirectionDown\"},{\"name\":\"DirectionLeft\"},{\"name\":\"DirectionRight\"},{\"name\":\"Select\"}"
#define NUMBERS "{\"name\":\"Number1\"},{\"name\":\"Number2\"},{\"name\":\"Number3\"},{\"name\":\"Red\"},{\"name\":\"Green\"},{\"name\":\"Info\"},{\"name\":\"Play\"},{\"name\":\"Pause\"},{\"name\":\"Stop\"}"

int main(int argc, char **argv) {
    char path[256];
    if (argc < 2) return 2;
    if (system("rm -rf " TEST_DIR " && mkdir -p " TEST_DIR "/plugins/ps3-bd-remote")) return 2;
    s_manifest = id_load(argv[1]);
    remote_input_t p;
    if (!s_manifest || !remote_input_parse(s_manifest, &p)) return 2;
    char *text = cJSON_Print(s_manifest);
    put(TEST_DIR "/plugins/ps3-bd-remote/manifest.json", text);
    cJSON_free(text);

    /* 1 TV, 2 receiver (with arrows), 3 Apple TV, 4 PlayStation 3, 5 a lamp, 6 a set-top box */
    put(DEVICES_FILE, "{\"devices\":["
        "{\"id\":\"1\",\"type\":\"Television\",\"commands\":[" ARROWS "," NUMBERS ",{\"name\":\"Back\"},{\"name\":\"VolumeUp\"},{\"name\":\"InputHdmi1\"},{\"name\":\"InputHdmi2\"}]},"
        "{\"id\":\"2\",\"type\":\"denonavr\",\"commands\":[" ARROWS ",{\"name\":\"VolumeUp\"},{\"name\":\"InputGame\"},{\"name\":\"InputCD\"}]},"
        "{\"id\":3,\"type\":\"appletv\",\"commands\":[" ARROWS ",{\"id\":\"c9\",\"name\":\"Back\",\"transport\":\"plugin\",\"plugin\":\"apple-tv\"},{\"name\":\"Home\"},{\"name\":\"Play\"},{\"name\":\"SkipBackward\"},{\"name\":\"VolumeUp\"}]},"
        "{\"id\":\"4\",\"type\":\"ps3\",\"commands\":[{\"name\":\"DirectionUp\",\"keyCode\":\"PS3:54\"},{\"name\":\"Circle\",\"keyCode\":\"ps3:5d\"},{\"name\":\"Blu\",\"keyCode\":\"PS3:80\"}]},"
        "{\"id\":\"5\",\"type\":\"HomeAssistant\",\"commands\":[{\"name\":\"Up\"},{\"name\":\"Blue\"}]},"
        "{\"id\":\"6\",\"type\":\"HTTP\",\"commands\":[" ARROWS "," NUMBERS "]}]}");
    put(ACTIVITIES_FILE, "{\"activities\":["
        "{\"id\":\"10\",\"deviceIds\":[\"1\",\"2\",\"3\",\"5\"]},"
        "{\"id\":11,\"deviceIds\":[1]},"
        "{\"id\":\"12\",\"deviceIds\":[\"1\",\"2\",\"4\"]},"
        "{\"id\":\"13\",\"deviceIds\":[\"5\",\"99\"]},"
        "{\"id\":\"14\",\"deviceIds\":[\"3\",\"1\",\"6\"]}]}");

    expect("10", "up", "", "no remote plugin runs");
    put(CLASSIC_OWNER_PATH, "ps3-bd-remote");

    expect("10", "up", "3 DirectionUp", "the source, not the TV or the receiver before it");
    expect("10", "back", "3 Back", "the second name of the list");
    const cJSON *b = input_default_binding("back", "10", code_of);
    if (!b || strcmp(id_str(b, "commandId"), "c9") || strcmp(id_str(b, "plugin"), "apple-tv") || strcmp(id_str(b, "transport"), "plugin")) {
        printf("[-] FAIL: the command goes with its id, transport and plugin\n");
        s_fail = 1;
    }
    expect("10", "stepback", "3 SkipBackward", "a later name of the list");
    expect("10", "1", "", "a digit never goes to the TV behind the source");
    expect("10", "blue", "", "a Home Assistant device gets no default key");
    expect("11", "1", "1 Number1", "a TV alone is the main device");
    expect("11", "nokey", "", "a button the plugin does not have");
    expect("13", "up", "", "no device to control");
    expect("77", "up", "", "an activity that is gone");
    expect("-1", "up", "", "no activity runs");

    expect("12", "up", "4 DirectionUp", "a PS3 in the activity gets the key's own code");
    expect("12", "blue", "4 Blu", "whatever the command is called");
    s_ps3_codes = false;
    put(CLASSIC_OWNER_PATH, "ps3-bd-remote\n"); /* another plugin version starts */
    expect("12", "blue", "", "another remote's codes are no PS3 codes");
    expect("12", "back", "4 Circle", "its names still work on the PS3");
    s_ps3_codes = true;
    put(CLASSIC_OWNER_PATH, "ps3-bd-remote");

    /* a Harmony remote's map says which device takes the key */
    expect("14", "play", "6 Play", "two sources: the one with more of the keys");
    put(TEST_DIR "/remote_slot2_map.json", "{\"activities\":{"
        "\"14\":{\"Play\":{\"action\":\"device_cmd\",\"deviceId\":\"3\",\"command\":\"Play\"},"
               "\"Stop\":{\"action\":\"layer_toggle\"},"
               "\"Red\":{\"action\":\"device_cmd\",\"deviceId\":\"2\",\"command\":\"VolumeUp\"}},"
        "\"-1\":{\"Info\":{\"deviceId\":\"1\",\"command\":\"Info\"}}}}");
    expect("14", "play", "3 Play", "as on the Harmony remote, read when the map is saved");
    expect("14", "stop", "6 Stop", "a key with no device command there: the main device");
    expect("14", "red", "6 Red", "not to a device outside the activity");
    expect("14", "display", "1 Info", "the map's fallback entry counts too");

    /* volume keys, which this remote does not have */
    cJSON *def = cJSON_GetObjectItemCaseSensitive(cJSON_GetObjectItemCaseSensitive(s_manifest, "remote_definition"), "default_bindings");
    cJSON_ReplaceItemInObjectCaseSensitive(def, "l1", cJSON_Parse("[\"VolumeUp\"]"));
    text = cJSON_Print(s_manifest);
    put(TEST_DIR "/plugins/ps3-bd-remote/manifest.json", text);
    cJSON_free(text);
    expect("10", "l1", "2 VolumeUp", "volume goes to the receiver");
    expect("14", "l1", "1 VolumeUp", "without one, to the TV before the source");

    /* what the Hub refuses to install */
    static const char *const bad[] = { "[]", "{\"nokey\":[\"Up\"]}", "{\"up\":[]}", "{\"up\":\"Up\"}", "{\"up\":[\"\"]}", "{\"up\":[1]}",
        "{\"up\":[\"1\",\"2\",\"3\",\"4\",\"5\",\"6\",\"7\",\"8\",\"9\"]}", "{\"up\":[\"1234567890123456789012345678901234567890123456789\"]}" };
    cJSON *rd = cJSON_GetObjectItemCaseSensitive(s_manifest, "remote_definition");
    for (size_t i = 0; i < sizeof(bad) / sizeof(bad[0]); i++) {
        cJSON_ReplaceItemInObjectCaseSensitive(rd, "default_bindings", cJSON_Parse(bad[i]));
        if (remote_input_parse(s_manifest, &p)) { printf("[-] FAIL: default_bindings %s is refused\n", bad[i]); s_fail = 1; }
    }
    cJSON_DeleteItemFromObjectCaseSensitive(rd, "default_bindings");
    if (!remote_input_parse(s_manifest, &p)) { printf("[-] FAIL: default_bindings is optional\n"); s_fail = 1; }

    snprintf(path, sizeof(path), "rm -rf %s", TEST_DIR);
    if (system(path)) return 2;
    cJSON_Delete(s_manifest);
    printf(s_fail ? "remote plugin defaults: FAILED\n" : "all remote plugin default checks passed\n");
    return s_fail;
}
