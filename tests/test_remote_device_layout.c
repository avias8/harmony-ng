/* A device's page on the touchscreen remote (remote_ui_devices.c) with the Hub's layout
 * (RF_MSG_DEVICE_CMD_META): its commands in the layout's groups under their names, the commands
 * on the hardware nav keys left out (back while the keys drive the screen), the selection never on
 * a heading, the Hub's order without a layout or with other tables, and the layout kept across a
 * save and a load of the remote's config. */
#include <stdio.h>
#include <string.h>

#include "remote/remote_state.h"
#include "remote/remote_rf_sync.h"
#include "remote/remote_ui.h"
#include "remote/remote_config.h"
#include "remote/remote_i18n.h"

static int s_fail;
#define CHECK(cond, msg) do { if (!(cond)) { printf("[-] %s\n", msg); s_fail = 1; } else printf("[+] %s\n", msg); } while (0)

static uint8_t s_seq;
static void frame(uint8_t type, const uint8_t *payload) {
    rf_frame_t f;
    memset(&f, 0, sizeof(f));
    f.dev_slot = 1;
    f.msg_type = type;
    f.seq = ++s_seq;
    f.hdr_flag = 0x40 | (f.seq & 0x0F);
    memcpy(f.payload, payload, 25);
    handle_hub_frame_remote(&f);
}

static void cmd(int dev, int idx, int total, const char *name) {
    uint8_t p[25] = { (uint8_t)dev, (uint8_t)idx, (uint8_t)total };
    strncpy((char *)&p[3], name, 22);
    frame(RF_MSG_DEVICE_CMD_CHUNK, p);
}

static int layout_id(const char *id) {
    for (int i = 0; i < dl_layout_count; i++) if (strcmp(dl_layouts[i].id, id) == 0) return i;
    return -1;
}
static uint8_t grp(const char *id) {
    for (int i = 0; i < dl_group_count; i++) if (strcmp(dl_groups[i].id, id) == 0) return (uint8_t)i;
    return DL_GROUP_NONE;
}

static void meta(int dev, int layout, uint8_t table, const uint8_t *m, int n) {
    uint8_t p[25] = { (uint8_t)dev, 0, (uint8_t)n, (uint8_t)layout, table };
    memcpy(&p[5], m, (size_t)n);
    frame(RF_MSG_DEVICE_CMD_META, p);
}

/* "H:Name" for a heading row, the command's name otherwise, joined by '|' */
static const char *rows(void) {
    static char out[512];
    out[0] = '\0';
    int n = browser_item_count();
    for (int i = 0; i < n; i++) {
        const char *h = browser_row_heading(i);
        const rf_dev_cmd_t *c = browser_cmd(i);
        char part[64];
        snprintf(part, sizeof(part), "%s%s%s", i ? "|" : "", h ? "H:" : "", h ? h : (c ? c->name : "?"));
        strncat(out, part, sizeof(out) - strlen(out) - 1);
    }
    return out;
}

static const char *const NAMES[] = { "PowerToggle", "DirectionUp", "Select", "Play", "TopMenu", "Pause", "Mystery" };

