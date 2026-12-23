/* Network device discovery: a one-shot DNS-SD browse and an SSDP M-SEARCH (net_discover.h) */
#define _GNU_SOURCE
#include "net_discover.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>
#include <ctype.h>
#include <errno.h>
#include <time.h>
#include <unistd.h>
#include <sys/select.h>
#include <sys/socket.h>
#include <netinet/in.h>
#include <arpa/inet.h>

#define DNS_T_A    1
#define DNS_T_PTR  12
#define DNS_T_TXT  16
#define DNS_T_SRV  33
#define DNS_MAX_PKT 1500

static uint64_t now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (uint64_t)ts.tv_sec * 1000ULL + (uint64_t)ts.tv_nsec / 1000000ULL;
}

static void copy_str(char *out, size_t cap, const char *in, size_t n) {
    if (!cap) return;
    if (n >= cap) n = cap - 1;
    memcpy(out, in, n);
    out[n] = '\0';
}

/* ---- DNS packets ---- */

/* A (possibly compressed) name at *pos into out as dotted text; *pos moves past it. Returns 0,
 * or -1 for a bad name (a pointer loop, a label past the end, a name too long). */
static int read_name(const uint8_t *pkt, size_t len, size_t *pos, char *out, size_t cap) {
    size_t p = *pos, o = 0;
    int jumped = 0, hops = 0;
    if (cap) out[0] = '\0';
    while (p < len) {
        uint8_t l = pkt[p];
        if (l == 0) {
            if (!jumped) *pos = p + 1;
            if (o < cap) out[o] = '\0';
            return 0;
        }
        if ((l & 0xC0) == 0xC0) {
            if (p + 1 >= len || ++hops > 16) return -1;
            size_t to = ((size_t)(l & 0x3F) << 8) | pkt[p + 1];
            if (!jumped) *pos = p + 2;
            jumped = 1;
            p = to;
            continue;
        }
        if ((l & 0xC0) != 0 || p + 1 + l > len) return -1;
        if (o && o + 1 < cap) out[o++] = '.';
        for (size_t i = 0; i < l; i++) {
            if (o + 1 >= cap) return -1;
            out[o++] = (char)pkt[p + 1 + i];
        }
        p += 1 + l;
    }
    return -1;
}

static int put_name(uint8_t *pkt, size_t cap, size_t *pos, const char *name) {
    const char *s = name;
    while (*s) {
        const char *dot = strchr(s, '.');
        size_t l = dot ? (size_t)(dot - s) : strlen(s);
        if (l == 0 || l > 63 || *pos + 1 + l + 1 > cap) return -1;
        pkt[(*pos)++] = (uint8_t)l;
        memcpy(pkt + *pos, s, l);
        *pos += l;
        s += l;
        if (*s == '.') s++;
    }
    if (*pos + 1 > cap) return -1;
    pkt[(*pos)++] = 0;
    return 0;
}

int net_disc_mdns_query(uint8_t *pkt, size_t cap, const char *const *names, const uint16_t *types, int n) {
    if (cap < 12 || n < 1) return -1;
    memset(pkt, 0, 12);
    /* An id: a legacy unicast answer repeats it (RFC 6762 6.7) */
    uint16_t id = (uint16_t)(now_ms() & 0xFFFF);
    pkt[0] = (uint8_t)(id >> 8);
    pkt[1] = (uint8_t)id;
    pkt[4] = (uint8_t)(n >> 8);
    pkt[5] = (uint8_t)n;
    size_t pos = 12;
    for (int i = 0; i < n; i++) {
        if (put_name(pkt, cap, &pos, names[i]) != 0 || pos + 4 > cap) return -1;
        pkt[pos++] = (uint8_t)(types[i] >> 8);
        pkt[pos++] = (uint8_t)types[i];
        pkt[pos++] = 0;
        pkt[pos++] = 1; /* IN, no unicast-response bit: the source port asks for unicast anyway */
    }
    return (int)pos;
}

