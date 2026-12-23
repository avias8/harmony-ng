/* The view mode's keypad (remote_plugin_view.c): a code typed with the arrows and OK, and by
 * touch, on a remote without number keys. Drawing is stubbed; what was drawn is counted. */
#include <stdio.h>
#include <string.h>

#include "../payload/source/remote/remote_plugin_view.c"

remote_lang_t g_language;
theme_t g_theme; /* g_font_main and g_font_title point into it; nothing reads them here */
static int cells;

void ui_panel_heading(const char *t) { (void)t; }
void ui_label(int x, int y, int w, int h, const char *t, const font_aa_t *f, uint16_t c, bool center) {
    (void)x; (void)y; (void)w; (void)h; (void)t; (void)f; (void)c; (void)center;
}
void ui_row(int x, int y, int w, int h, bool focused, bool pressed, bool divider) {
    (void)x; (void)y; (void)w; (void)h; (void)focused; (void)pressed; (void)divider;
}
void ui_key(int x, int y, int w, int h, bool focused, bool pressed) {
    (void)x; (void)y; (void)w; (void)h; (void)focused; (void)pressed;
}
void ui_cell(int x, int y, int w, int h, bool focused, bool pressed) {
    (void)focused; (void)pressed;
    if (x < 0 || y < 0 || x + w > FB_WIDTH || y + h > FB_HEIGHT) cells = -1000;
    cells++;
}
void ui_progress(int y, int value, uint16_t color) { (void)y; (void)value; (void)color; }
bool ui_panel_pressed(int x, int y, int w, int h) { (void)x; (void)y; (void)w; (void)h; return false; }
int fb_text_width_aa(const char *t, const font_aa_t *f) { (void)t; (void)f; return 0; }
bool remote_lang_is_rtl(void) { return false; }

static int failures;
#define CHECK(c) do { if (!(c)) { fprintf(stderr, "FAIL %s:%d: %s\n", __FILE__, __LINE__, #c); failures++; } } while (0)

static char ev[256];
static void key(int code) { rview_key(code, ev, sizeof(ev)); }
enum { UP = 103, LEFT = 105, RIGHT = 106, DOWN = 108, OK = 352 };

int main(void) {
    const char *view = "{\"title\":\"t\",\"items\":[{\"type\":\"text\",\"text\":\"h\"},"
                       "{\"type\":\"pin\",\"id\":\"pin\",\"digits\":6},{\"type\":\"button\",\"id\":\"cancel\",\"label\":\"c\"}],"
                       "\"focus\":\"pin\"}";
    CHECK(rview_set("/nonexistent", "en", view, strlen(view)));
    rview_draw();
    CHECK(cells == 6 + 12); /* the boxes and the keypad, all on the screen */

    key(OK);                /* 1 */
    key(RIGHT); key(OK);    /* 2 */
    key(DOWN); key(OK);     /* 5 */
    key(LEFT); key(LEFT); key(OK); /* wraps along the row: 6 */
    key(DOWN); key(DOWN); key(LEFT); key(LEFT); key(OK); /* delete */
    CHECK(strcmp(s_v.pin, "125") == 0);
    key(RIGHT); key(RIGHT); key(OK); /* OK sends a short code */
    CHECK(strstr(ev, "\"event\":\"pin\"") && strstr(ev, "\"value\":\"125\"") && !s_v.pin[0]);
    key(OK);                /* nothing typed: nothing sent */
    CHECK(!ev[0]);
    key(DOWN);              /* past the last row: the button, and no keypad */
    cells = 0;
    rview_draw();
    CHECK(cells == 6);
    key(OK);
    CHECK(strstr(ev, "\"id\":\"cancel\""));
    key(UP);                /* back onto the keypad's last row: 0 */
    key(OK);
    CHECK(strcmp(s_v.pin, "0") == 0);

    /* touch: the middle of cell 8 ("9"); the sixth digit sends the code by itself */
    int px, py;
    for (int i = 0; i < 5; i++) {
        pad_rect(item_y(1), 8, &px, &py);
        CHECK(rview_tap(px + PAD_W / 2, py + PAD_H / 2, ev, sizeof(ev)) == 1);
    }
    CHECK(strstr(ev, "\"value\":\"099999\""));

    /* the app sends the view again: the digits go, the keypad's place stays */
    key(RIGHT);
    int sel = s_v.sel;
    CHECK(rview_set("/nonexistent", "en", view, strlen(view)) && s_v.sel == sel);
    rview_clear();
    if (failures) return 1;
    printf("test_remote_plugin_view: all passed\n");
    return 0;
}
