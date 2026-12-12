#ifndef NET_DISCOVER_H
#define NET_DISCOVER_H

/*
 * Network device discovery for the pairing session (pair_session.c): a one-shot DNS-SD browse
 * (mDNS, RFC 6762/6763) and an SSDP M-SEARCH (UPnP 1.1). It asks and collects answers for a
 * while; it is no responder (hub_mdns.c, hub_ssdp.c) and keeps nothing between calls.
 *
 * The mDNS query goes from an ephemeral port, so responders answer it by unicast ("legacy
 * unicast", RFC 6762 6.7) and the responder of hub_mdns.c on port 5353 is not disturbed.
 * The packet parser is a pure function so that tests/test_net_discover.c can feed it bytes.
 */

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define NET_DISC_MAX         24    /* results of one browse */
#define NET_DISC_TXT_MAX     256   /* TXT strings of one result, "key=value\0key=value\0" */

typedef struct {
    char service[64];      /* "_companion-link._tcp" (mDNS) or the SSDP ST, e.g. "roku:ecp" */
    char instance[96];     /* mDNS instance label ("Theatre Apple TV"), or the SSDP USN */
    char target[96];       /* SRV target host name (mDNS) */
    char host[48];         /* IPv4 address text */
    uint16_t port;         /* SRV port, or the port of the SSDP LOCATION */
    char server[96];       /* SSDP SERVER header */
    char location[160];    /* SSDP LOCATION header */
    char txt[NET_DISC_TXT_MAX];
    size_t txt_len;
    int have_srv, have_txt;
} net_disc_result_t;

typedef struct {
    net_disc_result_t r[NET_DISC_MAX];
    int count;
} net_disc_list_t;

/* Browses every service of the list (each "_name._tcp", ".local" is added) for timeout_ms and
 * appends what answered to out (an instance once). Asks again for the SRV, TXT and A records a
 * first answer left out. Returns the number of results added, -1 when no socket could be made. */
int net_disc_mdns_browse(const char *const *services, int n_services, int timeout_ms, net_disc_list_t *out);

/* Sends an M-SEARCH for each search target (e.g. "roku:ecp") and appends the answers for
 * timeout_ms (one per USN). Returns the number added, -1 without a socket. */
int net_disc_ssdp_search(const char *const *targets, int n_targets, int timeout_ms, net_disc_list_t *out);

/* The value of a TXT key of a result into out ("" when absent); returns 1 when found */
int net_disc_txt_get(const net_disc_result_t *r, const char *key, char *out, size_t out_sz);

/* For the tests: parses one mDNS response into list (the services it browses for filter the
 * PTR records; NULL takes any). src_ip is the sender, used for A records that are missing. */
int net_disc_mdns_parse(const uint8_t *pkt, size_t len, const char *const *services, int n_services,
                        const char *src_ip, net_disc_list_t *list);
/* Builds a query for the names and types in pkt; returns its length or -1 */
int net_disc_mdns_query(uint8_t *pkt, size_t cap, const char *const *names, const uint16_t *types, int n);
/* Parses one SSDP answer (the sender's address in src_ip) into list; returns 1 when added */
int net_disc_ssdp_parse(const char *text, size_t len, const char *src_ip, net_disc_list_t *list);

#ifdef __cplusplus
}
#endif

#endif /* NET_DISCOVER_H */