/* "Theatre Apple TV._companion-link._tcp.local": the service of the list it ends with
 * (".local" included), and the instance label before it */
static int split_instance(const char *full, const char *const *services, int n, char *inst, size_t inst_sz,
                          const char **svc_out) {
    size_t fl = strlen(full);
    for (int i = 0; i < n; i++) {
        char suffix[96];
        snprintf(suffix, sizeof(suffix), ".%s.local", services[i]);
        size_t sl = strlen(suffix);
        if (fl > sl && strcasecmp(full + fl - sl, suffix) == 0) {
            copy_str(inst, inst_sz, full, fl - sl);
            *svc_out = services[i];
            return 1;
        }
    }
    return 0;
}

static int svc_matches(const char *name, const char *const *services, int n, const char **svc_out) {
    for (int i = 0; i < n; i++) {
        char want[96];
        snprintf(want, sizeof(want), "%s.local", services[i]);
        if (strcasecmp(name, want) == 0) {
            *svc_out = services[i];
            return 1;
        }
    }
    return 0;
}

static net_disc_result_t *find_or_add(net_disc_list_t *list, const char *service, const char *instance) {
    for (int i = 0; i < list->count; i++) {
        if (strcasecmp(list->r[i].service, service) == 0 && strcmp(list->r[i].instance, instance) == 0) return &list->r[i];
    }
    if (list->count >= NET_DISC_MAX) return NULL;
    net_disc_result_t *r = &list->r[list->count++];
    memset(r, 0, sizeof(*r));
    copy_str(r->service, sizeof(r->service), service, strlen(service));
    copy_str(r->instance, sizeof(r->instance), instance, strlen(instance));
    return r;
}

int net_disc_mdns_parse(const uint8_t *pkt, size_t len, const char *const *services, int n_services,
                        const char *src_ip, net_disc_list_t *list) {
    if (len < 12 || !list) return 0;
    if (!(pkt[2] & 0x80)) return 0; /* a query, not a response */
    int qd = (pkt[4] << 8) | pkt[5];
    int rr = ((pkt[6] << 8) | pkt[7]) + ((pkt[8] << 8) | pkt[9]) + ((pkt[10] << 8) | pkt[11]);
    size_t pos = 12;
    char name[256];
    for (int i = 0; i < qd; i++) {
        if (read_name(pkt, len, &pos, name, sizeof(name)) != 0 || pos + 4 > len) return 0;
        pos += 4;
    }
    int before = list->count;
    /* Two passes: the A records may come before the SRV that names their host */
    size_t start = pos;
    for (int pass = 0; pass < 2; pass++) {
        pos = start;
        for (int i = 0; i < rr; i++) {
            if (read_name(pkt, len, &pos, name, sizeof(name)) != 0 || pos + 10 > len) break;
            uint16_t type = (uint16_t)((pkt[pos] << 8) | pkt[pos + 1]);
            uint16_t rdlen = (uint16_t)((pkt[pos + 8] << 8) | pkt[pos + 9]);
            pos += 10;
            if (pos + rdlen > len) break;
            size_t rd = pos;
            pos += rdlen;
            const char *svc = NULL;
            char inst[96] = "";
            if (pass == 0 && type == DNS_T_PTR && svc_matches(name, services, n_services, &svc)) {
                char full[256];
                size_t p = rd;
                if (read_name(pkt, len, &p, full, sizeof(full)) != 0) continue;
                if (!split_instance(full, services, n_services, inst, sizeof(inst), &svc)) continue;
                net_disc_result_t *r = find_or_add(list, svc, inst);
                if (r && !r->host[0] && src_ip) copy_str(r->host, sizeof(r->host), src_ip, strlen(src_ip));
            } else if (pass == 0 && type == DNS_T_SRV && rdlen >= 7 &&
                       split_instance(name, services, n_services, inst, sizeof(inst), &svc)) {
                net_disc_result_t *r = find_or_add(list, svc, inst);
                if (!r) continue;
                r->port = (uint16_t)((pkt[rd + 4] << 8) | pkt[rd + 5]);
                size_t p = rd + 6;
                if (read_name(pkt, len, &p, r->target, sizeof(r->target)) != 0) r->target[0] = '\0';
                r->have_srv = 1;
                if (!r->host[0] && src_ip) copy_str(r->host, sizeof(r->host), src_ip, strlen(src_ip));
            } else if (pass == 0 && type == DNS_T_TXT &&
                       split_instance(name, services, n_services, inst, sizeof(inst), &svc)) {
                net_disc_result_t *r = find_or_add(list, svc, inst);
                if (!r) continue;
                size_t o = 0, p = rd;
                while (p < rd + rdlen) {
                    uint8_t l = pkt[p++];
                    if (p + l > rd + rdlen) break;
                    if (l && o + l + 1 <= sizeof(r->txt)) {
                        memcpy(r->txt + o, pkt + p, l);
                        o += l;
                        r->txt[o++] = '\0';
                    }
                    p += l;
                }
                r->txt_len = o;
                r->have_txt = 1;
            } else if (pass == 1 && type == DNS_T_A && rdlen == 4) {
                char ip[16];
                snprintf(ip, sizeof(ip), "%u.%u.%u.%u", pkt[rd], pkt[rd + 1], pkt[rd + 2], pkt[rd + 3]);
                for (int k = 0; k < list->count; k++) {
                    if (list->r[k].target[0] && strcasecmp(list->r[k].target, name) == 0) {
                        copy_str(list->r[k].host, sizeof(list->r[k].host), ip, strlen(ip));
                    }
                }
            }
        }
    }
    return list->count - before;
}

