//! The `hng` command-line tool.
//!
//! The tool shares every device operation with the desktop app through
//! `hng-core`. `hub discover` finds Hubs on the network
//! and `release verify` checks releases. Milestone M1: `hub status --usb` reads a Hub over USB; from
//! M2, `hub wifi` sets its Wi-Fi, `hub ssh-key` installs an SSH key and
//! `hub root` roots a stock Hub, all over USB, `hub backup` saves a rooted
//! stock Hub over SSH and `hub system` switches it to the Linux 6.18 system. The other device commands report
//! themselves as not implemented yet.

use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand, ValueEnum};
use hng_core::error::Error;
use hng_core::fastboot::{self, Outcome, Reply};
use hng_core::hub;
use hng_core::hub::ssh_key::PublicKey;
use hng_core::hub::wifi::{Credentials, Encryption};
use hng_core::output::{Output, OutputFormat};
use hng_core::release::{self, Channel, Keys, Platform, Source, Verifier};
use hng_core::version::VersionInfo;

/// Install and manage Harmony-NG devices.
#[derive(Debug, Parser)]
#[command(name = "hng", version)]
struct Cli {
    /// Print results as JSON instead of plain text.
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print version information.
    Version,

    /// Hub operations.
    Hub {
        #[command(subcommand)]
        command: HubCommand,
    },

    /// Release operations.
    Release {
        #[command(subcommand)]
        command: ReleaseCommand,
    },

    /// Touchscreen remote operations, over its USB network.
    Remote {
        #[command(subcommand)]
        command: RemoteCommand,
    },

    /// Talk to U-Boot-NG, the recovery boot loader, in fastboot: over USB (Hub), or over UDP
    /// with --udp (Hub Pro 2400).
    Fastboot {
        /// The device's address on the network, such as 192.168.1.50 (a Hub Pro 2400): fastboot
        /// over UDP. Without it, the one device in fastboot on USB.
        #[arg(long, global = true, value_name = "ADDR")]
        udp: Option<String>,

        #[command(subcommand)]
        command: FastbootCommand,
    },
}

#[derive(Debug, Subcommand)]
enum FastbootCommand {
    /// List the devices in fastboot on USB and on the local network.
    Devices {
        /// How long to listen for answers on the network, in seconds.
        #[arg(
            long,
            value_name = "SECONDS",
            default_value_t = 2,
            value_parser = clap::value_parser!(u64).range(1..=30)
        )]
        wait: u64,
    },

    /// Print a fastboot variable, such as version-bootloader.
    Getvar {
        /// The variable.
        name: String,
    },

    /// Run a U-Boot command line (oem run:); its output shows on the serial console only.
    OemRun {
        /// The command line, such as `setenv bootargs console=ttyATH0,115200`.
        #[arg(required = true, num_args = 1.., allow_hyphen_values = true)]
        command: Vec<String>,
    },

    /// Send a file into the download buffer, as `fastboot stage`.
    Stage {
        /// The file.
        file: PathBuf,
    },

    /// Write a file to a partition of U-Boot-NG's layout: kernel or root.
    Flash {
        /// The partition.
        partition: String,
        /// The image.
        file: PathBuf,
    },

    /// Restart the device.
    Reboot {
        /// Restart into fastboot again.
        #[arg(long)]
        bootloader: bool,
    },

    /// Leave fastboot and boot Linux from the flash.
    Continue,
}

#[derive(Debug, Subcommand)]
enum RemoteCommand {
    /// Move the Harmony-NG remote on USB (Elite, Ultimate, Touch) from the stock 2.6.37 kernel
    /// to the Linux 6.18 system and install the 6.18 runtime, or update a remote on 6.18.
    ///
    /// On the stock kernel: the runtime's stock-kernel part (SSH tools, scripts, a BusyBox for
    /// that kernel), a backup of every flash volume, the stock kernel kept on the remote and in
    /// "kernel2", the 6.18 files staged, the kernel written, the restart, the new system
    /// confirmed, then the 6.18 runtime and its restart. The remote must stay on USB throughout.
    /// Without --yes it only checks.
    Kernel6 {
        /// The folder with "Remote files" (Setup's) or a checkout with remote/ and the 6.18
        /// build (build/output/kernel6_remote); default: the Harmony-NG folder.
        #[arg(long)]
        folder: Option<PathBuf>,
        /// Go ahead (the remote restarts on the new kernel).
        #[arg(long, short)]
        yes: bool,
    },
}

