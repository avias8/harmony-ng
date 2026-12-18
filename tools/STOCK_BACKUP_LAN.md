# Stock settings backup over LAN

Use this path on a stock Hub with existing owner SSH access and a previously trusted host record. You need the factory serial from independent records, in the form of 14 digits, a hyphen and 6 digits. Stop if you cannot confirm the serial. Keep archives private.

## Setup

1. Choose **Back up Logitech settings over LAN** on the start screen.
2. Enter the private IPv4 address and factory serial. Choose **Standard Hub** or **Pro 2400**. This is your model declaration. Setup does not detect the hardware skin.
3. Check the address and model shown after verification. Choose **Back up settings** to save the archive and checksum. The same trusted connection checks the factory identity again before copying.
4. Reveal the verified archive in your file manager. If a check fails, return to start and verify the details again. Keep existing host records intact.

This flow uses the existing Harmony owner key and trusted hosts file. It cannot enroll a new key, upload a tool, authorize installation or restore firmware. The normal USB install checkpoint still requires its own approval.

## CLI

Run the following command and enter the expected factory serial as one line on standard input. Terminal input may be visible. Use a private local directory. The optional `--key` argument selects an existing owner key.

```text
hng hub backup-settings 192.168.1.50 --model standard --dir ./private-backups
```

Use `--model pro-2400` for that model. The model does not select firmware. JSON output reports verification and byte count without the private archive path.

## Simulation

Launch Setup with `HNG_SIMULATE=1` and `HNG_DEMO=lan-backup`. The prefilled example uses a synthetic Hub and saves a sample archive in the preview directory. Change a digit of the serial to exercise rejection. No real hardware validation is implied.