int net_disc_txt_get(const net_disc_result_t *r, const char *key, char *out, size_t out_sz) {
    if (out_sz) out[0] = '\0';
    size_t kl = strlen(key), p = 0;
    while (p < r->txt_len) {
        const char *s = r->txt + p;
        size_t l = strnlen(s, r->txt_len - p);
        if (l > kl && s[kl] == '=' && strncasecmp(s, key, kl) == 0) {
            copy_str(out, out_sz, s + kl + 1, l - kl - 1);
            return 1;
        }
        p += l + 1;
    }
    return 0;
}

static int make_udp_socket(void) {
    int s = socket(AF_INET, SOCK_DGRAM, 0);
    if (s < 0) return -1;
    unsigned char ttl = 255;
    setsockopt(s, IPPROTO_IP, IP_MULTICAST_TTL, &ttl, sizeof(ttl));
    struct sockaddr_in a;
    memset(&a, 0, sizeof(a));
    a.sin_family = AF_INET;
    a.sin_addr.s_addr = htonl(INADDR_ANY);
    a.sin_port = 0; /* ephemeral: answers come back by unicast */
    if (bind(s, (struct sockaddr *)&a, sizeof(a)) != 0) {
        close(s);
        return -1;
    }
    return s;
}

static void send_to(int s, const char *group, int port, const void *buf, size_t len) {
    struct sockaddr_in to;
    memset(&to, 0, sizeof(to));
    to.sin_family = AF_INET;
    to.sin_port = htons((uint16_t)port);
    inet_pton(AF_INET, group, &to.sin_addr);
    if (sendto(s, buf, len, 0, (struct sockaddr *)&to, sizeof(to)) < 0) {
        printf("[-] Discovery: send to %s:%d failed: %s\n", group, port, strerror(errno));
    }
}

