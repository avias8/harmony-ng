/* build/kernel6/init.c: a factory reset keeps the stock firmware's CSR8811 radio default files
 * (#602) in RAM across a full erase, rejecting empty, symlinked, or non-PSR files. */
#include <sys/mount.h>
#define main init_main
#define move_mount init_move_mount   /* glibc has one of its own */
#include "../build/kernel6/init.c"
#undef main

static int s_fail;
#define CHECK(cond, ...) do { if (!(cond)) { printf("[-] FAIL: " __VA_ARGS__); printf("\n"); s_fail = 1; } } while (0)

static char s_path[320];
static const char *at(const char *dir, const char *name) {
    snprintf(s_path, sizeof(s_path), "%s/%s", dir, name);
    return s_path;
}

static void put_bytes(const char *path, const char *data, size_t size) {
    FILE *f = fopen(path, "w");
    if (f) {
        if (size) (void)fwrite(data, 1, size, f);
        fclose(f);
    }
}

static int file_equals(const char *path, const char *data, size_t size) {
    FILE *f = fopen(path, "r");
    size_t i = 0;
    int c;
    if (!f) return 0;
    while ((c = fgetc(f)) != EOF && i < size && c == (unsigned char)data[i]) i++;
    fclose(f);
    return c == EOF && i == size;
}

int main(void) {
    {
        /* a staged root goes with the kernel whose uImage data CRC its .kernel tag names */
        uint8_t hdr[64] = { 0x27, 0x05, 0x19, 0x56 };
        hdr[24] = 0x12; hdr[25] = 0xab; hdr[26] = 0x00; hdr[27] = 0x7f;
        CHECK(kernel_tag_matches("12ab007f", hdr, 64), "the tag of the kernel in flash: written");
        CHECK(!kernel_tag_matches("12ab0080", hdr, 64), "another kernel's tag: dropped");
        CHECK(kernel_tag_matches("", hdr, 64), "no tag (an older stager): written as before");
        hdr[0] = 0xff;
        CHECK(kernel_tag_matches("12ab0080", hdr, 64), "no uImage in flash to compare: written as before");
    }

    static const char psr_a[] = "&0001 = 0002\n&0003 = 0004 0005\n";
    static const char psr_b[] = "// header\n&00aa = 1234\n";
    static const char non_psr[] = "not a psr file\n";

    char top[] = "/tmp/init_pskeys_XXXXXX", from[128], dest[128], cmd[200];
    if (!mkdtemp(top)) return 1;
    snprintf(from, sizeof(from), "%s/firmware", top);
    snprintf(dest, sizeof(dest), "%s/restored", top);
    mkdir(from, 0755);
    mkdir(dest, 0755);

    int from_fd = open(from, O_RDONLY | O_DIRECTORY);
    int dest_fd = open(dest, O_RDONLY | O_DIRECTORY);
    CHECK(from_fd >= 0 && dest_fd >= 0, "cannot open temp dirs");

    /* Missing file is rejected cleanly */
    struct radio_default missing = { .name = "csr8811-a06.psr" };
    save_radio_default(from_fd, &missing);
    CHECK(missing.data == NULL && missing.size == 0, "missing file should not be saved");

    /* Empty, binary (NUL), non-PSR, and symlink files are rejected */
    put_bytes(at(from, "empty.psr"), "", 0);
    struct radio_default empty_f = { .name = "empty.psr" };
    save_radio_default(from_fd, &empty_f);
    CHECK(empty_f.data == NULL, "empty file should not be saved");

    static const char nul_psr[] = "&0001=0002\0trailing";
    put_bytes(at(from, "nul.psr"), nul_psr, sizeof(nul_psr) - 1);
    struct radio_default nul_f = { .name = "nul.psr" };
    save_radio_default(from_fd, &nul_f);
    CHECK(nul_f.data == NULL, "NUL-containing file should not be saved");

    put_bytes(at(from, "other.bin"), non_psr, sizeof(non_psr) - 1);
    struct radio_default non_psr_f = { .name = "other.bin" };
    save_radio_default(from_fd, &non_psr_f);
    CHECK(non_psr_f.data == NULL, "non-PSR file should not be saved");

    char real_p[320], link_p[320];
    snprintf(real_p, sizeof(real_p), "%s/real.psr", from);
    snprintf(link_p, sizeof(link_p), "%s/link.psr", from);
    put_bytes(real_p, psr_a, sizeof(psr_a) - 1);
    CHECK(symlink(real_p, link_p) == 0, "symlink setup");
    struct radio_default link_f = { .name = "link.psr" };
    save_radio_default(from_fd, &link_f);
    CHECK(link_f.data == NULL, "symlink should not be saved");

    /* Valid PSR files are saved to RAM and restored whole with no leftover .psr.tmp */
    struct radio_default files[2] = {
        { .name = "csr8811-a06.psr" },
        { .name = "csr8811-a08.psr" },
    };
    put_bytes(at(from, files[0].name), psr_a, sizeof(psr_a) - 1);
    put_bytes(at(from, files[1].name), psr_b, sizeof(psr_b) - 1);
    save_radio_default(from_fd, &files[0]);
    save_radio_default(from_fd, &files[1]);
    CHECK(files[0].data != NULL && files[0].size == sizeof(psr_a) - 1, "a06 should be saved");
    CHECK(files[1].data != NULL && files[1].size == sizeof(psr_b) - 1, "a08 should be saved");

    if (files[0].data) restore_radio_default(dest_fd, &files[0]);
    if (files[1].data) restore_radio_default(dest_fd, &files[1]);
    CHECK(file_equals(at(dest, files[0].name), psr_a, sizeof(psr_a) - 1), "a06 restored whole");
    CHECK(file_equals(at(dest, files[1].name), psr_b, sizeof(psr_b) - 1), "a08 restored whole");
    CHECK(access(at(dest, ".psr.tmp"), F_OK) != 0, "no leftover .psr.tmp");
    CHECK(access(at(dest, "other.bin"), F_OK) != 0, "unlisted file was not restored");

    free(files[0].data);
    free(files[1].data);
    free(missing.data);
    free(empty_f.data);
    free(nul_f.data);
    free(non_psr_f.data);
    free(link_f.data);
    if (from_fd >= 0) close(from_fd);
    if (dest_fd >= 0) close(dest_fd);

    snprintf(cmd, sizeof(cmd), "rm -rf '%s'", top);
    if (system(cmd) != 0) return 1;
    if (s_fail) return 1;
    printf("[+] test_init_keep_pskeys: radio default PSR files are saved and restored whole, nothing else\n");
    return 0;
}
