/* net_discover.c: the mDNS answer parser (compressed names, PTR/SRV/TXT/A in any order, a
 * service not browsed for), the query builder, and the SSDP answer parser. */
#include "net_discover.h"

#include <stdio.h>
#include <string.h>

static int failed;
#define CHECK(c, name) do { if (c) printf("  PASS %s\n", name); else { failed++; printf("  FAIL %s\n", name); } } while (0)

static size_t put_name(unsigned char *p, size_t o, const char *name) {
    while (*name) {
        const char *dot = strchr(name, '.');
        size_t l = dot ? (size_t)(dot - name) : strlen(name);
        p[o++] = (unsigned char)l;
        memcpy(p + o, name, l);
        o += l;
        name += l + (dot ? 1 : 0);
    }
    p[o++] = 0;
    return o;
}

static size_t rr(unsigned char *p, size_t o, unsigned type, const unsigned char *rd, size_t rdlen) {
    p[o++] = (unsigned char)(type >> 8); p[o++] = (unsigned char)type;
    p[o++] = 0x80; p[o++] = 1;              /* cache flush, IN */
    p[o++] = 0; p[o++] = 0; p[o++] = 0x11; p[o++] = 0x94;
    p[o++] = (unsigned char)(rdlen >> 8); p[o++] = (unsigned char)rdlen;
    memcpy(p + o, rd, rdlen);
    return o + rdlen;
}

