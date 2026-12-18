//! A manually confirmed model is descriptive only. It cannot authorize a firmware choice.
use super::*;
use std::net::Ipv4Addr;

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    ip: Ipv4Addr,
    unit: UnitId,
    model: &'static str,
}

impl Selection {
    pub fn new(address: &str, serial: &str, model: &str) -> Option<Self> {
        Self::with_unit(address, UnitId::from_serial(serial.trim())?, model)
    }

    /// Bind a factory identity read from the owner's trusted session.
    pub fn with_unit(address: &str, unit: UnitId, model: &str) -> Option<Self> {
        let ip = address
            .trim()
            .parse::<Ipv4Addr>()
            .ok()
            .filter(Ipv4Addr::is_private)?;
        let model = match model {
            "standard" => "Standard Hub",
            "pro-2400" => "Pro 2400",
            _ => return None,
        };
        Some(Self { ip, unit, model })
    }
    pub fn ip(self) -> Ipv4Addr {
        self.ip
    }
    pub fn unit(self) -> UnitId {
        self.unit
    }
    pub fn model(self) -> &'static str {
        self.model
    }

    fn matches_host(self, host: &str) -> Result<(), Error> {
        if host.parse::<Ipv4Addr>().ok() != Some(self.ip) {
            return Err(Error::Identity);
        }
        Ok(())
    }
    pub fn check(self, session: &mut crate::hub_ssh::Session) -> Result<(), Error> {
        self.matches_host(session.host())?;
        verify_selected(session, self.unit)
    }
    pub fn save(
        self,
        session: &mut crate::hub_ssh::Session,
        base: &Path,
        notify: &mut dyn FnMut(Progress),
    ) -> Result<Receipt, Error> {
        self.matches_host(session.host())?;
        let receipt = export(session, self.unit, &self.unit.backup_dir(base), notify)?;
        receipt.verify(self.unit)?;
        Ok(receipt)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "00000000000000-000001";
    #[test]
    fn rejects_invalid_selection() {
        for host in [
            "localhost",
            "127.0.0.1",
            "172.32.0.1",
            "8.8.8.8",
            "192.168.1.2:22",
            "::1",
            "169.254.1.1",
        ] {
            assert!(Selection::new(host, ID, "standard").is_none());
        }
        for serial in ["", "bad", "00000000000000-00000x"] {
            assert!(Selection::new("10.0.0.1", serial, "standard").is_none());
        }
        assert!(Selection::new("10.0.0.1", ID, "unknown").is_none());
    }
    #[test]
    fn both_models_bind_address_and_factory_record() {
        for model in ["standard", "pro-2400"] {
            let selected = Selection::new("10.0.0.1", ID, model).unwrap();
            selected.matches_host("10.0.0.1").unwrap();
            assert_eq!(selected.matches_host("10.0.0.2"), Err(Error::Identity));
            let mut session = fixture::session(fixture::Case::Good);
            verify_selected(&mut session, selected.unit).unwrap();
            let other = Selection::new("10.0.0.1", "00000000000000-000002", model).unwrap();
            assert_eq!(
                verify_selected(&mut session, other.unit),
                Err(Error::Identity)
            );
        }
    }
}