#[derive(Debug, Subcommand)]
enum ReleaseCommand {
    /// Check a release's signature and files: an offline bundle, a downloaded
    /// release file, a GitHub release, or the current release of an update channel.
    ///
    /// A signed staging archive (ota-staging-v<version>.tar.gz) is checked by the
    /// manifest inside it. Any other file, such as harmony-hub-v4.2.0.zip, is
    /// checked against sha256sums.txt and sha256sums.txt.sig next to it: download
    /// them from the same release. A list without a signature (a release from
    /// before signed lists) shows the file is not damaged, not who made it; the
    /// result says so.
    Verify {
        /// The offline bundle or the downloaded file.
        #[arg(value_name = "FILE", conflicts_with_all = ["release", "source", "platform"])]
        file: Option<PathBuf>,

        /// The checksum list, when it is not next to the file.
        #[arg(long, value_name = "PATH", requires = "file")]
        sums: Option<PathBuf>,

        /// The signature, when it is not the list's path with .sig.
        #[arg(long, value_name = "PATH", requires = "file")]
        signature: Option<PathBuf>,

        /// Fail when the list is not signed.
        #[arg(long, requires = "file")]
        require_signature: bool,

        /// Download this GitHub release, such as 4.0.0.
        #[arg(long, value_name = "VERSION", conflicts_with_all = ["source", "platform"])]
        release: Option<String>,

        /// The update channel: stable, beta, nightly, pr:<number> or
        /// branch:<name>.
        #[arg(long, default_value = "stable", value_parser = parse::<Channel>)]
        channel: Channel,

        /// The platform whose release branch to download, and which the
        /// release must be built for: v4 or v4-time64.
        #[arg(long, default_value = "v4", value_parser = parse::<Platform>)]
        platform: Platform,

        /// A mirror of the release branches, as the update source setting.
        #[arg(long, value_name = "URL")]
        source: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
enum HubCommand {
    /// Report the state of a Hub.
    Status {
        /// Talk to the Hub over USB.
        #[arg(long, conflicts_with = "ip")]
        usb: bool,

        /// Talk to the Hub at this address, for example 192.168.1.10.
        #[arg(long, value_name = "ADDR")]
        ip: Option<String>,
    },

    /// Install an SSH public key on a Harmony-NG Hub on USB.
    ///
    /// The Hub takes a key only when it has none (or to replace one installed
    /// over USB since it started), so it cannot take over a Hub that already
    /// has an owner. Ed25519 keys only: Dropbear on the Hub takes no other.
    SshKey {
        /// The public key file, such as ~/.ssh/id_ed25519.pub.
        #[arg(value_name = "PUBKEY")]
        key: std::path::PathBuf,
    },

    /// Root a Hub on the stock firmware, over USB or LAN: it lets this computer in over SSH.
    ///
    /// Stages Dropbear (an SSH server) with your public key, arms the stock
    /// system's boot trigger (and restarts the Hub on USB); the Hub then starts
    /// SSH on port 22, for key logins only. Nothing of the stock firmware is
    /// replaced, and `hng` asks nothing: pass --yes to go ahead.
    Root {
        /// The public key to let in (Ed25519). By default this computer's
        /// harmony_owner key in ~/.ssh, made when there is none.
        #[arg(long, value_name = "PUBKEY")]
        pubkey: Option<std::path::PathBuf>,

        /// The Hub's address, to wait for SSH after the USB restart; by default the
        /// address the Hub reports on USB.
        #[arg(long, value_name = "ADDR", conflicts_with = "lan")]
        ip: Option<String>,

        /// Root over the network instead of USB (for Pro 2400 or Hubs without USB).
        /// Reads the expected 21-character factory serial from stdin.
        #[arg(long, value_name = "ADDR")]
        lan: Option<String>,

        /// Confirm the Hub model from your records when using --lan.
        #[arg(long, value_parser = ["standard", "pro-2400"], requires = "lan")]
        model: Option<String>,

        /// Stage and arm only: SSH starts at the Hub's next restart (USB only).
        #[arg(long)]
        no_reboot: bool,

        /// Go ahead: without it nothing is sent to the Hub.
        #[arg(long)]
        yes: bool,
    },

    /// Save verified stock settings over trusted SSH. Read the expected factory serial from stdin.
    BackupSettings {
        ip: String,
        /// Confirm the model from your records. This does not select firmware.
        #[arg(long, value_parser = ["standard", "pro-2400"])]
        model: String,
        #[arg(long)]
        dir: std::path::PathBuf,
        #[arg(long)]
        key: Option<std::path::PathBuf>,
    },

    /// Back up everything of a rooted stock Hub (/cache and /data), over SSH.
    ///
    /// Saves backups/stock_hub_backup_<date>.tar (UTC) in the Harmony-NG folder,
    /// where tools/restore_stock.py finds it, and makes golden_hub_backup.tar when
    /// there is none. An existing stock_hub_backup_latest.tar is kept unless
    /// --update-latest. Changes nothing on the Hub: a BusyBox staged in /tmp for
    /// the copy is removed at the end. A Hub that is not stock any more is refused.
    Backup {
        /// The Hub's address.
        ip: String,

        /// Where to save; by default backups/ of the Harmony-NG folder (found from
        /// here or from hng's own folder), else ./backups.
        #[arg(long, value_name = "DIR")]
        dir: Option<std::path::PathBuf>,

        /// The private key to log in with; by default this computer's newest
        /// harmony_owner key in ~/.ssh.
        #[arg(long, value_name = "KEY")]
        key: Option<std::path::PathBuf>,

        /// The stock BusyBox to stage when the Hub has none that works; by default
        /// HNG_STOCK_BUSYBOX, else tools/bin/busybox of the Harmony-NG folder.
        #[arg(long, value_name = "FILE")]
        busybox: Option<std::path::PathBuf>,

        /// Replace stock_hub_backup_latest.tar with this backup.
        #[arg(long)]
        update_latest: bool,
    },

    /// Install or update the Linux 6.18 system on a Hub, over SSH.
    ///
    /// What it does depends on what the Hub runs. A rooted stock Hub: the switch (the raw
    /// partitions backed up to backups/<hub>-<date>/, which `hng hub rollback` writes
    /// back; the root file system image staged, the 6.18 kernel written, the restart and
    /// the wait for the first boot). A Hub on 6.18: the update, which writes the kernel
    /// and the root file system only where they differ from these images (nothing at
    /// all, no restart, when both match; --force writes both). A Hub on 6.18 with the
    /// old flash layout: the move to one data partition. Harmony-NG itself comes after,
    /// with `hng hub deploy` (or `hng hub update` does both). Power the Hub from a
    /// laptop on battery or a power bank: power lost while the kernel is written or at
    /// the first boot can leave a Hub that needs the serial console. Without --yes the
    /// Hub is checked and what would change is said; nothing changes.
    System {
        /// The Hub's address.
        ip: String,

        /// The folder with harmony-hub-flash.uImage, harmony-hub-rootfs.sqfs and
        /// static/hub_util; by default kernel6/ of the Harmony-NG folder (or
        /// build/output/kernel6 of a checkout).
        #[arg(long, value_name = "DIR")]
        files: Option<std::path::PathBuf>,

        /// Where the partition backup goes; by default backups/ of the Harmony-NG folder.
        #[arg(long, value_name = "DIR")]
        dir: Option<std::path::PathBuf>,

        /// The private key to log in with; by default this computer's newest
        /// harmony_owner key in ~/.ssh.
        #[arg(long, value_name = "KEY")]
        key: Option<std::path::PathBuf>,

        /// Update: write the kernel and the root file system also when the Hub's
        /// partitions hold them.
        #[arg(long)]
        force: bool,

        /// Go ahead: without it nothing on the Hub changes.
        #[arg(long)]
        yes: bool,
    },

    /// Update a Hub that runs Harmony-NG to the release this runs from, over SSH.
    ///
    /// Backs up the Hub's setup, updates its system where it differs from the release
    /// (`hng hub system`: then a restart and the wait for the Hub), and brings
    /// Harmony-NG to the release (`hng hub deploy`: only the files that differ). Without
    /// --yes the Hub is checked and what would change is said; nothing changes.
    Update {
        /// The Hub's address.
        ip: String,

        /// The private key to log in with; by default this computer's newest
        /// harmony_owner key in ~/.ssh.
        #[arg(long, value_name = "KEY")]
        key: Option<std::path::PathBuf>,

        /// Go ahead: without it nothing on the Hub changes.
        #[arg(long)]
        yes: bool,
        /// If space is low, save and verify the icon archive here and restore after reboot.
        #[arg(long, requires = "yes")]
        use_icon_space: bool,
    },

    /// Put a Hub on the Linux 6.18 system back on the stock firmware, over SSH.
    ///
    /// Writes back the kernel, root, data and cache partitions the switch saved
    /// (backups/<hub>-<date>/): the Hub is as it was at the switch, and what changed
    /// since is lost. The images go to the Hub's RAM first and are checked there; then
    /// the Hub's rescue tool writes them (about 15 minutes) and restarts. Do not cut the
    /// power until the Hub runs the stock firmware. Without --yes the files and the Hub
    /// are checked; nothing changes.
    Rollback {
        /// The Hub's address.
        ip: String,

        /// The switch's backup folder; by default the newest complete one of this Hub
        /// in backups/ of the Harmony-NG folder.
        #[arg(long, value_name = "DIR")]
        backup: Option<std::path::PathBuf>,

        /// For a backup without data.bin and cache.bin: erase the data and cache
        /// partitions instead (the stock firmware then starts like a new Hub).
        #[arg(long)]
        factory_fresh: bool,

        /// The private key to log in with; by default this computer's newest
        /// harmony_owner key in ~/.ssh.
        #[arg(long, value_name = "KEY")]
        key: Option<std::path::PathBuf>,

        /// Go ahead: without it nothing on the Hub changes.
        #[arg(long)]
        yes: bool,
    },

    /// Put a stock backup back on a Hub on the stock firmware, over SSH.
    ///
    /// For a Hub that runs Logitech's firmware and answers SSH: one rooted with
    /// `hng hub root` (a Hub reset to its factory state: root it first) or put back with
    /// `hng hub rollback`. Stops every program but the SSH server, empties /cache, writes
    /// the backup's /cache and /data and restarts the Hub into the stock firmware with
    /// that setup. Without --yes the backup is checked; nothing on the Hub changes.
    RestoreStock {
        /// The Hub's address.
        ip: String,

        /// The stock backup (a .tar); by default the one tools/restore_stock.py takes:
        /// stock_hub_backup_latest.tar, else the newest of this Hub, in backups/.
        #[arg(long, value_name = "TAR")]
        backup: Option<std::path::PathBuf>,

        /// A copy of the stock files (stock_resources_<mac>.tar), for a Hub whose
        /// /data/resources was emptied; by default one is looked for when needed.
        #[arg(long, value_name = "TAR")]
        stock_resources: Option<std::path::PathBuf>,

        /// Also remove the SSH server: the Hub is left as Logitech made it.
        #[arg(long)]
        pure_stock: bool,

        /// The private key to log in with; by default this computer's newest
        /// harmony_owner key in ~/.ssh.
        #[arg(long, value_name = "KEY")]
        key: Option<std::path::PathBuf>,

        /// Go ahead: without it nothing on the Hub changes.
        #[arg(long)]
        yes: bool,
    },

    /// Install Harmony-NG on a Hub on the Linux 6.18 system, over SSH.
    ///
    /// Backs up the Hub's setup to backups/ of the Harmony-NG folder, stops its
    /// services, copies the programs, scripts, settings, web UI and icons (each only
    /// when it differs from the Hub's copy, checked with MD5 on the Hub), and starts
    /// the services again. Whatever ends it early, the services are started again.
    /// The files come from the Harmony-NG folder this runs from (a release, or a
    /// checkout's payload/). A Hub on the stock kernel is refused: switch it first
    /// with `hng hub system`. The Logitech setup on a Hub that has no Harmony-NG
    /// setup yet (its devices, activities and remote maps) is brought in, unless
    /// --start-fresh leaves it out.
    Deploy {
        /// The Hub's address.
        ip: String,

        /// The Harmony-NG folder to deploy from; by default the one found from here
        /// or from hng's own folder.
        #[arg(long, value_name = "DIR")]
        from: Option<std::path::PathBuf>,

        /// The private key to log in with; by default this computer's newest
        /// harmony_owner key in ~/.ssh.
        #[arg(long, value_name = "KEY")]
        key: Option<std::path::PathBuf>,

        /// Leave out the Logitech setup already on the Hub (a second-hand Hub's
        /// devices and activities), now and in later deploys.
        #[arg(long, conflicts_with = "import_stock_setup")]
        start_fresh: bool,

        /// Bring in the Logitech setup an earlier --start-fresh left out.
        #[arg(long)]
        import_stock_setup: bool,

        /// Deploy without backing up the Hub's setup first.
        #[arg(long)]
        no_backup: bool,

        /// Do not compare the Hub's kernel and root file system with the images
        /// in the Harmony-NG folder first.
        #[arg(long)]
        skip_kernel_check: bool,
    },

    /// Put a Hub's setup back from one of its setup backups, over SSH.
    ///
    /// The backups are the ones `hng hub deploy` takes (backups/hub_backup_<mac>_<date>.tar
    /// in the Harmony-NG folder); by default the newest of this Hub. Only the setup
    /// goes back: devices, activities, settings, remote maps, Bluetooth keys, the web
    /// UI's users and sign-in, custom icons and the plugins' data. Never the programs,
    /// the plugins themselves or who can log in over SSH; the network settings only
    /// with --network. The Hub's current setup is backed up first, and Harmony-NG is
    /// started again whatever happens. A backup of another Hub is refused unless
    /// --other-hub.
    RestoreSetup {
        /// The Hub's address.
        ip: String,

        /// The setup backup to put back; by default this Hub's newest in backups/.
        #[arg(long, value_name = "TAR")]
        backup: Option<std::path::PathBuf>,

        /// Where to look for backups and save the backup of the current setup; by
        /// default backups/ of the Harmony-NG folder.
        #[arg(long, value_name = "DIR")]
        dir: Option<std::path::PathBuf>,

        /// The private key to log in with; by default this computer's newest
        /// harmony_owner key in ~/.ssh.
        #[arg(long, value_name = "KEY")]
        key: Option<std::path::PathBuf>,

        /// Also put back the Ethernet and Wi-Fi settings.
        #[arg(long)]
        network: bool,

        /// Allow a backup of another Hub (its id, remotes and Bluetooth keys come too).
        #[arg(long)]
        other_hub: bool,
    },

    /// Set the Wi-Fi network of a Hub on USB (2.4 GHz networks only).
    ///
    /// The password is asked without showing it. For scripts, put it in the
    /// environment variable HNG_WIFI_PASSWORD, or pass --password-stdin and
    /// write it on standard input. There is no option that takes the password
    /// itself: it would stay in the shell history and the process list.
    Wifi {
        /// The network's name.
        #[arg(long)]
        ssid: String,

        /// How the network is secured.
        #[arg(long, value_enum, ignore_case = true, default_value = "wpa2-psk")]
        encryption: EncryptionArg,

        /// Read the password from the first line of standard input.
        #[arg(long)]
        password_stdin: bool,

        /// How long to wait for the Hub to get an address, in seconds.
        #[arg(long, value_name = "SECONDS", default_value_t = 40)]
        wait: u64,
    },

    /// Reset or turn off Hub web UI sign-in over SSH (owner lockout recovery).
    ///
    /// Connects over SSH as root using your owner key and runs `hub_user.sh`
    /// on the Hub. Pass --disable to turn sign-in off, or set an admin account
    /// (default username: admin) with --password-stdin or an interactive prompt.
    ResetAuth {
        /// The Hub's address, for example 192.168.1.10.
        #[arg(long, value_name = "IP")]
        host: String,

        /// The private SSH key to log in with; by default this computer's
        /// newest harmony_owner key in ~/.ssh.
        #[arg(long, value_name = "KEY")]
        key: Option<std::path::PathBuf>,

        /// Turn sign-in off on the Hub while keeping stored accounts.
        #[arg(long, conflicts_with_all = ["username", "password_stdin"])]
        disable: bool,

        /// Admin account name to create or update (default: admin).
        #[arg(long, value_name = "USER")]
        username: Option<String>,

        /// Read the new admin password from standard input (first line).
        #[arg(long)]
        password_stdin: bool,
    },

    /// Query, download, or flash official Logitech stock firmware (.hfw2) over USB HID.
    Firmware {
        #[command(subcommand)]
        command: FirmwareCommand,
    },

    /// List the Harmony-NG Hubs that answer on the local network (mDNS).
    Discover {
        /// How long to listen for answers, in seconds.
        #[arg(
            long,
            value_name = "SECONDS",
            default_value_t = 3,
            value_parser = clap::value_parser!(u64).range(1..=60)
        )]
        wait: u64,
    },
}

