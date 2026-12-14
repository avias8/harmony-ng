/* Run in an empty temporary directory, once per meminfo fixture. */
#define STATIC_CACHE_MEMINFO "meminfo"
#define HARMONY_TMP_WWW "."
#include "../payload/source/http_server.c"
#include <assert.h>

void http_ensure_icons_extracted(void) {}
unsigned char *icon_pack_read(const char *name, size_t *len) { return NULL; }

static size_t sent, largest;
int http_send_all(int fd, const void *buf, size_t len) {
    if (len >= 5 && !memcmp(buf, "HTTP/", 5)) return 0;
    sent += len;
    if (len > largest) largest = len;
    return 0;
}

int main(int argc, char **argv) {
    assert(argc == 2);
    int small = !strcmp(argv[1], "small");
    size_t limit = small ? 64 * 1024 : 384 * 1024;
    assert(static_cache_fits(limit) && !static_cache_fits(limit + 1));
    static char data[210 * 1024];
    FILE *f = fopen("bundle.js", "wb");
    assert(f && fclose(f) == 0);
    f = fopen("bundle.js.gz", "wb");
    assert(f && fwrite(data, 1, sizeof(data), f) == sizeof(data));
    assert(fclose(f) == 0);
    assert(serve_static_file(-1, "GET /bundle.js HTTP/1.1\r\nAccept-Encoding: gzip\r\n\r\n", "/bundle.js", 0));
    assert(sent == sizeof(data));
    assert(largest == (small ? 16384 : sizeof(data)));
    assert(g_static_cache_count == (small ? 0 : 1));
    static_cache_flush();
    struct stat st = {0};
    for (int i = 0; i < 5; ++i) {
        char key[8];
        snprintf(key, sizeof(key), "/%d", i);
        static_cache_insert(key, 0, "text/plain", data, 65536, key, &st);
    }
    assert(g_static_cache_count == (small ? 4 : 5));
    struct static_cache_entry *held = static_cache_find("/0", 0);
    assert(held);
    static_cache_flush();
    assert(held->stale);
    for (int i = 0; i < 4; ++i) {
        char key[8];
        snprintf(key, sizeof(key), "/%d", i);
        static_cache_insert(key, 0, "text/plain", data, 65536, key, &st);
    }
    if (small) assert(!static_cache_find("/3", 0));
    static_cache_release(held);
    static_cache_insert("/3", 0, "text/plain", data, 65536, "/3", &st);
    held = static_cache_find("/3", 0);
    assert(held);
    static_cache_release(held);
    static_cache_flush();
    return 0;
}
