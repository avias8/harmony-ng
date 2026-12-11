/* docs/device_layouts.json rules (device_layouts.c): globs, the layout a device gets, the group of
 * a command, a layout's group order and the group names. Devices like a real home theatre's. */
#include <stdio.h>
#include <string.h>
#include <strings.h>
#include "device_layouts.h"

static int g_fail = 0;
#define CHECK(c, msg) do { if (c) printf("  PASS %s\n", msg); else { printf("  FAIL %s\n", msg); g_fail++; } } while (0)

static int layout_id(const char *id) {
    for (int i = 0; i < dl_layout_count; i++) if (strcmp(dl_layouts[i].id, id) == 0) return i;
    return -1;
}
static int group_id(const char *id) {
    for (int i = 0; i < dl_group_count; i++) if (strcmp(dl_groups[i].id, id) == 0) return i;
    return -1;
}

typedef struct { const char *const *cmds; } cmds_t;
static bool has_cmd(void *ctx, const char *glob) {
    for (const char *const *c = ((cmds_t *)ctx)->cmds; *c; c++) if (dl_glob(glob, *c)) return true;
    return false;
}

static const char *classify(const char *type, const char *mfr, const char *model, const char *name,
                            const char *const *cmds) {
    cmds_t ctx = { cmds };
    dl_device_t d = { type, mfr, model, name, has_cmd, &ctx };
    return dl_layouts[dl_classify(&d)].id;
}