#[derive(Debug, Subcommand)]
enum FirmwareCommand {
    /// Query Logitech's update service (SUS) for the latest official firmware of a skin.
    Check {
        /// Hardware skin ID (default: 97 for standard Hub, 106 for Creemore, 115 for Pro 2400).
        #[arg(long, default_value_t = hng_core::stock_fw::DEFAULT_HUB_SKIN)]
        skin: u32,
    },

    /// Download an official .hfw2 firmware bundle from Logitech's update service.
    Download {
        /// Hardware skin ID (default: 97).
        #[arg(long, default_value_t = hng_core::stock_fw::DEFAULT_HUB_SKIN)]
        skin: u32,

        /// Destination file or directory (default: firmware/hub_<skin>_<version>.hfw2).
        #[arg(long, value_name = "PATH")]
        out: Option<std::path::PathBuf>,
    },

    /// Flash a local .hfw2 firmware bundle to a connected stock Hub over USB HID.
    Flash {
        /// Path to the .hfw2 bundle to flash.
        #[arg(value_name = "FILE")]
        file: std::path::PathBuf,

        /// Validate the bundle and intended skins against the connected Hub without writing.
        #[arg(long)]
        dry_run: bool,

        /// Flash even if the bundle's intended skins do not list the Hub's skin.
        #[arg(long)]
        force: bool,

        /// Go ahead: without it (unless --dry-run) nothing is written to the Hub.
        #[arg(long)]
        yes: bool,
    },
}

/// The `--encryption` values, named as the Python tool and the Hub name them.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum EncryptionArg {
    #[value(name = "wpa2-psk")]
    Wpa2Psk,
    #[value(name = "wpa-psk")]
    WpaPsk,
    #[value(name = "none")]
    None,
}

impl From<EncryptionArg> for Encryption {
    fn from(value: EncryptionArg) -> Self {
        match value {
            EncryptionArg::Wpa2Psk => Encryption::Wpa2Psk,
            EncryptionArg::WpaPsk => Encryption::WpaPsk,
            EncryptionArg::None => Encryption::Open,
        }
    }
}

/// The environment variable that may hold the Wi-Fi password.
const PASSWORD_ENV: &str = "HNG_WIFI_PASSWORD";

/// Reads an argument with the type's own parser, whose message names the
/// valid values.
fn parse<T: std::str::FromStr<Err = Error>>(value: &str) -> Result<T, String> {
    value.parse().map_err(|error: Error| error.report().message)
}

/// Whether a file is named as a release's signed staging archive, which carries
/// its own signed manifest.
fn is_staging_archive(file: &std::path::Path) -> bool {
    file.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with("ota-staging-") && name.ends_with(".tar.gz"))
}

fn main() -> ExitCode {
    // `args_os` rather than `args`: a non-UTF-8 argument must reach clap, which
    // reports it as a usage error instead of panicking here.
    let json = std::env::args_os().any(|argument| argument == "--json");

    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => return exit_on_parse_error(error, json),
    };

    match run(&cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            print_error(&error, cli.json);
            ExitCode::from(error.exit_code())
        }
    }
}

/// Prints what `Cli::try_parse` returned. Help and version output go to stdout
/// with exit code 0; usage errors go to stderr with exit code 2, as the JSON
/// error object when `--json` was requested.
fn exit_on_parse_error(error: clap::Error, json: bool) -> ExitCode {
    if !error.use_stderr() {
        return match error.print() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => exit_on_stdout_error(error, json),
        };
    }

    if json {
        let usage = Error::InvalidArguments {
            message: first_error_line(&error),
        };

        print_error(&usage, true);
        ExitCode::from(usage.exit_code())
    } else {
        // A usage message that cannot reach stderr still keeps clap's code.
        let _ = error.print();
        ExitCode::from(error.exit_code() as u8)
    }
}

/// Returns clap's first error line without its `error: ` prefix; the usage and
/// "For more information" lines belong to the plain-text output only.
fn first_error_line(error: &clap::Error) -> String {
    let text = error.to_string();
    let line = text.lines().next().unwrap_or_default();
    let line = line.trim();

    line.strip_prefix("error: ").unwrap_or(line).to_owned()
}

