#ifndef HARMONY_REMOTE_TRANSITION_H
#define HARMONY_REMOTE_TRANSITION_H

#include <stdbool.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* The status bar stays anchored. A destination travels above its parent,
 * the gesture pad comes up from its handle, and shortcuts crossfade. */
typedef enum {
    TRANSITION_NONE = 0, TRANSITION_PUSH, TRANSITION_POP, TRANSITION_FADE,
    TRANSITION_RISE, TRANSITION_LOWER
} transition_t;

/* Where a screen sits: its section (home, devices, Settings) and its depth in it */
typedef struct {
    int section;
    int depth;
    int id;        /* tells apart screens at the same depth */
    bool menu;
    bool overlay;  /* switching, sync, OTA, Help, the key hint or the link panel: no transition */
} screen_place_t;

screen_place_t screen_place(void);
transition_t transition_between(screen_place_t from, screen_place_t to);
/* Primary page swipes always move in the direction of the finger. */
void transition_hint_back(void);
void transition_hint_forward(void);

/* Caller holds g_render_mutex while preparing, presenting or blanking.
 * Starting a transition presents just its first frame. */
void transition_reset(void);
transition_t transition_prepare(screen_place_t place);
bool transition_play(transition_t t);

/* The event loop delivers input between frames. These take the lock. */
bool transition_active(void);
void transition_tick(void);

/* Integer clock and compositor shared with the host tests. Progress 0..256. */
int transition_progress(transition_t t, uint32_t elapsed_ms);
void transition_compose(transition_t t, const uint16_t *from, const uint16_t *to, uint16_t *out, int progress);

#ifdef __cplusplus
}
#endif

#endif
