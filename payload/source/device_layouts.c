/* Matching rules of docs/device_layouts.json; the tables are in device_layouts_data.c */
#include "device_layouts.h"

#include <ctype.h>
#include <stddef.h>

static int lc(int c) { return tolower((unsigned char)c); }

/* A '[...]' set at p (after the '['): whether c is in it; *end gets the char after ']' */
static bool set_match(const char *p, int c, const char **end) {
    bool neg = (*p == '!' || *p == '^');
    if (neg) p++;
    bool in = false;
    bool first = true;
    while (*p && (*p != ']' || first)) {
        first = false;
        int a = lc(*p);
        if (p[1] == '-' && p[2] && p[2] != ']') {
            int b = lc(p[2]);
            if (c >= a && c <= b) in = true;
            p += 3;
        } else {
            if (c == a) in = true;
            p++;
        }
    }
    if (*p != ']') { /* no closing bracket: '[' is a plain character */
        *end = NULL;
        return false;
    }
    *end = p + 1;
    return in != neg;
}

bool dl_glob(const char *g, const char *s) {
    if (!g || !s) return false;
    const char *star_g = NULL, *star_s = NULL;
    while (*s) {
        if (*g == '*') {
            star_g = ++g;
            star_s = s;
            continue;
        }
        if (*g == '[') {
            const char *end = NULL;
            bool m = set_match(g + 1, lc(*s), &end);
            if (end) {
                if (m) {
                    g = end;
                    s++;
                    continue;
                }
                goto backtrack;
            }
            /* unclosed: a literal '[' */
        }
        if (*g && (*g == '?' || lc(*g) == lc(*s))) {
            g++;
            s++;
            continue;
        }
    backtrack:
        if (!star_g) return false;
        g = star_g;
        s = ++star_s;
    }
    while (*g == '*') g++;
    return *g == '\0';
}

static bool field_ok(const char *glob, const char *value) {
    if (!glob) return true;
    return dl_glob(glob, value ? value : "");
}

static bool item_ok(const dl_match_t *m, const dl_device_t *d) {
    if (!field_ok(m->type, d->type) || !field_ok(m->manufacturer, d->manufacturer) ||
        !field_ok(m->model, d->model) || !field_ok(m->name, d->name)) return false;
    if (m->commands_any) {
        bool any = false;
        for (int i = 0; m->commands_any[i] && !any; i++)
            any = d->has_command && d->has_command(d->ctx, m->commands_any[i]);
        if (!any) return false;
    }
    if (m->commands_all) {
        for (int i = 0; m->commands_all[i]; i++)
            if (!d->has_command || !d->has_command(d->ctx, m->commands_all[i])) return false;
    }
    return true;
}

int dl_classify(const dl_device_t *d) {
    for (int l = 0; l < dl_layout_count; l++) {
        if (dl_layouts[l].match_count == 0) return l;
        for (int i = 0; i < dl_layouts[l].match_count; i++)
            if (item_ok(&dl_layouts[l].match[i], d)) return l;
    }
    return dl_layout_count - 1;
}

int dl_group_of(const char *command) {
    if (!command || !command[0]) return dl_more_group;
    for (int i = 0; i < dl_cmd_rule_count; i++)
        if (dl_glob(dl_cmd_rules[i].glob, command)) return dl_cmd_rules[i].group;
    return dl_more_group;
}

int dl_group_rank(int layout, int group) {
    if (layout < 0 || layout >= dl_layout_count || group < 0 || group >= dl_group_count) return dl_group_count;
    for (int i = 0; i < dl_group_count; i++)
        if (dl_layouts[layout].order[i] == group) return i;
    return dl_group_count;
}

const char *dl_group_label(int group, int lang) {
    if (group < 0 || group >= dl_group_count) return "";
    if (lang < 0 || lang >= DL_LANG_COUNT) lang = 0;
    const char *s = dl_groups[group].label[lang];
    return (s && s[0]) ? s : dl_groups[group].label[0];
}