fn run(cli: &Cli) -> Result<(), Error> {
    match &cli.command {
        Command::Version => print_result(&VersionInfo::current(), cli.json),
        Command::Hub {
            command: HubCommand::Discover { wait },
        } => print_result(&hub::discover(Duration::from_secs(*wait))?, cli.json),
        Command::Hub {
            command: HubCommand::Status { usb, ip },
        } => {
            if *usb {
                let status = hng_core::hub::status::over_usb()?;
                return print_result(&status, cli.json);
            }
            if let Some(ip) = ip {
                let host = hng_core::net::Host::parse(ip)?;
                let status = hng_core::hub::status::over_network(&host)?;
                return print_result(&status, cli.json);
            }
            Err(hub_status_not_implemented())
        }
        Command::Hub {
            command: HubCommand::SshKey { key },
        } => {
            let text = std::fs::read_to_string(key).map_err(|error| Error::InvalidArguments {
                message: format!("cannot read {}: {error}", key.display()),
            })?;
            let key = PublicKey::parse(&text).map_err(|error| Error::InvalidArguments {
                message: format!("{}: {error}", key.display()),
            })?;
            let installed = hng_core::hub::ssh_key::install_over_usb(&key)?;
            print_result(&installed, cli.json)
        }
        Command::Hub {
            command:
                HubCommand::Root {
                    pubkey,
                    ip,
                    lan,
                    model,
                    no_reboot,
                    yes,
                },
        } => hub_root(
            pubkey.as_deref(),
            ip.as_deref(),
            lan.as_deref(),
            model.as_deref(),
            *no_reboot,
            *yes,
            cli.json,
        ),
        Command::Remote {
            command: RemoteCommand::Kernel6 { folder, yes },
        } => remote_kernel6(folder.as_deref(), *yes, cli.json),
        Command::Hub {
            command:
                HubCommand::BackupSettings {
                    ip,
                    model,
                    dir,
                    key,
                },
        } => backup_settings(ip, model, dir, key.as_deref(), cli.json),
        Command::Hub {
            command:
                HubCommand::Backup {
                    ip,
                    dir,
                    key,
                    busybox,
                    update_latest,
                },
        } => hub_backup(
            ip,
            dir.as_deref(),
            key.as_deref(),
            busybox.as_deref(),
            *update_latest,
            cli.json,
        ),
        Command::Hub {
            command:
                HubCommand::System {
                    ip,
                    files,
                    dir,
                    key,
                    force,
                    yes,
                },
        } => hub_system(
            ip,
            files.as_deref(),
            dir.as_deref(),
            key.as_deref(),
            (*force, *yes),
            cli.json,
        )
        .map(|_| ()),
        Command::Hub {
            command:
                HubCommand::Update {
                    ip,
                    key,
                    yes,
                    use_icon_space,
                },
        } => hub_update(ip, key.as_deref(), *yes, *use_icon_space, cli.json),
        Command::Hub {
            command:
                HubCommand::Rollback {
                    ip,
                    backup,
                    factory_fresh,
                    key,
                    yes,
                },
        } => hub_rollback(
            ip,
            backup.as_deref(),
            *factory_fresh,
            key.as_deref(),
            *yes,
            cli.json,
        ),
        Command::Hub {
            command:
                HubCommand::RestoreStock {
                    ip,
                    backup,
                    stock_resources,
                    pure_stock,
                    key,
                    yes,
                },
        } => hub_restore_stock(
            ip,
            backup.as_deref(),
            stock_resources.as_deref(),
            *pure_stock,
            key.as_deref(),
            *yes,
            cli.json,
        ),
        Command::Hub {
            command:
                HubCommand::Deploy {
                    ip,
                    from,
                    key,
                    start_fresh,
                    import_stock_setup,
                    no_backup,
                    skip_kernel_check,
                },
        } => hub_deploy(
            ip,
            from.as_deref(),
            key.as_deref(),
            DeployChoices {
                start_fresh: *start_fresh,
                import_stock_setup: *import_stock_setup,
                no_backup: *no_backup,
                kernel_check: !*skip_kernel_check,
            },
            cli.json,
        ),
        Command::Hub {
            command:
                HubCommand::RestoreSetup {
                    ip,
                    backup,
                    dir,
                    key,
                    network,
                    other_hub,
                },
        } => hub_restore_setup(
            ip,
            backup.as_deref(),
            dir.as_deref(),
            key.as_deref(),
            (*network, *other_hub),
            cli.json,
        ),
        Command::Hub {
            command:
                HubCommand::Wifi {
                    ssid,
                    encryption,
                    password_stdin,
                    wait,
                },
        } => {
            let encryption = Encryption::from(*encryption);
            let password = if encryption == Encryption::Open {
                String::new()
            } else {
                wifi_password(ssid, *password_stdin)?
            };
            let credentials = Credentials::new(ssid, &password, encryption).map_err(|error| {
                Error::InvalidArguments {
                    message: error.to_string(),
                }
            })?;
            drop(password);
            // progress goes to stderr: stdout carries only the result
            let json = cli.json;
            let change = hng_core::hub::wifi::set_over_usb(
                &credentials,
                std::time::Duration::from_secs(*wait),
                || {
                    if !json {
                        let _ = writeln!(
                            io::stderr().lock(),
                            "Sending the settings for '{ssid}'; the Hub tests the network \
                             first (up to about 15 s)..."
                        );
                    }
                },
            )?;
            if change.succeeded() {
                print_result(&change, cli.json)
            } else {
                Err(Error::CheckFailed {
                    message: change.render_text(),
                })
            }
        }
        Command::Hub {
            command:
                HubCommand::ResetAuth {
                    host,
                    key,
                    disable,
                    username,
                    password_stdin,
                },
        } => hub_reset_auth(
            host,
            key.as_deref(),
            *disable,
            username.as_deref(),
            *password_stdin,
            cli.json,
        ),
        Command::Hub {
            command: HubCommand::Firmware { command },
        } => hub_firmware(command, cli.json),
        Command::Release {
            command:
                ReleaseCommand::Verify {
                    file: Some(file),
                    sums,
                    signature,
                    require_signature,
                    ..
                },
        } if sums.is_some()
            || signature.is_some()
            || *require_signature
            || !is_staging_archive(file) =>
        {
            let verified = release::sums::verify(&release::sums::Request {
                asset: file.clone(),
                sums: sums.clone(),
                signature: signature.clone(),
                require_signature: *require_signature,
            })?;
            print_result(&verified, cli.json)
        }
        Command::Release { command } => {
            let ReleaseCommand::Verify {
                file,
                release,
                channel,
                platform,
                source,
                ..
            } = command;
            let verifier = Verifier::new(Keys::project(), channel.clone());
            let work = std::env::temp_dir();
            let verified = match (file, release) {
                (Some(bundle), _) => verifier.open(bundle, &work)?,
                (None, Some(version)) => {
                    verifier.download(&Source::github_release(version)?, &work)?
                }
                (None, None) => {
                    let source = Source::for_channel(channel, *platform, source.as_deref())?;
                    verifier.download(&source, &work)?
                }
            };
            print_result(&verified, cli.json)
        }
        Command::Fastboot { udp, command } => run_fastboot(udp.as_deref(), command, cli.json),
    }
}

/// How long an `oem run:` may take: a `dhcp` without a link gives up after about 30 s.
const OEM_RUN_TIMEOUT: Duration = Duration::from_secs(120);

fn run_fastboot(udp: Option<&str>, command: &FastbootCommand, json: bool) -> Result<(), Error> {
    if let FastbootCommand::Devices { wait } = command {
        return print_result(&fastboot::devices(Duration::from_secs(*wait))?, json);
    }
    let mut fb = fastboot::open(udp)?;
    let started = Instant::now();
    let mut progress = progress_printer(json);
    let outcome = match command {
        FastbootCommand::Devices { .. } => unreachable!("listed above"),
        FastbootCommand::Getvar { name } => {
            let line = format!("getvar:{name}");
            let reply = fb.command(&line, fastboot::COMMAND_TIMEOUT)?;
            Outcome::new(line, reply, None, started)
        }
        FastbootCommand::OemRun { command } => {
            let line = command.join(" ");
            let reply = fb.oem_run(&line, OEM_RUN_TIMEOUT)?;
            Outcome::new(format!("oem run:{line}"), reply, None, started)
        }
        FastbootCommand::Stage { file } => {
            let data = std::fs::read(file).map_err(Error::Io)?;
            fb.download(&data, &mut progress)?;
            let reply = Reply {
                message: String::new(),
                info: Vec::new(),
            };
            let line = format!("download:{:08x}", data.len());
            Outcome::new(line, reply, Some(data.len() as u64), started)
        }
        FastbootCommand::Flash { partition, file } => {
            let data = std::fs::read(file).map_err(Error::Io)?;
            let reply = fb.flash(partition, &data, &mut progress)?;
            Outcome::new(
                format!("flash:{partition}"),
                reply,
                Some(data.len() as u64),
                started,
            )
        }
        FastbootCommand::Reboot { bootloader } => {
            let line = if *bootloader {
                "reboot-bootloader"
            } else {
                "reboot"
            };
            let reply = fb.command(line, fastboot::COMMAND_TIMEOUT)?;
            Outcome::new(line, reply, None, started)
        }
        FastbootCommand::Continue => {
            let reply = fb.command("continue", fastboot::COMMAND_TIMEOUT)?;
            Outcome::new("continue", reply, None, started)
        }
    };
    print_result(&outcome, json)
}

/// Prints the progress of a download to stderr in steps of 10 %, in text mode only.
fn progress_printer(json: bool) -> impl FnMut(u64, u64) {
    let mut shown = None;
    move |done, total| {
        let percent = (done * 100).checked_div(total).unwrap_or(100);
        if json || shown.is_some_and(|last| percent < last + 10 && percent != 100) {
            return;
        }
        if shown != Some(percent) {
            shown = Some(percent);
            let _ = writeln!(io::stderr().lock(), "sending: {percent} % of {total} bytes");
        }
    }
}

fn hub_firmware(command: &FirmwareCommand, json: bool) -> Result<(), Error> {
    use hng_core::stock_fw::{self, DefaultHttpClient, FlashOptions, FlashStage};

    match command {
        FirmwareCommand::Check { skin } => {
            let http = DefaultHttpClient::new();
            let found = stock_fw::latest_firmware_for_hub(&http, *skin, stock_fw::DEFAULT_HUB_SKIN)
                .map_err(|e| Error::Device {
                    message: e.to_string(),
                })?;
            let release = found.ok_or_else(|| Error::Device {
                message: format!("Logitech update service returned no firmware for skin {skin}"),
            })?;
            print_result(&release, json)
        }
        FirmwareCommand::Download { skin, out } => {
            let http = DefaultHttpClient::new();
            let release =
                stock_fw::latest_firmware_for_hub(&http, *skin, stock_fw::DEFAULT_HUB_SKIN)
                    .map_err(|e| Error::Device {
                        message: e.to_string(),
                    })?
                    .ok_or_else(|| Error::Device {
                        message: format!(
                            "Logitech update service returned no firmware for skin {skin}"
                        ),
                    })?;
            let dest = match out {
                Some(p) if p.is_dir() => {
                    p.join(format!("hub_{}_{}.hfw2", release.skin, release.id))
                }
                Some(p) => p.clone(),
                None => std::path::PathBuf::from("firmware")
                    .join(format!("hub_{}_{}.hfw2", release.skin, release.id)),
            };
            let mut last_pct = usize::MAX;
            stock_fw::download_bundle(&http, &release.uri, &dest, &mut |got, total| {
                if !json {
                    if let Some(total) = total.filter(|&t| t > 0) {
                        let pct = ((got * 100) / total) as usize;
                        if pct != last_pct && (pct == 100 || pct.is_multiple_of(10)) {
                            eprint!("\rDownloading {}: {pct}%", dest.display());
                            let _ = io::stderr().flush();
                            last_pct = pct;
                        }
                    }
                }
            })
            .map_err(|e| Error::Device {
                message: e.to_string(),
            })?;
            if !json && last_pct != usize::MAX {
                eprintln!();
            }
            print_result(&release, json)
        }
        FirmwareCommand::Flash {
            file,
            dry_run,
            force,
            yes,
        } => {
            if !*dry_run && !*yes {
                return Err(Error::InvalidArguments {
                    message: "flashing stock firmware writes to the Hub and reboots it into its \
                              bootloader updater: run again with --yes (or --dry-run to validate)"
                        .to_owned(),
                });
            }
            let bundle = stock_fw::parse_hfw2_file(file).map_err(|e| Error::InvalidArguments {
                message: e.to_string(),
            })?;
            let options = FlashOptions {
                dry_run: *dry_run,
                force: *force,
                fallback_skin: None,
            };
            let mut last_pct = usize::MAX;
            let flashed = stock_fw::flash_hub_over_usb(&bundle, &options, &mut |stage| {
                if json {
                    return;
                }
                match stage {
                    FlashStage::ResettingFs => eprintln!("Resetting USB filesystem..."),
                    FlashStage::Writing { image, sent, total } => {
                        let pct = sent * 100 / total.max(1);
                        if pct != last_pct && (pct == 100 || pct.is_multiple_of(10)) {
                            eprint!("\rWriting {image}: {pct}%");
                            let _ = io::stderr().flush();
                            last_pct = pct;
                        }
                    }
                    FlashStage::VerifyingChecksum { image } => {
                        if last_pct != usize::MAX {
                            eprintln!();
                            last_pct = usize::MAX;
                        }
                        eprintln!("Verifying checksum for {image}...");
                    }
                    FlashStage::FinalizingReset => {
                        eprintln!("Triggering bootloader flash and reboot...");
                    }
                }
            })
            .map_err(|e| Error::Device {
                message: e.to_string(),
            })?;
            print_result(&flashed, json)
        }
    }
}

