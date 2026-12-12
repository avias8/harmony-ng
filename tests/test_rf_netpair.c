/* rf_netpair.c: the pairing session on the remotes. Keys typed while a code is wanted (digits,
 * OK, Back, auto-submit at the PIN length, another remote's digits), OK held 5 s with no activity
 * running (a search), the steps the Hub takes for a screenless remote that started the session
 * (pick the new device, apply the suggested replacements), and the state shown on screen remotes
 * that report RF_CAP_NET_PAIR. hub_rf's other parts are stubs. */
#include "rf_netpair.h"
#include "rf_state.h"
#include "rf_spi.h"
#include "rf_pairing.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <pthread.h>
#include <unistd.h>

static int failed;
#define CHECK(c, name) do { if (c) printf("  PASS %s\n", name); else { failed++; printf("  FAIL %s\n", name); } } while (0)

/* ---- stubs ---- */
paired_remote_t g_paired_remotes[MAX_PAIRED_REMOTES];
remote_version_t g_remote_versions[MAX_PAIRED_REMOTES];
uint8_t g_tx_seq;
static pthread_mutex_t s_posts_lock = PTHREAD_MUTEX_INITIALIZER;
static char s_posts[16][512];
static int s_nposts;
static int s_frames[MAX_PAIRED_REMOTES + 1];
static char s_activity[16] = "-1";
static uint64_t s_now = 100000;
static int s_led;

int http_request_local(int port, const char *method, const char *endpoint, const char *json_body,
                       char *resp, size_t resp_len, int timeout_ms) {
    (void)port; (void)method; (void)endpoint; (void)timeout_ms;
    pthread_mutex_lock(&s_posts_lock);
    if (s_nposts < 16) snprintf(s_posts[s_nposts++], sizeof(s_posts[0]), "%s", json_body ? json_body : "");
    pthread_mutex_unlock(&s_posts_lock);
    if (resp && resp_len) snprintf(resp, resp_len, "{\"ok\":true}");
    return 200;
}
bool is_companion_slot(uint8_t slot) { return slot == 2; }
int rf_send_frame_acked(rf_frame_t *f, int timeout_ms) {
    (void)timeout_ms;
    pthread_mutex_lock(&s_posts_lock);
    s_frames[f->dev_slot & 0x0F]++;
    pthread_mutex_unlock(&s_posts_lock);
    return 0;
}
void hub_led_show(int v) { s_led = v; }
void hub_led_restore(void) { s_led = -1; }
void hub_led_show_failure(void) { s_led = -2; }
void get_current_activity(char *out, size_t n) { snprintf(out, n, "%s", s_activity); }
uint64_t get_monotonic_ms(void) { return s_now; }

static int wait_posts(int n) {
    for (int i = 0; i < 100; i++) {
        pthread_mutex_lock(&s_posts_lock);
        int have = s_nposts;
        pthread_mutex_unlock(&s_posts_lock);
        if (have >= n) return have;
        usleep(10000);
    }
    return s_nposts;
}
static void clear_posts(void) {
    usleep(30000);
    pthread_mutex_lock(&s_posts_lock);
    s_nposts = 0;
    memset(s_frames, 0, sizeof(s_frames));
    pthread_mutex_unlock(&s_posts_lock);
}
static int last_has(const char *s) { return s_nposts > 0 && strstr(s_posts[s_nposts - 1], s) != NULL; }