int main(void) {
    printf("[-] Device layouts...\n");
    CHECK(dl_glob("Power*", "PowerOn") && dl_glob("power*", "POWERTOGGLE") && !dl_glob("Power*", "Pow"), "glob: star, case ignored");
    CHECK(dl_glob("[0-9]", "7") && !dl_glob("[0-9]", "77") && !dl_glob("[0-9]", "A"), "glob: a range is one character");
    CHECK(dl_glob("[LR][123]", "R2") && !dl_glob("[LR][123]", "R4"), "glob: two sets");
    CHECK(dl_glob("*Rec*ver*", "Reciever") && dl_glob("*Rec*ver*", "Sony Receiver") && !dl_glob("*Rec*iver*", "Reciever"), "glob: stars backtrack");
    CHECK(dl_glob("[!0-9]", "x") && !dl_glob("[!0-9]", "5"), "glob: negated set");
    CHECK(dl_glob("Play/Pause", "play/pause") && dl_glob(".", ".") && !dl_glob(".", "x"), "glob: plain characters");
    CHECK(dl_glob("a[b", "a[b") && !dl_glob("a[b", "ab"), "glob: an unclosed '[' is itself");
    CHECK(dl_glob("A?C", "abc") && !dl_glob("A?C", "ac"), "glob: '?' is one character");

    static const char *const bd[] = { "Play", "Pause", "TopMenu", "PopUp", "DirectionUp", "Select", "Return", 0 };
    static const char *const avr[] = { "VolumeUp", "InputTv", "FrontSurround", "PureDirect", "Select", 0 };
    static const char *const proj[] = { "PictureMode", "LightMode", "Source", 0 };
    static const char *const ps3[] = { "Triangle", "TopMenu", "PopUpMenu", 0 };
    static const char *const xbox[] = { "A", "B", "OK", "Back", 0 };
    static const char *const atv[] = { "Menu", "Select", "Home", 0 };
    static const char *const plain[] = { "Button1", 0 };
    static const char *const tvset[] = { "ChannelUp", "VolumeUp", "InputHdmi1", 0 };
    static const char *const none[] = { 0 };
    CHECK(strcmp(classify("IR", "Sony", "BDP-S580", "Sony Blu-ray Player", bd), "bluray") == 0, "a Blu-ray player is bluray");
    CHECK(strcmp(classify("IR", "Sony", "STR-AN1000", "Reciever", avr), "avr") == 0, "a receiver (misspelt name) is avr");
    CHECK(strcmp(classify("IR", "Denon", "X1700", "Living room", avr), "avr") == 0, "sound field commands make an avr");
    CHECK(strcmp(classify("IR", "BenQ", "HT3550", "BenQ Projector", proj), "projector") == 0, "a projector is projector");
    CHECK(strcmp(classify("IR", "Sony", "Playstation 3", "Sony PS3", ps3), "console") == 0, "a PS3 is a console, not a disc player");
    CHECK(strcmp(classify("IR", "Microsoft", "Xbox One", "Microsoft Xbox One", xbox), "console") == 0, "an Xbox is a console");
    CHECK(strcmp(classify("IR", "Apple", "Apple TV (4K / 4th generation)", "Apple TV", atv), "appletv") == 0, "an IR Apple TV is appletv");
    CHECK(strcmp(classify("plugin:apple-tv", "Apple", "Apple TV 4K", "Apple TV (network)", atv), "appletv") == 0, "the Companion Apple TV is appletv");
    CHECK(strcmp(classify("plugin:roku", "", "", "Bedroom", none), "streamer") == 0, "a Roku plugin is a streamer");
    CHECK(strcmp(classify("IR", "LG", "OLED55", "LG OLED", tvset), "tv") == 0, "channels and volume make a tv");
    CHECK(strcmp(classify("Generic", "", "", "Matter buttons", plain), "generic") == 0, "anything else is generic");
    CHECK(strcmp(classify(NULL, NULL, NULL, NULL, none), "generic") == 0, "a device with nothing set is generic");

    CHECK(dl_group_of("PowerOn") == group_id("power") && dl_group_of("Standby") == group_id("power"), "power commands");
    CHECK(dl_group_of("DirectionLeft") == group_id("nav") && dl_group_of("Return") == group_id("nav"), "nav commands");
    CHECK(dl_group_of("TopMenu") == group_id("menus") && dl_group_of("PopUp") == group_id("menus"), "disc menus");
    CHECK(dl_group_of("FrontSurround") == group_id("sound") && dl_group_of("SoundField2") == group_id("sound"), "sound fields");
    CHECK(dl_group_of("InputBd/Dvd") == group_id("inputs") && dl_group_of("Source") == group_id("inputs"), "inputs");
    CHECK(dl_group_of("7") == group_id("numbers") && dl_group_of("Number7") == group_id("numbers"), "numbers");
    CHECK(dl_group_of("L2") == group_id("gamepad") && dl_group_of("Triangle") == group_id("gamepad"), "controller buttons");
    CHECK(dl_group_of("SelectButton") == group_id("gamepad") && dl_group_of("Select") == group_id("nav"), "SelectButton is not Select");
    CHECK(dl_group_of("Qriocity") == group_id("apps"), "apps");
    CHECK(dl_group_of("Pair") == dl_more_group && dl_group_of("") == dl_more_group && dl_group_of(NULL) == dl_more_group, "the rest is more");

    int l = layout_id("avr");
    CHECK(dl_group_rank(l, group_id("volume")) == 0 && dl_group_rank(l, group_id("sound")) == 1, "avr: volume, then sound");
    CHECK(dl_group_rank(l, group_id("more")) < dl_group_count && dl_group_rank(l, group_id("gamepad")) < dl_group_count,
          "avr: every group has a place, listed or not");
    int seen[32] = {0}, dup = 0;
    for (int i = 0; i < dl_layout_count; i++) {
        memset(seen, 0, sizeof(seen));
        for (int r = 0; r < dl_group_count; r++) if (seen[dl_layouts[i].order[r]]++) dup = 1;
    }
    CHECK(!dup, "every layout orders each group once");
    CHECK(dl_group_rank(-1, 0) == dl_group_count && dl_group_rank(0, 99) == dl_group_count, "unknown layout or group goes last");
    CHECK(strcmp(dl_group_label(group_id("sound"), 0), "Sound") == 0 && strcmp(dl_group_label(group_id("sound"), 1), "Klang") == 0,
          "group names in English and German");
    CHECK(strcmp(dl_group_label(group_id("sound"), 42), "Sound") == 0 && dl_group_label(99, 0)[0] == '\0', "bad language or group");
    CHECK(dl_group_count <= DL_GROUP_NONE && dl_layout_count < DL_KEEP_ORDER, "groups and layouts fit the radio's bits");

    if (g_fail) {
        printf("FAILED: %d check(s)\n", g_fail);
        return 1;
    }
    printf("[+] Device layouts: all checks passed\n");
    return 0;
}