/// `hng hub root`: everything that can be checked here is, before USB or LAN is opened.
fn hub_root(
    pubkey: Option<&std::path::Path>,
    ip: Option<&str>,
    lan: Option<&str>,
    model: Option<&str>,
    no_reboot: bool,
    yes: bool,
    json: bool,
) -> Result<(), Error> {
    use hng_core::hub::lan_root::{self, Stage as LanStage};
    use hng_core::hub::root::{self, SshWait, Stage};

    let host = ip.map(hng_core::net::Host::parse).transpose()?;
    if lan.is_some() && model.is_none() {
        return Err(Error::InvalidArguments {
            message: "--lan requires --model (standard or pro-2400)".to_owned(),
        });
    }
    if !yes {
        return Err(Error::InvalidArguments {
            message: "rooting changes the Hub (Dropbear staged, the boot trigger armed, a \
                      restart): run again with --yes to go ahead"
                .to_owned(),
        });
    }
    let lan_target = if let Some(lan_ip) = lan {
        use std::io::{BufRead, Read};
        let model_arg = model.ok_or_else(|| Error::InvalidArguments {
            message: "--lan requires --model (standard or pro-2400)".to_owned(),
        })?;
        note(json, "Enter the expected factory serial on stdin");
        let mut serial = String::new();
        io::stdin()
            .lock()
            .take(24)
            .read_line(&mut serial)
            .map_err(Error::Io)?;
        let selection =
            hng_core::hub::stock_export::lan::Selection::new(lan_ip, &serial, model_arg)
                .ok_or_else(|| {
                    Error::InvalidArguments {
            message:
                "Expected a private IPv4 address, 21-character factory serial, and supported model"
                    .to_owned(),
        }
                })?;
        Some(selection)
    } else {
        None
    };

    let key = match pubkey {
        Some(path) => {
            let text = std::fs::read_to_string(path).map_err(|error| Error::InvalidArguments {
                message: format!("cannot read {}: {error}", path.display()),
            })?;
            PublicKey::parse(&text).map_err(|error| Error::InvalidArguments {
                message: format!("{}: {error}", path.display()),
            })?
        }
        None => {
            let owner = hng_core::owner_key::find_or_create(&hng_core::owner_key::ssh_dir()?)?;
            note(
                json,
                &format!(
                    "{} the key {}",
                    if owner.created { "Made" } else { "Using" },
                    owner.public_path.display()
                ),
            );
            owner.public
        }
    };

    if let Some(selection) = lan_target {
        let lan_host = hng_core::net::Host::parse(&selection.ip().to_string())?;
        let mut last_tenth = None;
        let rooted = lan_root::root_over_lan(
            &lan_host,
            selection.unit(),
            selection.model(),
            &key,
            &mut |stage| match stage {
                LanStage::Connecting => note(json, "Connecting to Hub over LAN"),
                LanStage::Probing => note(json, "Verifying Hub identity and model"),
                LanStage::Arming => note(json, "Arming SSH boot trigger"),
                LanStage::Staging { sent, total } => {
                    let tenth = sent * 10 / total.max(1);
                    if last_tenth != Some(tenth) {
                        last_tenth = Some(tenth);
                        note(json, &format!("Staging Dropbear: {}%", tenth * 10));
                    }
                }
                LanStage::Triggering => note(json, "Starting Dropbear SSH on the Hub"),
                LanStage::WaitingForSsh => note(json, "Waiting for SSH on port 22"),
            },
        )
        .map_err(|e| Error::NotReady {
            message: e.to_string(),
        })?;
        return print_result(&rooted, json);
    }

    let mut last_tenth = None;
    let mut rooted = root::root_over_usb(&key, !no_reboot, &mut |stage| match stage {
        Stage::Staging { sent, total } => {
            let tenth = sent * 10 / total.max(1);
            if last_tenth != Some(tenth) {
                last_tenth = Some(tenth);
                note(json, &format!("Staging Dropbear: {}%", tenth * 10));
            }
        }
        Stage::Arming => note(json, "Arming the boot trigger"),
        Stage::Restarting => note(json, "Restarting the Hub"),
    })?;

    let wait_at = match (&host, rooted.address.as_deref()) {
        (Some(host), _) => Some(host.clone()),
        (None, Some(address)) => hng_core::net::Host::parse(address).ok(),
        (None, None) => None,
    };
    if rooted.restarted {
        if let Some(host) = wait_at {
            note(json, "Waiting for SSH (up to about two minutes)");
            let wait = root::wait_for_ssh(&host)?;
            let host = host.as_str();
            rooted.address = Some(host.to_owned());
            rooted.ssh = Some(wait);
            match wait {
                SshWait::Up => {}
                SshWait::NeverWentDown => {
                    return Err(Error::CheckFailed {
                        message: format!(
                            "port 22 at {host} stayed open: the Hub did not seem to restart. \
                             Is that the Hub's address?"
                        ),
                    });
                }
                SshWait::NotUp => {
                    return Err(Error::CheckFailed {
                        message: format!(
                            "the Hub restarted but SSH did not answer at {host}: give it a \
                             minute more and try `ssh root@{host}`; if it stays closed, the \
                             stock system did not run the payload"
                        ),
                    });
                }
            }
        }
    }
    print_result(&rooted, json)
}

/// The private key to log in with: `--key`, or the newest harmony_owner key in ~/.ssh.
fn private_key(key: Option<&std::path::Path>) -> Result<std::path::PathBuf, Error> {
    if let Some(path) = key {
        return Ok(path.to_owned());
    }
    let owner = hng_core::owner_key::find(&hng_core::owner_key::ssh_dir()?)?;
    owner
        .map(|k| k.private_path)
        .ok_or_else(|| Error::NotReady {
            message: "no harmony_owner key in ~/.ssh: the Hub was rooted with another key; \
                      name its private key with --key"
                .to_owned(),
        })
}

fn known_hosts() -> Result<std::path::PathBuf, Error> {
    hng_core::hub_ssh::known_hosts_file().ok_or_else(|| Error::InvalidArguments {
        message: "no home folder for ~/.ssh/harmony_ng_known_hosts: set HARMONY_KNOWN_HOSTS"
            .to_owned(),
    })
}

/// `hng hub deploy`'s switches.
struct DeployChoices {
    start_fresh: bool,
    import_stock_setup: bool,
    no_backup: bool,
    kernel_check: bool,
}

fn hub_deploy(
    ip: &str,
    from: Option<&std::path::Path>,
    key: Option<&std::path::Path>,
    choices: DeployChoices,
    json: bool,
) -> Result<(), Error> {
    use hng_core::hub::deploy::{self, Payload, Request, Stage, StockSetup};

    let host = hng_core::net::Host::parse(ip)?;
    let folder = from
        .map(std::path::Path::to_owned)
        .or_else(hng_core::hub::backup::harmony_folder)
        .ok_or_else(|| Error::NotReady {
            message: "the Harmony-NG folder was not found (from here or from hng's own folder): \
                      run from it, or name it with --from"
                .to_owned(),
        })?;
    let payload = Payload::in_folder(&folder);
    // before any connection: a folder without the programs is named at once
    let missing = payload.missing();
    if !missing.is_empty() {
        return Err(deploy::DeployError::Files {
            folder: payload.bin.clone(),
            layout: payload.layout,
            missing,
        }
        .into());
    }
    let key = private_key(key)?;
    let known_hosts = known_hosts()?;
    let request = Request {
        backups: (!choices.no_backup).then(|| folder.join(hng_core::hub::backup::BACKUP_DIR)),
        stock_setup: if choices.start_fresh {
            StockSetup::StartFresh
        } else if choices.import_stock_setup {
            StockSetup::Import
        } else {
            StockSetup::Keep
        },
        kernel_check: choices.kernel_check,
        known_hosts: Some(known_hosts.clone()),
    };

    note(json, &format!("Connecting to {}", host.as_str()));
    let mut session = hng_core::hub_ssh::Session::connect(&host, &key, &known_hosts)?;
    let mut last = String::new();
    let mut progress = |stage: Stage| {
        let words = match stage {
            Stage::Checking => "Checking the Hub and the files".to_owned(),
            Stage::BackingUp { .. } => "Backing up the Hub's setup".to_owned(),
            Stage::Stopping => "Stopping the Hub's services".to_owned(),
            Stage::Sending { file, .. } => format!("Copying {file}"),
            Stage::Restarting => "Starting the services again".to_owned(),
        };
        if words != last {
            note(json, &words);
            last = words;
        }
    };
    let done = deploy::deploy(
        &mut session,
        &payload,
        &request,
        &mut std::thread::sleep,
        &mut progress,
    )?;
    print_result(&done, json)
}