/* Waits for one datagram until deadline; returns its length, 0 at the deadline, -1 on error */
static int recv_until(int s, uint8_t *buf, size_t cap, uint64_t deadline, char *src_ip, size_t ip_sz) {
    uint64_t now = now_ms();
    if (now >= deadline) return 0;
    uint64_t wait = deadline - now;
    struct timeval tv = { (time_t)(wait / 1000), (suseconds_t)((wait % 1000) * 1000) };
    fd_set rs;
    FD_ZERO(&rs);
    FD_SET(s, &rs);
    int r = select(s + 1, &rs, NULL, NULL, &tv);
    if (r <= 0) return r < 0 && errno != EINTR ? -1 : 0;
    struct sockaddr_in from;
    socklen_t fl = sizeof(from);
    ssize_t n = recvfrom(s, buf, cap, 0, (struct sockaddr *)&from, &fl);
    if (n <= 0) return n < 0 ? 0 : 0;
    inet_ntop(AF_INET, &from.sin_addr, src_ip, (socklen_t)ip_sz);
    return (int)n;
}

int net_disc_mdns_browse(const char *const *services, int n_services, int timeout_ms, net_disc_list_t *out) {
    if (!services || n_services < 1 || !out) return 0;
    int s = make_udp_socket();
    if (s < 0) return -1;
    int before = out->count;
    uint8_t pkt[DNS_MAX_PKT];
    const char *names[16];
    uint16_t types[16];
    char name_buf[16][176];
    int n = 0;
    for (int i = 0; i < n_services && n < 16; i++, n++) {
        snprintf(name_buf[n], sizeof(name_buf[n]), "%s.local", services[i]);
        names[n] = name_buf[n];
        types[n] = DNS_T_PTR;
    }
    int qlen = net_disc_mdns_query(pkt, sizeof(pkt), names, types, n);
    uint64_t start = now_ms(), deadline = start + (uint64_t)(timeout_ms > 0 ? timeout_ms : 2000);
    int follow_up_sent = 0;
    if (qlen > 0) send_to(s, "224.0.0.251", 5353, pkt, (size_t)qlen);
    uint64_t resend_at = start + 300; /* a second query: the first may be lost */
    while (1) {
        uint64_t now = now_ms();
        if (now >= deadline) break;
        if (resend_at && now >= resend_at) {
            if (qlen > 0) send_to(s, "224.0.0.251", 5353, pkt, (size_t)qlen);
            resend_at = 0;
        }
        /* Halfway: ask for the SRV, TXT and A records the answers left out */
        if (!follow_up_sent && now >= start + (deadline - start) / 2) {
            follow_up_sent = 1;
            int fn = 0;
            for (int i = before; i < out->count && fn + 3 <= 16; i++) {
                net_disc_result_t *r = &out->r[i];
                if (!r->have_srv || !r->have_txt) {
                    snprintf(name_buf[fn], sizeof(name_buf[fn]), "%s.%s.local", r->instance, r->service);
                    names[fn] = name_buf[fn]; types[fn++] = DNS_T_SRV;
                    snprintf(name_buf[fn], sizeof(name_buf[fn]), "%s.%s.local", r->instance, r->service);
                    names[fn] = name_buf[fn]; types[fn++] = DNS_T_TXT;
                }
                if (r->target[0] && !r->host[0]) {
                    snprintf(name_buf[fn], sizeof(name_buf[fn]), "%s", r->target);
                    names[fn] = name_buf[fn]; types[fn++] = DNS_T_A;
                }
            }
            if (fn) {
                uint8_t q2[DNS_MAX_PKT];
                int l2 = net_disc_mdns_query(q2, sizeof(q2), names, types, fn);
                if (l2 > 0) send_to(s, "224.0.0.251", 5353, q2, (size_t)l2);
            }
        }
        uint64_t wake = deadline;
        if (resend_at && resend_at < wake) wake = resend_at;
        if (!follow_up_sent && start + (deadline - start) / 2 < wake) wake = start + (deadline - start) / 2;
        char src[48] = "";
        uint8_t buf[DNS_MAX_PKT];
        int got = recv_until(s, buf, sizeof(buf), wake, src, sizeof(src));
        if (got < 0) break;
        if (got > 0) net_disc_mdns_parse(buf, (size_t)got, services, n_services, src, out);
    }
    close(s);
    return out->count - before;
}