int main(void) {
    g_rf_device_count = 2;
    snprintf(g_rf_devices[0].id, sizeof(g_rf_devices[0].id), "2");
    snprintf(g_rf_devices[0].name, sizeof(g_rf_devices[0].name), "Blu-ray");
    snprintf(g_rf_devices[1].id, sizeof(g_rf_devices[1].id), "4");
    snprintf(g_rf_devices[1].name, sizeof(g_rf_devices[1].name), "Receiver");
    for (int i = 0; i < 7; i++) cmd(0, i, 7, NAMES[i]);
    cmd(1, 0, 1, "VolumeUp");
    g_physical_nav_enabled = false;
    g_language = REMOTE_LANG_EN;

    printf("[-] without a layout\n");
    open_device_from_card(0);
    CHECK(strcmp(rows(), "PowerToggle|DirectionUp|Select|Play|TopMenu|Pause|Mystery") == 0, "the Hub's order, no headings");
    CHECK(g_browse_sel == 0, "the first command is selected");

    printf("[-] with the layout\n");
    uint8_t m[7] = { grp("power"), (uint8_t)(grp("nav") | DL_META_HIDDEN), (uint8_t)(grp("nav") | DL_META_HIDDEN),
                     grp("playback"), grp("menus"), grp("playback"), DL_GROUP_NONE };
    meta(0, layout_id("bluray"), dl_table_id, m, 7);
    CHECK(g_rf_dev_layout[0] == layout_id("bluray"), "the layout is kept");
    CHECK(strcmp(rows(), "H:Playback|Play|Pause|H:Menus|TopMenu|H:Power|PowerToggle|H:More|Mystery") == 0,
          "groups in the Blu-ray order, nav commands left out, an unknown group under More");
    render_device_browser_view();
    CHECK(browser_cmd(g_browse_sel) != NULL && strcmp(browser_cmd(g_browse_sel)->name, "Play") == 0,
          "drawing moves the selection off a heading");

    open_device_from_card(0);
    CHECK(g_browse_sel == 1, "opening the device selects its first command, not the heading");
    device_browser_move(1);
    CHECK(g_browse_sel == 2, "down: Pause");
    device_browser_move(1);
    CHECK(g_browse_sel == 4, "down again skips the Menus heading");
    device_browser_move(-1);
    CHECK(g_browse_sel == 2, "up comes back over it");
    g_browse_sel = 8;
    device_browser_move(1);
    CHECK(g_browse_sel == 1, "down from the last command wraps past the first heading");
    device_browser_activate(0);
    CHECK(g_browse_sel == 1 && g_current_view == VIEW_DEVICE_BROWSER, "tapping a heading does nothing");

    g_language = REMOTE_LANG_DE;
    CHECK(strcmp(browser_row_heading(0), "Wiedergabe") == 0, "headings in the remote's language");
    g_language = REMOTE_LANG_EN;

    printf("[-] keys driving the screen\n");
    g_physical_nav_enabled = true;
    CHECK(strcmp(rows(), "H:Playback|Play|Pause|H:Menus|TopMenu|H:Navigation|DirectionUp|Select|H:Power|PowerToggle|H:More|Mystery") == 0,
          "with physical navigation on, the nav commands are back");
    g_physical_nav_enabled = false;

    printf("[-] save and load\n");
    save_rf_config();
    g_rf_dev_cmd_count = 0;
    reset_rf_dev_layouts();
    load_rf_config();
    g_browse_dev = -1;
    open_device_from_card(0);
    CHECK(strcmp(rows(), "H:Playback|Play|Pause|H:Menus|TopMenu|H:Power|PowerToggle|H:More|Mystery") == 0,
          "the layout and the hidden commands survive a restart");

    printf("[-] other tables\n");
    meta(0, layout_id("bluray"), (uint8_t)~dl_table_id, m, 7);
    CHECK(g_rf_dev_layout[0] == DL_KEEP_ORDER && strcmp(rows(), "PowerToggle|Play|TopMenu|Pause|Mystery") == 0,
          "a Hub with other tables: its order, the hidden commands still left out");

    printf("[-] the user's own buttons\n");
    meta(0, DL_KEEP_ORDER, dl_table_id, m, 7);
    CHECK(strcmp(rows(), "PowerToggle|Play|TopMenu|Pause|Mystery") == 0, "screen buttons: their order, no headings");

    printf("[-] a new push\n");
    uint8_t clr[25] = { 0x00, 1, 0, 0 };
    frame(RF_MSG_CONFIG_END, clr); /* phase 0: clear */
    CHECK(g_rf_dev_layout[0] == DL_KEEP_ORDER && g_rf_dev_cmd_count == 0, "a config push starts with no layouts");

    printf("[-] names as the page shows them\n");
    {
        static const char *const cases[][2] = {
            { "VolumeDown", "Volume Down" }, { "CinemaMaster", "Cinema Master" }, { "HDMIInput", "HDMI Input" },
            { "Input2", "Input 2" }, { "3D", "3D" }, { "2Ch/Multi", "2Ch/Multi" }, { "eARC", "eARC" },
            { "iPhone", "iPhone" }, { "HDR", "HDR" }, { "Power_Off", "Power Off" }, { "Mute", "Mute" },
        };
        bool ok = true;
        for (size_t i = 0; i < sizeof(cases) / sizeof(cases[0]); i++) {
            char out[64];
            browser_label(cases[i][0], out, sizeof(out));
            if (strcmp(out, cases[i][1]) != 0) { printf("    %s -> \"%s\", not \"%s\"\n", cases[i][0], out, cases[i][1]); ok = false; }
        }
        CHECK(ok, "words run together are spaced; acronyms, digits and a lone lower-case letter stay");
    }

    printf("[-] the number keys as a keypad, two commands to a line\n");
    {
        static const char *const KEYS[] = { "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "Play", "Pause", "FrontSurroundMovieMode" };
        g_rf_device_count = 3;
        snprintf(g_rf_devices[2].id, sizeof(g_rf_devices[2].id), "7");
        snprintf(g_rf_devices[2].name, sizeof(g_rf_devices[2].name), "Player");
        uint8_t km[13];
        for (int i = 0; i < 13; i++) {
            cmd(2, i, 13, KEYS[i]);
            km[i] = i < 10 ? grp("numbers") : grp("playback");
        }
        meta(2, layout_id("bluray"), dl_table_id, km, 13);
        g_current_view = VIEW_DEVICE_BROWSER;
        g_browse_dev = -1;
        open_device_from_card(2);
        CHECK(strcmp(rows(), "H:Playback|Play|Pause|FrontSurroundMovieMode|H:Numbers|1|2|3|4|5|6|7|8|9|0") == 0,
              "1 to 9, then 0");
        int t1, t2, t3, tl, tot;
        browser_item_y(1, &t1, NULL, &tot);     /* Play */
        browser_item_y(2, &t2, NULL, NULL);    /* Pause */
        browser_item_y(3, &t3, NULL, NULL);    /* the long one */
        CHECK(t1 == t2 && t3 > t1, "two short commands share a line, a long one takes its own");
        int r1, r3, r4, r7;
        browser_item_y(5, &r1, NULL, NULL);    /* 1 */
        browser_item_y(7, &r3, NULL, NULL);    /* 3 */
        browser_item_y(8, &r4, NULL, NULL);    /* 4 */
        browser_item_y(14, &r7, NULL, NULL);   /* 0 */
        browser_item_y(14, NULL, &tl, NULL);
        CHECK(r1 == r3 && r4 > r3 && r7 > r4 && tl == tot, "three number keys to a line, 0 on the last");
        /* a tap lands on the command drawn there: the right half of Play's line is Pause */
        CHECK(browser_item_at(FB_WIDTH / 4, t1 + 5) == 1 && browser_item_at(FB_WIDTH * 3 / 4, t1 + 5) == 2,
              "a tap on either half of a line picks its command");
        CHECK(browser_item_at(FB_WIDTH * 3 / 4, t3 + 5) == 3, "a tap anywhere on a whole-line command picks it");
    }

    if (s_fail) {
        printf("FAILED\n");
        return 1;
    }
    printf("[+] Device page layouts: all checks passed\n");
    return 0;
}