fn hub_restore_setup(
    ip: &str,
    backup: Option<&std::path::Path>,
    dir: Option<&std::path::Path>,
    key: Option<&std::path::Path>,
    (network, other_hub): (bool, bool),
    json: bool,
) -> Result<(), Error> {
    use hng_core::hub::setup_restore::{self, Request, Stage};

    let host = hng_core::net::Host::parse(ip)?;
    let folder = hng_core::hub::backup::harmony_folder();
    let dir = dir
        .map(std::path::Path::to_owned)
        .or_else(|| {
            folder
                .as_ref()
                .map(|f| f.join(hng_core::hub::backup::BACKUP_DIR))
        })
        .unwrap_or_else(|| std::path::PathBuf::from(hng_core::hub::backup::BACKUP_DIR));
    if let Some(path) = backup {
        // a backup that cannot be put back is named before any connection
        setup_restore::setup_archive(path, network)?;
    }
    let key = private_key(key)?;
    let known_hosts = known_hosts()?;
    note(json, &format!("Connecting to {}", host.as_str()));
    let mut session = hng_core::hub_ssh::Session::connect(&host, &key, &known_hosts)?;
    let backup = match backup {
        Some(path) => path.to_owned(),
        None => {
            let tag = hng_core::hub::config_backup::hub_tag(&mut session)?;
            setup_restore::setup_backups(&dir, Some(&tag))
                .into_iter()
                .next()
                .ok_or_else(|| Error::NotReady {
                    message: format!(
                        "no setup backup of this Hub ({tag}) in {}: name one with --backup",
                        dir.display()
                    ),
                })?
        }
    };
    note(json, &format!("Putting back {}", backup.display()));
    let request = Request {
        backup,
        dir,
        busybox: hng_core::hub::backup::find_stock_busybox(folder.as_deref()),
        network,
        other_hub,
    };
    let mut progress = |stage: Stage| {
        note(
            json,
            match stage {
                Stage::Checking => "Checking the backup and the Hub",
                Stage::BackingUp => "Backing up the Hub's current setup",
                Stage::Sending => "Copying the setup to the Hub",
                Stage::Restoring => "Stopping Harmony-NG and putting the setup back",
                Stage::Starting => "Starting Harmony-NG again",
            },
        );
    };
    let done = setup_restore::restore(
        &mut session,
        &request,
        &mut std::thread::sleep,
        &mut progress,
    )?;
    print_result(&done, json)
}

/// `hng hub system`; `print`: show the result (`hng hub update` goes on to the deploy). Returns
/// whether the Hub was changed.
fn hub_system(
    ip: &str,
    files: Option<&std::path::Path>,
    dir: Option<&std::path::Path>,
    key: Option<&std::path::Path>,
    (force, yes): (bool, bool),
    json: bool,
) -> Result<bool, Error> {
    run_system(ip, files, dir, key, (force, yes, false), json, true)
}

fn run_system(
    ip: &str,
    files: Option<&std::path::Path>,
    dir: Option<&std::path::Path>,
    key: Option<&std::path::Path>,
    (force, yes, use_icon_space): (bool, bool, bool),
    json: bool,
    print: bool,
) -> Result<bool, Error> {
    use hng_core::hub::system::{self, Files, Installed, Plan, Stage};
    use hng_core::hub_ssh::{Remote, Session};

    let host = hng_core::net::Host::parse(ip)?;
    let folder = hng_core::hub::backup::harmony_folder();
    let files = match (files, folder.as_deref()) {
        (Some(files), folder) => Files::in_dir(files, folder),
        (None, Some(folder)) => Files::in_folder(folder),
        (None, None) => {
            return Err(Error::NotReady {
                message: "the Harmony-NG folder was not found (from here or from hng's own \
                          folder): run from it, or name the system's files with --files"
                    .to_owned(),
            });
        }
    };
    let images = files.load()?;
    let backups = dir.map(std::path::Path::to_owned).unwrap_or_else(|| {
        folder
            .as_deref()
            .unwrap_or(std::path::Path::new("."))
            .join(hng_core::hub::backup::BACKUP_DIR)
    });
    let key = private_key(key)?;
    let known_hosts = known_hosts()?;

    note(json, &format!("Connecting to {}", host.as_str()));
    let mut session = Session::connect(&host, &key, &known_hosts)?;
    let mut last = String::new();
    let mut progress = |stage: Stage| {
        let words = match stage {
            Stage::Checking => "Checking the Hub".to_owned(),
            Stage::BackingUp { part, .. } => format!("Backing up the {part} partition"),
            Stage::MakingRoom => "Stopping services, making room".to_owned(),
            Stage::Sending { what, sent, total } => {
                format!("Copying {what}: {}%", sent * 100 / total.max(1) / 25 * 25)
            }
            Stage::WritingKernel => "Writing the 6.18 kernel (do not cut the power)".to_owned(),
            Stage::Restarting => "Restarting the Hub".to_owned(),
            Stage::WaitingForHub => {
                "Waiting for the Hub to start its new system (a few minutes)".to_owned()
            }
        };
        if words != last {
            note(json, &words);
            last = words;
        }
    };
    let request = system::Request {
        backups,
        force,
        stock_root: None,
    };
    let mut asked: Option<Plan> = None;
    let icons = if use_icon_space && yes {
        let unit =
            hng_core::hub::unit_id::UnitId::from_session(&mut session)?.ok_or_else(|| {
                Error::NotReady {
                    message: "Cannot verify Hub identity".into(),
                }
            })?;
        Some(hng_core::hub::update_icons::Reserve::new(
            unit,
            &request.backups,
        ))
    } else {
        None
    };
    let installed = if let Some(save) = &icons {
        save.update(&mut session, &images, &request, &mut progress)?
    } else {
        system::install(
            &mut session,
            &images,
            &request,
            &mut |plan| {
                asked = Some(plan);
                yes
            },
            &mut progress,
        )?
    };
    let reconnect =
        || Session::connect(&host, &key, &known_hosts).map(|s| Box::new(s) as Box<dyn Remote>);
    match installed {
        Installed::Declined { .. } => {
            let plan = asked.unwrap_or(Plan::Update {
                kernel: false,
                root: false,
            });
            let what = match plan {
                Plan::Switch => "switch the Hub to the Linux 6.18 system".to_owned(),
                Plan::OneDataPartition => "move the Hub to one data partition".to_owned(),
                Plan::Update { kernel, root } => format!(
                    "write the Hub's {}",
                    match (kernel, root) {
                        (true, true) => "kernel and root file system",
                        (true, false) => "kernel",
                        _ => "root file system",
                    }
                ),
            };
            Err(Error::InvalidArguments {
                message: format!(
                    "this would {what} and restart it. {} Run again with --yes to go ahead",
                    plan.warning()
                ),
            })
        }
        Installed::Updated(updated) if !updated.restarts => {
            if print {
                print_result(&Installed::Updated(updated), json)?;
            } else {
                note(json, "The Hub's system is this release's already");
            }
            Ok(false)
        }
        Installed::Updated(updated) => {
            drop(session);
            let (mut back, _) =
                system::wait_back(&mut { reconnect }, &mut std::thread::sleep, &mut progress)?;
            if let Some(save) = &icons {
                save.verify(back.as_mut())?;
            }
            let done = system::finish_update(back.as_mut(), &images, updated, &mut progress);
            if let Some(save) = &icons {
                note(json, "Checking and restoring saved icons");
                save.restore(back.as_mut())?;
            }
            if print {
                print_result(&done, json)?;
            }
            Ok(true)
        }
        Installed::Switched(switched) => {
            drop(session);
            let (mut back, kernel) =
                system::wait_back(&mut { reconnect }, &mut std::thread::sleep, &mut progress)?;
            let done = system::finish(back.as_mut(), &images, switched, kernel, &mut progress);
            if print {
                print_result(&done, json)?;
            }
            Ok(true)
        }
    }
}