/* ---- SSDP ---- */

/* The value of header name in an HTTP-like answer, trimmed */
static int header_value(const char *text, size_t len, const char *name, char *out, size_t cap) {
    if (cap) out[0] = '\0';
    size_t nl = strlen(name);
    const char *p = text, *end = text + len;
    while (p < end) {
        const char *eol = memchr(p, '\n', (size_t)(end - p));
        if (!eol) eol = end;
        if ((size_t)(eol - p) > nl && strncasecmp(p, name, nl) == 0 && p[nl] == ':') {
            const char *v = p + nl + 1;
            while (v < eol && (*v == ' ' || *v == '\t')) v++;
            const char *ve = eol;
            while (ve > v && (ve[-1] == '\r' || ve[-1] == ' ')) ve--;
            copy_str(out, cap, v, (size_t)(ve - v));
            return 1;
        }
        p = eol + 1;
    }
    return 0;
}

int net_disc_ssdp_parse(const char *text, size_t len, const char *src_ip, net_disc_list_t *list) {
    if (len < 12 || strncasecmp(text, "HTTP/1.1 200", 12) != 0) return 0;
    char st[64], usn[96];
    if (!header_value(text, len, "ST", st, sizeof(st)) || !st[0]) return 0;
    if (!header_value(text, len, "USN", usn, sizeof(usn)) || !usn[0]) snprintf(usn, sizeof(usn), "%s", src_ip ? src_ip : "");
    int had = list->count;
    net_disc_result_t *r = find_or_add(list, st, usn);
    if (!r) return 0;
    header_value(text, len, "SERVER", r->server, sizeof(r->server));
    header_value(text, len, "LOCATION", r->location, sizeof(r->location));
    if (src_ip) copy_str(r->host, sizeof(r->host), src_ip, strlen(src_ip));
    /* http://192.168.1.20:8060/ : its port, and its address when it names one */
    const char *h = strstr(r->location, "://");
    if (h) {
        h += 3;
        const char *colon = strchr(h, ':'), *slash = strchr(h, '/');
        if (colon && (!slash || colon < slash)) {
            r->port = (uint16_t)atoi(colon + 1);
            if (!src_ip) copy_str(r->host, sizeof(r->host), h, (size_t)(colon - h));
        }
    }
    return list->count > had;
}

int net_disc_ssdp_search(const char *const *targets, int n_targets, int timeout_ms, net_disc_list_t *out) {
    if (!targets || n_targets < 1 || !out) return 0;
    int s = make_udp_socket();
    if (s < 0) return -1;
    int before = out->count;
    char msg[256];
    for (int round = 0; round < 2; round++) {
        for (int i = 0; i < n_targets; i++) {
            int l = snprintf(msg, sizeof(msg),
                             "M-SEARCH * HTTP/1.1\r\nHOST: 239.255.255.250:1900\r\nMAN: \"ssdp:discover\"\r\n"
                             "MX: 1\r\nST: %s\r\n\r\n", targets[i]);
            if (l > 0 && l < (int)sizeof(msg)) send_to(s, "239.255.255.250", 1900, msg, (size_t)l);
        }
    }
    uint64_t deadline = now_ms() + (uint64_t)(timeout_ms > 0 ? timeout_ms : 2000);
    while (1) {
        char src[48] = "";
        uint8_t buf[1500];
        int got = recv_until(s, buf, sizeof(buf) - 1, deadline, src, sizeof(src));
        if (got <= 0) break;
        buf[got] = '\0';
        /* Only the targets asked for: a device answers ssdp:all style searches with others too */
        char st[64];
        if (!header_value((char *)buf, (size_t)got, "ST", st, sizeof(st))) continue;
        int wanted = 0;
        for (int i = 0; i < n_targets; i++) wanted |= strcasecmp(st, targets[i]) == 0;
        if (wanted) net_disc_ssdp_parse((char *)buf, (size_t)got, src, out);
    }
    close(s);
    return out->count - before;
}
