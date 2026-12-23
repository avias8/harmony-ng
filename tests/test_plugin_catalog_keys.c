/* The keys of the official Hub plugin catalog (OTA_PLUGIN_CATALOG_PUBKEYS): they sign that catalog
 * and nothing else on this Hub. Built with the test release key (-DOTA_EXTRA_PUBKEY, seed 1..32),
 * RFC 8032 test 1 as remote catalog key (-DOTA_EXTRA_CATALOG_PUBKEY) and RFC 8032 test 2 as plugin
 * catalog key (-DOTA_EXTRA_PLUGIN_CATALOG_PUBKEY). */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include "ota_verify.h"
#include "tweetnacl.h"

static int failed;
#define CHECK(c, name) do { if (c) printf("  PASS %s\n", name); else { printf("  FAIL %s\n", name); failed++; } } while (0)

static void unhex(const char *h, unsigned char *out, size_t n) {
    for (size_t i = 0; i < n; i++) {
        unsigned v;
        sscanf(h + 2 * i, "%2x", &v);
        out[i] = (unsigned char)v;
    }
}

/* The TweetNaCl secret key (seed and public key) */
static void key(unsigned char sk[64], const char *seed, const char *pk) {
    unhex(seed, sk, 32);
    unhex(pk, sk + 32, 32);
}

static const char MSG[] = "{\"version\":\"v2.5.0\",\"plugins\":[],\"files\":{}}\n";
#define LEN (sizeof(MSG) - 1)

static const unsigned char *sign(const unsigned char sk[64]) {
    static unsigned char sm[64 + sizeof(MSG)];
    unsigned long long n;
    crypto_sign(sm, &n, (const unsigned char *)MSG, LEN, sk);
    return sm;
}

int main(void) {
    const unsigned char *msg = (const unsigned char *)MSG, *sig;
    unsigned char release[64], remote[64], plugins[64], changed[64];
    key(release, "0102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f20",
        "79b5562e8fe654f94078b112e8a98ba7901f853ae695bed7e0e3910bad049664");
    key(remote, "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60",
        "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a");
    key(plugins, "4ccd089b28ff96da9db6c346ec114e0f5b8a319f35aba624da8cf6ed4fb8a6fb",
        "3d4017c3e843895a92b70aa74d1b7ebc9c982ccf2ec4968cc0cd55f12af4660c");

    CHECK(ota_plugin_catalog_key_count() >= 2, "the plugin catalog keys are built in");
    sig = sign(plugins);
    CHECK(ota_verify_plugin_catalog_signature(msg, LEN, sig) == 1, "a plugin catalog key signs the plugin catalog");
    CHECK(!ota_verify_signature(msg, LEN, sig), "a plugin catalog key is no release key");
    CHECK(ota_signature_class(msg, LEN, sig) == OTA_CLASS_NONE, "a plugin catalog key signs no firmware manifest");
    CHECK(!ota_verify_catalog_signature(msg, LEN, sig), "a plugin catalog key does not sign the remote catalog");

    /* the same through the one decision for Hub updates and remote images */
    char dir[] = "/tmp/plugin_catalog_keysXXXXXX", mpath[64], spath[64], err[160];
    if (!mkdtemp(dir)) return 1;
    snprintf(mpath, sizeof(mpath), "%s/manifest.json", dir);
    snprintf(spath, sizeof(spath), "%s/manifest.json.sig", dir);
    for (int with_release = 0; with_release < 2; with_release++) {
        sig = sign(with_release ? release : plugins);
        FILE *f = fopen(mpath, "w");
        fputs(MSG, f);
        fclose(f);
        f = fopen(spath, "w");
        for (int i = 0; i < 64; i++) fprintf(f, "%02x", sig[i]);
        fclose(f);
        char *text = ota_load_signed_manifest(mpath, spath, err, sizeof(err));
        CHECK(!!text == with_release, with_release ? "a firmware manifest signed with a release key is accepted"
                                                   : "a firmware manifest signed with a plugin catalog key is refused");
        free(text);
    }
    unlink(mpath);
    unlink(spath);
    rmdir(dir);

    CHECK(!ota_verify_plugin_catalog_signature(msg, LEN, sign(remote)), "a remote catalog key does not sign the plugin catalog");
    sig = sign(release);
    CHECK(ota_verify_plugin_catalog_signature(msg, LEN, sig) == 1, "a release key also signs the plugin catalog");
    memcpy(changed, sig, 64);
    changed[5] ^= 1;
    CHECK(!ota_verify_plugin_catalog_signature(msg, LEN, changed), "a changed signature is refused");

    printf(failed ? "[-] plugin catalog keys: %d failed\n" : "[+] plugin catalog keys: all passed\n", failed);
    return failed != 0;
}