/// `hng remote kernel6`.
fn remote_kernel6(folder: Option<&std::path::Path>, yes: bool, json: bool) -> Result<(), Error> {
    use hng_core::remote::{self, system, Kernel6Stage};

    let folder = match folder {
        Some(f) => f.to_owned(),
        None => hng_core::hub::backup::harmony_folder().ok_or_else(|| Error::NotReady {
            message: "the Harmony-NG folder was not found: run from it, or name it with --folder"
                .to_owned(),
        })?,
    };
    let remote_dir = ["Remote files", "remote"]
        .iter()
        .map(|d| folder.join(d))
        .find(|d| d.is_dir())
        .ok_or_else(|| Error::NotReady {
            message: format!(
                "{} has no \"Remote files\" or remote/ folder",
                folder.display()
            ),
        })?;
    let version = std::fs::read_to_string(remote_dir.join("VERSION"))
        .map(|v| v.trim().to_owned())
        .map_err(|_| Error::NotReady {
            message: format!("{} has no VERSION", remote_dir.display()),
        })?;
    let failed = |e: remote::Kernel6Error| Error::NotReady {
        message: format!("remote: {e}"),
    };

    note(json, "Checking the remote on USB");
    let check = remote::kernel6_check(&folder, &version, None).map_err(failed)?;
    let what = match check.mode {
        system::Mode::Stock => "switch it to the Linux 6.18 system",
        system::Mode::Current => "update its Linux 6.18 system",
    };
    if !yes {
        let line = format!(
            "{} {} runs kernel {}: this would {what} and install the {version} runtime. {} \
             Run again with --yes to go ahead",
            check.model,
            &check.token[..8],
            check.release,
            system::WARNING
        );
        if json {
            println!(
                "{}",
                serde_json::json!({"check": check, "runtime": version, "next": line})
            );
        } else {
            println!("{line}");
        }
        return Ok(());
    }
    let mut last = String::new();
    let mut progress = |stage: Kernel6Stage| {
        let words = match stage {
            Kernel6Stage::Checking => "Checking the remote".to_owned(),
            Kernel6Stage::BackingUpFiles => "Backing up remote files".to_owned(),
            Kernel6Stage::Preparing => "Installing the stock-kernel part of the runtime".to_owned(),
            Kernel6Stage::System(s) => match s {
                system::Stage::Checking => "Checking for the switch".to_owned(),
                system::Stage::BackingUp { volume, .. } => {
                    format!("Backing up the {volume} volume")
                }
                system::Stage::KeepingStockKernel => "Keeping the stock kernel".to_owned(),
                system::Stage::Sending { what, sent, total } => {
                    format!("Copying {what}: {}%", sent * 100 / total.max(1) / 25 * 25)
                }
                system::Stage::WritingKernel => {
                    "Writing the 6.18 kernel (keep the remote on USB)".to_owned()
                }
                system::Stage::Restarting => "Restarting the remote".to_owned(),
                system::Stage::Waiting => "Waiting for the remote on its new system".to_owned(),
                system::Stage::Note(text) => format!("Note: {text}"),
            },
            Kernel6Stage::Deploying => "Installing the 6.18 runtime".to_owned(),
            Kernel6Stage::WaitingForUi => "Waiting for the remote's screen to start".to_owned(),
        };
        if words != last {
            note(json, &words);
            last = words;
        }
    };
    let done =
        remote::kernel6(&folder, &version, None, &check.token, &mut progress).map_err(failed)?;
    if json {
        println!(
            "{}",
            serde_json::json!({"model": done.model, "token": done.token, "installed": version})
        );
    } else {
        println!("{} is on Linux 6.18 with the {version} runtime", done.model);
    }
    Ok(())
}

/// `hng hub update`: the setup backed up, the system updated where it differs, the deploy.
fn hub_update(
    ip: &str,
    key: Option<&std::path::Path>,
    yes: bool,
    use_icon_space: bool,
    json: bool,
) -> Result<(), Error> {
    use hng_core::hub::config_backup;
    use hng_core::hub::system::{self, Mode};
    use hng_core::hub_ssh::Remote;

    // an update is for a Hub on Harmony-NG's system: `hng hub system` switches the others
    {
        let host = hng_core::net::Host::parse(ip)?;
        let mut session =
            hng_core::hub_ssh::Session::connect(&host, &private_key(key)?, &known_hosts()?)?;
        let ask = |session: &mut hng_core::hub_ssh::Session, command: &str| {
            session
                .exec(command, b"", std::time::Duration::from_secs(30))
                .map(|o| o.stdout_text())
        };
        let kernel = ask(&mut session, "uname -r")?;
        let mtd = ask(&mut session, "cat /proc/mtd")?;
        match system::detect_mode(&kernel, &mtd)? {
            Mode::Current => {}
            Mode::Stock => {
                return Err(Error::NotReady {
                    message: "the Hub runs the stock firmware: there is no Harmony-NG to update \
                              (install it with `hng hub system` and `hng hub deploy`)"
                        .to_owned(),
                });
            }
            Mode::OldLayout => {
                return Err(Error::NotReady {
                    message: "the Hub has the old flash layout: move it to one data partition \
                              with `hng hub system` first"
                        .to_owned(),
                });
            }
        }
    }
    if !yes {
        // says what the system update would write (an error), or that it writes nothing
        run_system(ip, None, None, key, (false, false, false), json, false)?;
        return Err(Error::InvalidArguments {
            message: "the Hub's system is this release's already; this would back up its setup \
                      and bring Harmony-NG to the release (only the files that differ). Run \
                      again with --yes to go ahead"
                .to_owned(),
        });
    }
    {
        let host = hng_core::net::Host::parse(ip)?;
        let folder = hng_core::hub::backup::harmony_folder().ok_or_else(|| Error::NotReady {
            message: "the Harmony-NG folder was not found (from here or from hng's own folder): \
                      run from it"
                .to_owned(),
        })?;
        let key_path = private_key(key)?;
        let known_hosts = known_hosts()?;
        note(json, "Backing up the Hub's setup");
        let mut session = hng_core::hub_ssh::Session::connect(&host, &key_path, &known_hosts)?;
        let saved = config_backup::back_up(
            &mut session,
            &config_backup::Request {
                dir: folder.join(hng_core::hub::backup::BACKUP_DIR),
                busybox: hng_core::hub::backup::find_stock_busybox(Some(&folder)),
            },
            &mut |_| {},
        )?;
        note(json, &format!("Saved {}", saved.rolling.display()));
    }
    run_system(
        ip,
        None,
        None,
        key,
        (false, true, use_icon_space),
        json,
        false,
    )?;
    hub_deploy(
        ip,
        None,
        key,
        DeployChoices {
            start_fresh: false,
            import_stock_setup: false,
            // backed up above
            no_backup: true,
            kernel_check: true,
        },
        json,
    )
}

fn hub_rollback(
    ip: &str,
    backup: Option<&std::path::Path>,
    factory_fresh: bool,
    key: Option<&std::path::Path>,
    yes: bool,
    json: bool,
) -> Result<(), Error> {
    use hng_core::hub::rollback::{self, RollbackRequest, Stage};
    use hng_core::hub_ssh::{Remote, Session};

    let host = hng_core::net::Host::parse(ip)?;
    let folder = hng_core::hub::backup::harmony_folder().ok_or_else(|| Error::NotReady {
        message: "the Harmony-NG folder was not found (from here or from hng's own folder): run \
                  from it (its kernel6/static/hub_util writes the partitions)"
            .to_owned(),
    })?;
    let backups = folder.join(hng_core::hub::backup::BACKUP_DIR);
    let backup = match backup {
        Some(dir) => dir.to_owned(),
        None => rollback::switch_backups(&backups, host.as_str())
            .into_iter()
            .next()
            .map(|b| b.dir)
            .ok_or_else(|| Error::NotReady {
                message: format!(
                    "no complete switch backup of {} in {}: name one with --backup",
                    host.as_str(),
                    backups.display()
                ),
            })?,
    };
    let request = RollbackRequest::new(&backup, &folder, factory_fresh);
    let images = request.load()?;
    let key = private_key(key)?;
    let known_hosts = known_hosts()?;
    note(json, &format!("Connecting to {}", host.as_str()));
    let mut session = Session::connect(&host, &key, &known_hosts)?;
    let mut last = String::new();
    let mut progress = |stage: Stage| {
        let words = match stage {
            Stage::Checking => "Checking the Hub".to_owned(),
            Stage::Sending { what, sent, total } => {
                format!("Copying {what}: {}%", sent * 100 / total.max(1) / 25 * 25)
            }
            Stage::Verifying => "Checking the images on the Hub".to_owned(),
            Stage::Writing => "Writing the partitions (do not cut the power)".to_owned(),
            Stage::WaitingForHub => "Waiting for the write (about 15 minutes)".to_owned(),
            Stage::StillWriting(line) => format!("Still writing: {line}"),
            Stage::Restarting(line) => format!("Written, the Hub restarts: {line}"),
        };
        if words != last {
            note(json, &words);
            last = words;
        }
    };
    let kernel = rollback::check_hub(&mut session, &mut progress)?;
    if !yes {
        return Err(Error::InvalidArguments {
            message: format!(
                "the Hub runs {kernel}; this would write back the partitions of {} (what \
                 changed since the switch is lost) and restart it on the stock firmware. Keep \
                 its power on until then. Run again with --yes to go ahead",
                backup.display()
            ),
        });
    }
    let started = rollback::start(&mut session, &images, &mut progress)?;
    drop(session);
    let done = rollback::wait_restored(
        &mut || Session::connect(&host, &key, &known_hosts).map(|s| Box::new(s) as Box<dyn Remote>),
        started,
        &mut std::thread::sleep,
        &std::time::Instant::now,
        &mut progress,
    )?;
    print_result(&done, json)
}