int main(void) {
    printf("[-] Pairing on the remotes...\n");
    g_paired_remotes[0].active = true;  /* slot 1: a screen remote with the pairing screen */
    g_remote_versions[0].caps = RF_CAP_NET_PAIR;
    g_paired_remotes[1].active = true;  /* slot 2: a Companion */
    g_paired_remotes[2].active = true;  /* slot 3: a screen remote without it */

    CHECK(!rf_netpair_key(2, "Number1", "press"), "idle: a number key goes to the key map");
    CHECK(rf_netpair_set_state("not json") == -1, "bad state refused");

    rf_netpair_set_state("{\"stage\":\"pin_required\",\"pin_length\":4,\"device_name\":\"Apple TV\",\"started_by\":\"web\"}");
    usleep(30000);
    CHECK(s_frames[1] >= 2 && s_frames[2] == 0 && s_frames[3] == 0,
          "state frames go to the screen remote with the pairing screen only");
    clear_posts();
    CHECK(rf_netpair_key(2, "Number4", "press") && rf_netpair_key(2, "Number4", "release"), "digits are taken, press and release");
    rf_netpair_key(2, "Number6", "press");
    CHECK(rf_netpair_key(2, "Back", "press"), "Back on a screenless remote takes a digit back");
    rf_netpair_key(2, "Number6", "press");
    rf_netpair_key(2, "Number5", "press");
    CHECK(s_nposts == 0, "nothing sent before the code is complete");
    rf_netpair_key(2, "Number2", "press");
    wait_posts(1);
    CHECK(last_has("\"pin\":\"4652\"") && last_has("remote:2"), "the 4th digit sends the code, from remote 2");

    clear_posts();
    rf_netpair_set_state("{\"stage\":\"pin_required\",\"pin_length\":0,\"started_by\":\"web\"}");
    CHECK(!rf_netpair_key(1, "Select", "press"), "a screen remote's OK is not taken");
    rf_netpair_key(1, "Number1", "press");
    rf_netpair_key(2, "Number9", "press");
    rf_netpair_key(2, "Select", "press");
    wait_posts(1);
    CHECK(last_has("\"pin\":\"9\""), "another remote typing starts its own code; OK sends it");
    clear_posts();
    rf_netpair_set_state("{\"stage\":\"pin_required\",\"pin_length\":4,\"started_by\":\"web\"}");
    rf_netpair_key(2, "Back", "press");
    wait_posts(1);
    CHECK(last_has("cancel"), "Back with no digits cancels");

    /* OK held with no activity */
    clear_posts();
    rf_netpair_set_state("{\"stage\":\"idle\"}");
    strcpy(s_activity, "2");
    rf_netpair_key(2, "Select", "press");
    s_now += 6000;
    CHECK(!rf_netpair_key(2, "Select", "hold"), "an activity runs: holding OK does nothing special");
    strcpy(s_activity, "-1");
    s_now += 10;
    rf_netpair_key(2, "Select", "release");
    CHECK(!rf_netpair_key(2, "Select", "press"), "the press itself still goes to the key map");
    s_now += 3000;
    CHECK(!rf_netpair_key(2, "Select", "hold"), "3 s: not yet");
    s_now += 2100;
    CHECK(rf_netpair_key(2, "Select", "hold"), "5 s: the hold is taken");
    wait_posts(1);
    CHECK(last_has("discover") && last_has("remote:2"), "it starts a search for remote 2");
    CHECK(rf_netpair_key(2, "Select", "hold") && rf_netpair_key(2, "Select", "release"), "the rest of the hold and its release are taken");
    CHECK(!rf_netpair_key(1, "Select", "press") && !rf_netpair_key(1, "Select", "hold"), "a screen remote's OK hold starts nothing");

    /* the Hub steps on for the screenless remote */
    clear_posts();
    rf_netpair_set_state("{\"stage\":\"choose\",\"started_by\":\"remote:2\",\"candidates\":[{\"name\":\"Old TV\",\"known\":true},{\"name\":\"New TV\",\"known\":false}]}");
    wait_posts(1);
    CHECK(last_has("\"candidate\":1"), "choose: it picks the device not set up yet");
    clear_posts();
    rf_netpair_set_state("{\"stage\":\"paired\",\"started_by\":\"remote:2\",\"activities\":[{\"id\":\"2\",\"name\":\"Watch\",\"replaces\":\"3\"}]}");
    wait_posts(1);
    CHECK(last_has("finish") && last_has("\"replaces\":\"3\""), "paired: it applies the suggested replacement");
    clear_posts();
    rf_netpair_set_state("{\"stage\":\"paired\",\"started_by\":\"web\",\"activities\":[{\"id\":\"2\",\"name\":\"Watch\",\"replaces\":\"3\"}]}");
    usleep(50000);
    CHECK(s_nposts == 0, "a session a client started is left to the client");

    /* a screen remote's steps */
    clear_posts();
    rf_frame_t f;
    memset(&f, 0, sizeof(f));
    f.dev_slot = 1;
    f.payload[0] = RF_PAIR_IN_PIN;
    memcpy(&f.payload[1], "12x4", 4);
    rf_netpair_input(&f);
    wait_posts(1);
    CHECK(last_has("\"pin\":\"12x4\""), "screen remote: a code");
    f.payload[0] = RF_PAIR_IN_PIN;
    memcpy(&f.payload[1], "1\"34", 4);
    clear_posts();
    rf_netpair_input(&f);
    usleep(50000);
    CHECK(s_nposts == 0, "screen remote: a code with a quote is dropped");
    f.payload[0] = RF_PAIR_IN_FINISH;
    f.payload[1] = 1;
    rf_netpair_input(&f);
    wait_posts(1);
    CHECK(last_has("remote:1") && last_has("\"replaces\":\"3\""), "screen remote: finish with the replacements");

    clear_posts();
    memset(f.payload, 0, sizeof(f.payload));
    f.payload[0] = RF_PAIR_IN_DEVICE;
    memcpy(f.payload + 1, "28", 2);
    f.payload[5] = 123;
    rf_netpair_input(&f);
    wait_posts(1);
    CHECK(last_has("pair_device") && last_has("device:1:123") && last_has("\"device_id\":\"28\"") &&
          !last_has("force"), "scoped pairing uses only the saved ID, cannot force another session");
    clear_posts();
    g_remote_versions[2].caps = RF_CAP_NET_PAIR;
    rf_netpair_set_state("{\"stage\":\"pin_required\",\"pin_length\":4,\"started_by\":\"device:1:123\"}");
    usleep(50000);
    CHECK(s_frames[1] == 1 && !s_frames[3], "only the requesting remote gets the prompt");
    CHECK(!rf_netpair_key(2, "Number1", "press"), "other remotes keep their ordinary keys");
    f.payload[9] = RF_PAIR_IN_PIN;
    memcpy(f.payload + 10, "4201", 4);
    rf_netpair_input(&f);
    wait_posts(1);
    CHECK(last_has("device:1:123") && last_has("\"pin\":\"4201\""), "PIN carries session and ID");
    clear_posts();
    f.payload[1] = '"';
    rf_netpair_input(&f);
    usleep(30000);
    CHECK(!s_nposts, "invalid device ID dropped");

    if (failed) {
        printf("[-] FAIL: %d remote pairing check(s) failed\n", failed);
        return 1;
    }
    printf("[+] Pairing on the remotes: all checks passed\n");
    return 0;
}
