package io.github.avias8.harmonyng.android;

import java.io.*;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.security.MessageDigest;
import java.util.Locale;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;
import java.util.zip.ZipOutputStream;

/** A portable verified settings backup. Only two files are allowed, with flat
 * names. The Rust validator also checks the selected Hub and TAR contents
 * before any imported copy is offered for recovery. */
final class BackupPair {
    static final int LIMIT = 128 * 1024 * 1024;
    private static final String TAR = "stock_hub_backup_[0-9]{8}_[0-9]{6}(_[0-9]{3})?-[0-9a-f]{24}[.]tar";

    private static byte[] transfer(InputStream source, OutputStream target, int limit)
            throws Exception {
        MessageDigest hash = MessageDigest.getInstance("SHA-256");
        byte[] buffer = new byte[32768];
        int n;
        while ((n = source.read(buffer)) != -1) {
            if (n > limit) throw new IOException("Backup size");
            limit -= n;
            hash.update(buffer, 0, n);
            if (target != null) target.write(buffer, 0, n);
        }
        return hash.digest();
    }

    private static byte[] checksum(String name, byte[] digest) {
        StringBuilder line = new StringBuilder(160);
        for (byte b : digest) line.append(String.format(Locale.ROOT, "%02x", b & 255));
        return line.append("  ").append(name).append("\n").toString().getBytes(StandardCharsets.US_ASCII);
    }

    static byte[] write(File root, File archive, OutputStream target) throws Exception {
        String name = archive.getName();
        File sum = new File(archive.getPath() + ".sha256");
        if (!name.matches(TAR) || !archive.isFile() || !sum.isFile() || sum.length() > 256
                || !archive.getCanonicalFile().equals(archive.getAbsoluteFile())
                || !sum.getCanonicalFile().equals(sum.getAbsoluteFile())
                || !archive.getCanonicalPath().startsWith(root.getCanonicalPath() + File.separator)) {
            throw new IOException("Invalid source");
        }
        try (ZipOutputStream out = new ZipOutputStream(new BufferedOutputStream(target))) {
            out.setLevel(1);
            out.putNextEntry(new ZipEntry(name));
            byte[] digest;
            try (InputStream in = new FileInputStream(archive)) {
                digest = transfer(in, out, LIMIT);
            }
            out.closeEntry();
            byte[] expected = checksum(name, digest);
            if (!MessageDigest.isEqual(expected, Files.readAllBytes(sum.toPath())))
                throw new IOException("Settings changed");
            out.putNextEntry(new ZipEntry(name + ".sha256"));
            out.write(expected);
            out.closeEntry();
            return expected;
        }
    }

    /** Readback can discard the body. Import stages it in a new private
     * directory never inspected by the recovery picker. */
    static String read(InputStream source, File staging, byte[] expected) throws Exception {
        try (ZipInputStream zip = new ZipInputStream(new BufferedInputStream(source))) {
            ZipEntry first = zip.getNextEntry();
            if (first == null || !first.getName().matches(TAR)) throw new IOException("Missing settings");
            String name = first.getName();
            byte[] digest;
            if (staging == null) {
                digest = transfer(zip, null, LIMIT);
            } else {
                try (FileOutputStream out = new FileOutputStream(new File(staging, name))) {
                    digest = transfer(zip, out, LIMIT);
                    out.getFD().sync();
                }
            }
            ZipEntry second = zip.getNextEntry();
            if (second == null || !second.getName().equals(name + ".sha256"))
                throw new IOException("Missing checksum");
            ByteArrayOutputStream sum = new ByteArrayOutputStream();
            transfer(zip, sum, 256);
            byte[] actual = sum.toByteArray();
            if (!MessageDigest.isEqual(actual, checksum(name, digest))
                    || expected != null && !MessageDigest.isEqual(actual, expected)
                    || zip.getNextEntry() != null) throw new IOException("Verification failed");
            if (staging != null) Files.write(new File(staging, name + ".sha256").toPath(), actual);
            return name;
        }
    }
}
