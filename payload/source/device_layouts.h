/* Per-device control layouts (docs/device_layouts.json), shared by hub_rf and remote_ui.
 *
 * The Hub picks a device's layout (dl_classify()) and each command's group (dl_group_of()) and
 * sends both with a hidden bit to the remote (RF_MSG_DEVICE_CMD_META). The remote draws the
 * device's commands in groups, in the layout's order (dl_layouts[].order), under the group's name.
 * The tables come from tools/gen_device_layouts.py (device_layouts_data.c). */
#ifndef DEVICE_LAYOUTS_H
#define DEVICE_LAYOUTS_H

#include <stdbool.h>
#include <stdint.h>

#define DL_LANG_COUNT 6       /* en, de, fr, nl, es, it: remote_lang_t's order */
#define DL_KEEP_ORDER 0xFF    /* layout byte: the user's own list (screen buttons), in its order */
#define DL_GROUP_NONE 0x1F    /* group bits: no group known */
#define DL_META_HIDDEN 0x80   /* a hardware nav key reaches this command: not in the list */
#define DL_META_GROUP_MASK 0x1F

typedef struct {
    const char *id;
    const char *label[DL_LANG_COUNT];
} dl_group_t;

typedef struct {
    const char *glob;
    uint8_t group;
} dl_cmd_rule_t;

/* All of the fields given must match (globs, case ignored); commands_any: one of these
 * commands exists, commands_all: every one does (both lists end in NULL) */
typedef struct {
    const char *type, *manufacturer, *model, *name;
    const char *const *commands_any;
    const char *const *commands_all;
} dl_match_t;

typedef struct {
    const char *id;
    const char *label;
    const dl_match_t *match; /* any of; none: matches every device */
    int match_count;
    const uint8_t *order;    /* every group index once, in the order the layout shows them */
} dl_layout_t;

typedef struct {
    const char *type, *manufacturer, *model, *name; /* NULL or "" when not set */
    /* whether the device has a command whose name matches this glob */
    bool (*has_command)(void *ctx, const char *glob);
    void *ctx;
} dl_device_t;

extern const uint8_t dl_table_id;
extern const int dl_group_count, dl_layout_count, dl_more_group, dl_cmd_rule_count;
extern const dl_group_t dl_groups[];
extern const dl_cmd_rule_t dl_cmd_rules[];
extern const dl_layout_t dl_layouts[];

/* '*', '?' and '[set]' (ranges, '!' or '^' negates), letters in either case */
bool dl_glob(const char *glob, const char *s);
/* The first layout the device matches (the last one matches every device) */
int dl_classify(const dl_device_t *dev);
/* The group of a command name: the first rule that matches, else "more" */
int dl_group_of(const char *command);
/* Where the group comes in the layout: 0 first; a group or layout not known goes last */
int dl_group_rank(int layout, int group);
/* The group's name in a language (0 = English, used when the language has none) */
const char *dl_group_label(int group, int lang);

#endif
