//! Opening a Harmony device over USB, per operating system.
//!
//! - **Windows and macOS:** the system's HID API (crate `hidapi`), no driver.
//! - **Linux:** the kernel ignores the Harmony HID range (`hid_ignore()`), so
//!   there is no hidraw node: the device is opened through usbfs (crate
//!   `nusb`), as `tools/harmony_hid.py` does since #242. That needs read and
//!   write access to the node, given by the udev rule of
//!   `docs/FIRST_INSTALL_HUB.md`.

use super::client::Transport;
use super::UsbError;

/// Logitech's USB vendor id.
pub const VENDOR_ID: u16 = 0x046D;

/// A Harmony device model, by its USB product id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Model {
    /// Harmony Hub (`046D:C129`).
    Hub,
    /// Harmony Pro Hub (`046D:C132`).
    HubPro,
}

impl Model {
    /// The Hub models, in the order they are looked for.
    pub const HUBS: [Model; 2] = [Model::Hub, Model::HubPro];

    /// The USB product id.
    pub fn product_id(self) -> u16 {
        match self {
            Self::Hub => 0xC129,
            Self::HubPro => 0xC132,
        }
    }

    /// The model for a product id, among the Hubs.
    pub fn from_product_id(product_id: u16) -> Option<Self> {
        Self::HUBS
            .into_iter()
            .find(|m| m.product_id() == product_id)
    }

    /// The name shown to people.
    pub fn name(self) -> &'static str {
        match self {
            Self::Hub => "Harmony Hub",
            Self::HubPro => "Harmony Pro Hub",
        }
    }
}

/// A Hub opened over USB.
pub struct Opened {
    /// Which model answered.
    pub model: Model,
    /// The reports of the device.
    pub transport: Box<dyn Transport>,
}

/// Opens the first Hub found on USB.
pub fn open_hub() -> Result<Opened, UsbError> {
    platform::open_hub()
}

/// Initialize HIDAPI's macOS run loop on the UI thread before starting USB polling.
#[cfg(target_os = "macos")]
pub fn initialize_on_main_thread() {
    let _ = hidapi::HidApi::new();
}

/// Count matching interfaces without opening a Hub or collecting serial numbers.
#[cfg(target_os = "macos")]
pub fn matching_interfaces() -> Result<usize, hidapi::HidError> {
    let api = hidapi::HidApi::new()?;
    Ok(api
        .device_list()
        .filter(|d| d.vendor_id() == VENDOR_ID && Model::from_product_id(d.product_id()).is_some())
        .count())
}

#[cfg(any(windows, target_os = "macos"))]
mod platform {
    use std::time::Duration;

    use hidapi::{HidApi, HidDevice, HidError};

    use super::super::frame::{Report, REPORT_LEN};
    use super::super::UsbError;
    use super::{Model, Opened, Transport, VENDOR_ID};

    pub fn open_hub() -> Result<Opened, UsbError> {
        let api = HidApi::new().map_err(os_error)?;
        let found: Vec<_> = api
            .device_list()
            .filter(|info| info.vendor_id() == VENDOR_ID)
            .filter_map(|info| Model::from_product_id(info.product_id()).map(|m| (m, info)))
            .collect();
        let Some(&(model, info)) = found.first() else {
            return Err(UsbError::NotFound);
        };
        if found.len() != 1 {
            return Err(UsbError::Os {
                detail: "Multiple Harmony Hubs detected. Connect only the Hub you want to use."
                    .to_owned(),
            });
        }
        let device = info.open_device(&api).map_err(|error| UsbError::Busy {
            detail: format!(
                "the {} is on USB but could not be opened ({error}); close any other program \
                 that uses it, such as the Logitech Harmony software",
                model.name()
            ),
        })?;
        Ok(Opened {
            model,
            transport: Box::new(Hid(device)),
        })
    }

    struct Hid(HidDevice);

    impl Transport for Hid {
        fn write_report(&mut self, report: &Report) -> Result<(), UsbError> {
            // report ID 0 first: the device has no numbered reports
            let mut buf = [0u8; REPORT_LEN + 1];
            buf[1..].copy_from_slice(report);
            match self.0.write(&buf) {
                Ok(n) if n >= REPORT_LEN => Ok(()),
                Ok(n) => Err(UsbError::Os {
                    detail: format!("wrote {n} of {} bytes of a report", buf.len()),
                }),
                Err(error) => Err(os_error(error)),
            }
        }

        fn read_report(&mut self, timeout: Duration) -> Result<Option<Report>, UsbError> {
            let mut buf = [0u8; REPORT_LEN + 1];
            let millis = i32::try_from(timeout.as_millis()).unwrap_or(i32::MAX);
            let n = self.0.read_timeout(&mut buf, millis).map_err(os_error)?;
            // a leading report ID 0 when the backend keeps it
            let data = match n {
                0 => return Ok(None),
                n if n > REPORT_LEN && buf[0] == 0 => &buf[1..=REPORT_LEN],
                n => &buf[..n.min(REPORT_LEN)],
            };
            let mut report = [0u8; REPORT_LEN];
            report[..data.len()].copy_from_slice(data);
            Ok(Some(report))
        }
    }