fn hub_restore_stock(
    ip: &str,
    backup: Option<&std::path::Path>,
    stock_resources: Option<&std::path::Path>,
    pure_stock: bool,
    key: Option<&std::path::Path>,
    yes: bool,
    json: bool,
) -> Result<(), Error> {
    use hng_core::hub::restore_stock::{self, Request, Stage};

    let host = hng_core::net::Host::parse(ip)?;
    let folder = hng_core::hub::backup::harmony_folder();
    let backups = folder
        .as_deref()
        .unwrap_or(std::path::Path::new("."))
        .join(hng_core::hub::backup::BACKUP_DIR);
    let backup = match backup {
        Some(path) => path.to_owned(),
        None => restore_stock::default_backup(&backups, Some(host.as_str())).ok_or_else(|| {
            Error::NotReady {
                message: format!(
                    "no stock backup in {}: name one with --backup",
                    backups.display()
                ),
            }
        })?,
    };
    let checked = restore_stock::check(Request {
        backup,
        pure_stock,
        stock_resources: stock_resources.map(std::path::Path::to_owned),
        backups_dir: backups,
        busybox: hng_core::hub::backup::find_stock_busybox(folder.as_deref()),
    })?;
    if !yes {
        return Err(Error::InvalidArguments {
            message: format!(
                "{} checks out ({} entries); this would replace the Hub's /cache and /data with \
                 it and restart it on the stock firmware. Run again with --yes to go ahead",
                checked.request.backup.display(),
                checked.entries
            ),
        });
    }
    let key = private_key(key)?;
    let known_hosts = known_hosts()?;
    note(json, &format!("Connecting to {}", host.as_str()));
    let mut session = hng_core::hub_ssh::Session::connect(&host, &key, &known_hosts)?;
    let mut last = String::new();
    let done = restore_stock::restore_stock(&mut session, &checked, &mut |stage| {
        let words = match stage {
            Stage::Checking => "Checking the Hub".to_owned(),
            Stage::Stopping => "Stopping its programs".to_owned(),
            Stage::Busybox => "Getting BusyBox ready for the copy".to_owned(),
            Stage::Extracting {
                stock_files,
                sent,
                total,
            } => format!(
                "Writing {}: {}%",
                if stock_files {
                    "the stock files"
                } else {
                    "the backup"
                },
                sent * 100 / total.max(1) / 25 * 25
            ),
            Stage::Syncing => "Flushing the flash".to_owned(),
            Stage::Restarting => "Restarting the Hub".to_owned(),
        };
        if words != last {
            note(json, &words);
            last = words;
        }
    })?;
    print_result(&done, json)
}

fn backup_settings(
    ip: &str,
    model: &str,
    dir: &std::path::Path,
    key: Option<&std::path::Path>,
    json: bool,
) -> Result<(), Error> {
    use hng_core::hub::stock_export::lan::Selection;
    use std::io::{BufRead, Read};
    note(json, "Enter the expected factory serial on stdin");
    let mut serial = String::new();
    io::stdin()
        .lock()
        .take(24)
        .read_line(&mut serial)
        .map_err(Error::Io)?;
    let selection = Selection::new(ip, &serial, model).ok_or_else(|| Error::InvalidArguments {
        message: "Expected a private IPv4 address, factory serial and supported model".into(),
    })?;
    let host = hng_core::net::Host::parse(&selection.ip().to_string())?;
    let mut session =
        hng_core::hub_ssh::Session::connect_trusted(&host, &private_key(key)?, &known_hosts()?)?;
    let receipt = selection
        .save(&mut session, dir, &mut |_| {})
        .map_err(|e| Error::NotReady {
            message: e.to_string(),
        })?;
    if json {
        write_stdout(&format!(
            "{{\"verified\":true,\"bytes\":{}}}",
            receipt.bytes()
        ))
    } else {
        write_stdout(&format!(
            "Verified settings backup at {}",
            receipt.path().display()
        ))
    }
}

fn hub_backup(
    ip: &str,
    dir: Option<&std::path::Path>,
    key: Option<&std::path::Path>,
    busybox: Option<&std::path::Path>,
    update_latest: bool,
    json: bool,
) -> Result<(), Error> {
    use hng_core::hub::backup::{self, Stage};

    let host = hng_core::net::Host::parse(ip)?;
    let key = private_key(key)?;
    let known_hosts = known_hosts()?;
    let folder = backup::harmony_folder();
    let request = backup::Request {
        dir: dir.map(std::path::Path::to_owned).unwrap_or_else(|| {
            folder
                .as_deref()
                .unwrap_or(std::path::Path::new("."))
                .join(backup::BACKUP_DIR)
        }),
        busybox: busybox
            .map(std::path::Path::to_owned)
            .or_else(|| backup::find_stock_busybox(folder.as_deref())),
        keep_latest: !update_latest,
    };

    note(json, &format!("Connecting to {}", host.as_str()));
    let mut session = hng_core::hub_ssh::Session::connect(&host, &key, &known_hosts)?;
    let mut last_mb = None;
    let taken = backup::backup_stock(&mut session, &request, &mut |stage| match stage {
        Stage::Checking => note(json, "Checking that the Hub is stock"),
        Stage::StagingBusybox { bytes } => note(
            json,
            &format!("Staging BusyBox ({bytes} bytes) to /tmp/busybox"),
        ),
        Stage::Copying { bytes } => {
            let mb = bytes / (4 * 1024 * 1024) * 4;
            if last_mb != Some(mb) {
                last_mb = Some(mb);
                note(json, &format!("Copying /cache and /data: {mb} MB"));
            }
        }
        Stage::Verifying => note(json, "Reading the archive back"),
    })?;
    print_result(&taken, json)
}

/// Progress on stderr, in text mode only: stdout carries only the result.
fn note(json: bool, line: &str) {
    if !json {
        let _ = writeln!(io::stderr().lock(), "{line}...");
    }
}

fn hub_reset_auth(
    ip: &str,
    key: Option<&std::path::Path>,
    disable: bool,
    username: Option<&str>,
    password_stdin: bool,
    json: bool,
) -> Result<(), Error> {
    use hng_core::hub::reset_auth::{self, ResetAction};

    let host = hng_core::net::Host::parse(ip)?;
    let action = if disable {
        ResetAction::DisableAuth
    } else {
        let user = username.unwrap_or("admin").trim().to_owned();
        if !hng_core::hub::account::valid_username(&user) {
            return Err(Error::InvalidArguments {
                message: "Usernames use 1 to 63 letters, digits, '.', '_', '@', '+' or '-'."
                    .to_owned(),
            });
        }
        let password = if password_stdin {
            let mut line = String::new();
            io::stdin().read_line(&mut line).map_err(Error::Io)?;
            line.trim_end_matches(['\r', '\n']).to_owned()
        } else if io::stdin().is_terminal() {
            rpassword::prompt_password(format!("New password for '{user}': ")).map_err(|error| {
                Error::InvalidArguments {
                    message: format!(
                        "cannot ask the password ({error}): pass --password-stdin or --disable"
                    ),
                }
            })?
        } else {
            return Err(Error::InvalidArguments {
                message: "pass --password-stdin to read the password from standard input, or --disable to turn sign-in off".to_owned(),
            });
        };
        let action = ResetAction::set_admin(user, password);
        reset_auth::validate(&action)?;
        action
    };

    let key = private_key(key)?;
    let known_hosts = known_hosts()?;
    note(json, &format!("Connecting to {}", host.as_str()));
    let mut session = hng_core::hub_ssh::Session::connect(&host, &key, &known_hosts)?;
    let report = reset_auth::reset_auth(&mut session, &action)?;
    print_result(&report, json)
}

/// The Wi-Fi password: from standard input with `--password-stdin`, else
/// from `HNG_WIFI_PASSWORD`, else asked on the terminal without echo.
fn wifi_password(ssid: &str, from_stdin: bool) -> Result<String, Error> {
    if from_stdin {
        let mut line = String::new();
        io::stdin().read_line(&mut line).map_err(Error::Io)?;
        return Ok(line.trim_end_matches(['\r', '\n']).to_owned());
    }
    if let Ok(password) = std::env::var(PASSWORD_ENV) {
        return Ok(password);
    }
    rpassword::prompt_password(format!("Wi-Fi password for '{ssid}': ")).map_err(|error| {
        Error::InvalidArguments {
            message: format!(
                "cannot ask the password ({error}): set {PASSWORD_ENV} or pass --password-stdin"
            ),
        }
    })
}

fn hub_status_not_implemented() -> Error {
    Error::NotImplemented {
        feature: "hub status without an address: finding Hubs on the network (give --usb or \
                  --ip <addr>)"
            .to_owned(),
    }
}

fn print_result<T: Output>(value: &T, json: bool) -> Result<(), Error> {
    let format = if json {
        OutputFormat::Json
    } else {
        OutputFormat::Text
    };

    write_stdout(&value.render(format)?)
}

/// Writes one line to stdout. A broken pipe means the reader is gone, so the
/// tool ends quietly; any other write error is an I/O failure.
fn write_stdout(line: &str) -> Result<(), Error> {
    let mut stdout = io::stdout().lock();
    match writeln!(stdout, "{line}") {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        Err(error) => Err(Error::Io(error)),
    }
}

/// Reports a failed write on stdout, such as `hng version > /dev/full`.
fn exit_on_stdout_error(error: io::Error, json: bool) -> ExitCode {
    if error.kind() == io::ErrorKind::BrokenPipe {
        return ExitCode::SUCCESS;
    }

    let error = Error::Io(error);
    print_error(&error, json);
    ExitCode::from(error.exit_code())
}

/// Writes the error to stderr. A write failure is ignored: the exit code is the
/// answer, and there is nowhere left to report the failure.
fn print_error(error: &Error, json: bool) {
    let line = if json {
        error.report().to_json().ok()
    } else {
        None
    }
    .unwrap_or_else(|| format!("hng: {error}"));

    let _ = writeln!(io::stderr().lock(), "{line}");
}
