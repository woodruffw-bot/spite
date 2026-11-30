use super::{Realm, TimeZone};
use crate::Value;

#[test]
fn realm_overrides_are_independent_and_utc_operations_do_not_load_host_zones() {
    let mut first = Realm::default();
    let mut second = Realm::default();
    assert_eq!(
        first.eval("new Date(0).getUTCFullYear()===1970 && Number.isNaN(new Date(NaN).getHours())"),
        Ok(Value::Boolean(true))
    );
    assert!(first.record.time_zone.is_none());
    first.set_time_zone(TimeZone::utc());
    let ny = TimeZone::bundled("America/New_York").unwrap();
    second.set_time_zone(ny.clone());
    assert_eq!(first.time_zone().unwrap().offset_at(0), 0);
    assert_eq!(second.time_zone().unwrap().offset_at(0), -18000);
    first.set_time_zone(ny);
    second.set_time_zone(TimeZone::fixed(1234));
    assert_eq!(first.time_zone().unwrap().offset_at(0), -18000);
    assert_eq!(second.time_zone().unwrap().offset_at(0), 1234);
    first.use_system_time_zone();
    assert!(first.record.time_zone.is_none());
    assert_eq!(second.time_zone().unwrap().offset_at(0), 1234);
}