    fn os_error(error: HidError) -> UsbError {
        UsbError::Os {
            detail: error.to_string(),
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use std::time::Duration;

    use nusb::descriptors::TransferType;
    use nusb::transfer::{Buffer, ControlOut, ControlType, In, Interrupt, Out, Recipient};
    use nusb::{Endpoint, ErrorKind, Interface, MaybeFuture};

    use super::super::frame::{Report, REPORT_LEN};
    use super::super::UsbError;
    use super::{Model, Opened, Transport, VENDOR_ID};

    /// How long one report write may take, as in the Python client.
    const WRITE_TIMEOUT: Duration = Duration::from_secs(5);

    /// The HID class code of an interface.
    const CLASS_HID: u8 = 0x03;

    pub fn open_hub() -> Result<Opened, UsbError> {
        let devices = nusb::list_devices().wait().map_err(os_error)?;
        let found = devices
            .filter(|info| info.vendor_id() == VENDOR_ID)
            .find_map(|info| Model::from_product_id(info.product_id()).map(|m| (m, info)));
        let Some((model, info)) = found else {
            return Err(UsbError::NotFound);
        };

        let device = info
            .open()
            .wait()
            .map_err(|error| open_error(model, error))?;
        let config = device
            .active_configuration()
            .map_err(|error| UsbError::Os {
                detail: format!("cannot read the USB configuration: {error}"),
            })?;

        // the first HID interface with an interrupt IN endpoint, as
        // parse_hid_endpoints() picks it
        let mut endpoints = None;
        for alt in config.interface_alt_settings() {
            if alt.class() != CLASS_HID {
                continue;
            }
            let interrupt = |input: bool| {
                alt.endpoints()
                    .filter(|ep| ep.transfer_type() == TransferType::Interrupt)
                    .find(|ep| (ep.address() & 0x80 != 0) == input)
                    .map(|ep| (ep.address(), ep.max_packet_size()))
            };
            if let Some(ep_in) = interrupt(true) {
                endpoints = Some((alt.interface_number(), ep_in, interrupt(false)));
                break;
            }
        }
        let Some((number, (in_address, in_size), out)) = endpoints else {
            return Err(UsbError::Os {
                detail: "no HID interface with an interrupt IN endpoint".into(),
            });
        };

        let interface = device
            .claim_interface(number)
            .wait()
            .map_err(|error| open_error(model, error))?;
        let input = interface
            .endpoint::<Interrupt, In>(in_address)
            .map_err(os_error)?;
        let output = match out {
            Some((address, _)) => Some(
                interface
                    .endpoint::<Interrupt, Out>(address)
                    .map_err(os_error)?,
            ),
            None => None,
        };
        Ok(Opened {
            model,
            transport: Box::new(Usbfs {
                interface,
                input,
                in_size: in_size.max(REPORT_LEN),
                output,
            }),
        })
    }

    struct Usbfs {
        interface: Interface,
        input: Endpoint<Interrupt, In>,
        in_size: usize,
        /// Without an OUT endpoint, reports go as SET_REPORT control requests.
        output: Option<Endpoint<Interrupt, Out>>,
    }

    impl Transport for Usbfs {
        fn write_report(&mut self, report: &Report) -> Result<(), UsbError> {
            let result = match self.output.as_mut() {
                Some(output) => {
                    output
                        .transfer_blocking(Buffer::from(report.to_vec()), WRITE_TIMEOUT)
                        .status
                }
                None => self
                    .interface
                    .control_out(
                        ControlOut {
                            control_type: ControlType::Class,
                            recipient: Recipient::Interface,
                            request: 0x09, // SET_REPORT
                            value: 0x0200, // Output report, ID 0
                            index: u16::from(self.interface.interface_number()),
                            data: report,
                        },
                        WRITE_TIMEOUT,
                    )
                    .wait(),
            };
            result.map_err(transfer_error)
        }

        fn read_report(&mut self, timeout: Duration) -> Result<Option<Report>, UsbError> {
            // one IN transfer stays pending between calls, so a report that
            // arrives after a timeout is kept for the next read
            if self.input.pending() == 0 {
                self.input.submit(Buffer::new(self.in_size));
            }
            let Some(done) = self.input.wait_next_complete(timeout) else {
                return Ok(None);
            };
            done.status.map_err(transfer_error)?;
            let data = &done.buffer[..done.actual_len.min(REPORT_LEN)];
            let mut report = [0u8; REPORT_LEN];
            report[..data.len()].copy_from_slice(data);
            Ok(Some(report))
        }
    }

    fn open_error(model: Model, error: nusb::Error) -> UsbError {
        match error.kind() {
            ErrorKind::PermissionDenied => UsbError::PermissionDenied {
                detail: format!(
                    "the {} is on USB but this user may not open it: add the udev rule of \
                     docs/FIRST_INSTALL_HUB.md (Prerequisites, Linux), or run as root",
                    model.name()
                ),
            },
            ErrorKind::Busy => UsbError::Busy {
                detail: format!("another program holds the {} ({error})", model.name()),
            },
            ErrorKind::Disconnected => UsbError::Gone,
            _ => os_error(error),
        }
    }

    fn transfer_error(error: nusb::transfer::TransferError) -> UsbError {
        match error {
            nusb::transfer::TransferError::Disconnected => UsbError::Gone,
            other => UsbError::Os {
                detail: format!("USB transfer failed: {other}"),
            },
        }
    }

    fn os_error(error: nusb::Error) -> UsbError {
        UsbError::Os {
            detail: error.to_string(),
        }
    }
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
mod platform {
    use super::super::UsbError;
    use super::Opened;

    pub fn open_hub() -> Result<Opened, UsbError> {
        Err(UsbError::Os {
            detail: "USB is supported on Windows, macOS and Linux only".into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hub_models_map_to_their_product_ids() {
        assert_eq!(Model::from_product_id(0xC129), Some(Model::Hub));
        assert_eq!(Model::from_product_id(0xC132), Some(Model::HubPro));
        // the touchscreen remote is not a Hub
        assert_eq!(Model::from_product_id(0xC12B), None);
    }
}
