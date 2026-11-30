//! Realm time-zone selection and lazy system-zone loading.

use crate::{Realm, TimeZone, TimeZoneError};

#[cfg(test)]
mod tests;

impl Realm {
    /// Selects a loaded time zone for this realm, independently of other realms.
    ///
    /// The immutable history can be cloned cheaply and reused by many realms.
    pub fn set_time_zone(&mut self, time_zone: TimeZone) {
        self.record.time_zone = Some(time_zone);
    }

    /// Discards the selected zone so the next lookup reloads host configuration.
    pub fn use_system_time_zone(&mut self) {
        self.record.time_zone = None;
    }

    /// Returns this realm's zone, loading the system zone lazily if necessary.
    ///
    /// A failed load leaves the realm unconfigured so the host may retry or
    /// install an explicit override. No default resource allowance is imposed.
    pub fn time_zone(&mut self) -> Result<&TimeZone, TimeZoneError> {
        match self.record.time_zone {
            Some(ref zone) => Ok(zone),
            None => Ok(self.record.time_zone.insert(TimeZone::system()?)),
        }
    }
}