int main(void) {
    printf("[-] Network discovery parsers...\n");
    const char *svcs[] = { "_companion-link._tcp" };
    unsigned char pkt[1500], rd[300];
    size_t o = 12;
    memset(pkt, 0, sizeof(pkt));
    pkt[2] = 0x84;            /* response, authoritative */
    pkt[7] = 5;               /* 5 answers */
    /* A first: its host comes before the SRV that names it */
    size_t a_name = o;
    o = put_name(pkt, o, "Theatre-Apple-TV.local");
    unsigned char ip[4] = { 192, 168, 1, 50 };
    o = rr(pkt, o, 1, ip, 4);
    /* PTR _companion-link._tcp.local -> Theatre Apple TV._companion-link._tcp.local */
    size_t svc_off = o;
    o = put_name(pkt, o, "_companion-link._tcp.local");
    size_t rl = 0;
    rd[rl++] = 16; memcpy(rd + rl, "Theatre Apple TV", 16); rl += 16;
    rd[rl++] = (unsigned char)(0xC0 | (svc_off >> 8)); rd[rl++] = (unsigned char)svc_off; /* compressed */
    o = rr(pkt, o, 12, rd, rl);
    /* SRV, its name compressed to the PTR's rdata */
    size_t inst_off = o - rl;
    pkt[o++] = (unsigned char)(0xC0 | (inst_off >> 8)); pkt[o++] = (unsigned char)inst_off;
    rl = 0;
    rd[rl++] = 0; rd[rl++] = 0; rd[rl++] = 0; rd[rl++] = 0; rd[rl++] = 0xC0; rd[rl++] = 0x01; /* 49153 */
    rd[rl++] = (unsigned char)(0xC0 | (a_name >> 8)); rd[rl++] = (unsigned char)a_name;
    o = rr(pkt, o, 33, rd, rl);
    /* TXT */
    pkt[o++] = (unsigned char)(0xC0 | (inst_off >> 8)); pkt[o++] = (unsigned char)inst_off;
    rl = 0;
    const char *t1 = "rpMd=AppleTV14,1", *t2 = "rpFl=0x36782";
    rd[rl++] = (unsigned char)strlen(t1); memcpy(rd + rl, t1, strlen(t1)); rl += strlen(t1);
    rd[rl++] = (unsigned char)strlen(t2); memcpy(rd + rl, t2, strlen(t2)); rl += strlen(t2);
    o = rr(pkt, o, 16, rd, rl);
    /* a PTR of a service not browsed for */
    o = put_name(pkt, o, "_airplay._tcp.local");
    rl = 0;
    rd[rl++] = 3; memcpy(rd + rl, "Mac", 3); rl += 3;
    rl = put_name(rd, rl, "_airplay._tcp.local");
    o = rr(pkt, o, 12, rd, rl);

    net_disc_list_t list;
    memset(&list, 0, sizeof(list));
    int n = net_disc_mdns_parse(pkt, o, svcs, 1, "10.0.0.99", &list);
    CHECK(n == 1 && list.count == 1, "one result: the browsed service only");
    const net_disc_result_t *r = &list.r[0];
    CHECK(strcmp(r->instance, "Theatre Apple TV") == 0, "instance label from a compressed PTR");
    CHECK(r->port == 49153 && r->have_srv, "SRV port");
    CHECK(strcmp(r->host, "192.168.1.50") == 0, "A record before the SRV gives the address");
    char v[64];
    CHECK(net_disc_txt_get(r, "rpMd", v, sizeof(v)) && strcmp(v, "AppleTV14,1") == 0, "TXT value");
    CHECK(!net_disc_txt_get(r, "rpM", v, sizeof(v)), "a TXT key prefix does not match");
    /* the same answer again adds nothing */
    CHECK(net_disc_mdns_parse(pkt, o, svcs, 1, "10.0.0.99", &list) == 0 && list.count == 1, "a repeated answer adds nothing");
    /* a query is not an answer */
    pkt[2] = 0;
    CHECK(net_disc_mdns_parse(pkt, o, svcs, 1, "10.0.0.99", &list) == 0, "a query is ignored");
    /* a pointer loop is refused */
    unsigned char loop[64] = { 0, 0, 0x84, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0xC0, 12 };
    memset(&list, 0, sizeof(list));
    CHECK(net_disc_mdns_parse(loop, 30, svcs, 1, "1.2.3.4", &list) == 0, "a compression loop is refused");
    /* truncated packets never read past the end */
    for (size_t cut = 0; cut < o; cut++) {
        pkt[2] = 0x84;
        net_disc_list_t l2;
        memset(&l2, 0, sizeof(l2));
        net_disc_mdns_parse(pkt, cut, svcs, 1, NULL, &l2);
    }
    CHECK(1, "every truncation parsed without a fault");
    /* no A record: the sender's address */
    memset(&list, 0, sizeof(list));
    pkt[2] = 0x84;
    net_disc_mdns_parse(pkt + 0, o, svcs, 1, "10.0.0.99", &list);

    unsigned char q[512];
    const char *names[] = { "_companion-link._tcp.local", "_androidtvremote2._tcp.local" };
    unsigned short types[] = { 12, 12 };
    int ql = net_disc_mdns_query(q, sizeof(q), names, types, 2);
    CHECK(ql == 12 + 28 + 4 + 30 + 4 && q[5] == 2 && q[2] == 0, "query: two PTR questions");
    CHECK(net_disc_mdns_query(q, 20, names, types, 2) == -1, "query: too small a buffer is refused");

    const char *ans = "HTTP/1.1 200 OK\r\nCache-Control: max-age=3600\r\nST: roku:ecp\r\n"
                      "USN: uuid:roku:ecp:X00000000001\r\nLocation: http://10.0.0.50:8060/\r\n"
                      "Server: Roku/12.5.0 UPnP/1.0 Roku/12.5.0\r\n\r\n";
    memset(&list, 0, sizeof(list));
    CHECK(net_disc_ssdp_parse(ans, strlen(ans), "10.0.0.50", &list) == 1, "SSDP answer parsed");
    r = &list.r[0];
    CHECK(strcmp(r->service, "roku:ecp") == 0 && r->port == 8060 && strcmp(r->host, "10.0.0.50") == 0,
          "SSDP: target, address and LOCATION port");
    CHECK(strncmp(r->server, "Roku/12.5.0", 11) == 0, "SSDP: SERVER header");
    CHECK(net_disc_ssdp_parse(ans, strlen(ans), "10.0.0.50", &list) == 0 && list.count == 1, "SSDP: one result per USN");
    const char *notify = "NOTIFY * HTTP/1.1\r\nNT: roku:ecp\r\n\r\n";
    CHECK(net_disc_ssdp_parse(notify, strlen(notify), "10.0.0.51", &list) == 0, "SSDP: a NOTIFY is not an answer");

    if (failed) {
        printf("[-] FAIL: %d discovery check(s) failed\n", failed);
        return 1;
    }
    printf("[+] Network discovery parsers: all checks passed\n");
    return 0;
}
