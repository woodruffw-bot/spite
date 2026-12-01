//! Owned Realm data, separate from the Agent's heap, jobs and execution context (9.3).

use crate::environment::EnvironmentHandle;
use crate::function::Intrinsics;
use crate::{Error, ObjectHandle, Realm, TimeZone};
use spite_core::{JsString, Span};
use spite_heap::Trace;
use spite_parser::ast::TemplateElement;
use std::collections::BTreeSet;
use std::rc::Rc;

/// The checked heap identity associated with a global environment.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RealmHandle(pub(crate) ObjectHandle);

impl RealmHandle {
    pub(crate) fn environment(&self) -> EnvironmentHandle {
        EnvironmentHandle(self.0.clone())
    }
}

#[derive(Debug, Default)]
pub(crate) struct RealmRecord {
    pub identity: Option<RealmHandle>,
    pub global_object: Option<ObjectHandle>,
    pub intrinsics: Option<Intrinsics>,
    pub template_map: Vec<(Rc<[TemplateElement]>, ObjectHandle)>,
    pub unsupported_host_globals: BTreeSet<String>,
    pub inspectable_host_absences: BTreeSet<String>,
    pub supported_import_attributes: BTreeSet<JsString>,
    pub time_zone: Option<TimeZone>,
}

impl Trace for RealmRecord {
    fn trace(&self) -> impl Iterator<Item = Option<&ObjectHandle>> {
        self.identity
            .iter()
            .map(|realm| Some(&realm.0))
            .chain(self.global_object.iter().map(Some))
            .chain(
                self.intrinsics
                    .iter()
                    .flat_map(|intrinsics| intrinsics.roots())
                    .map(Some),
            )
            .chain(self.template_map.iter().map(|(_, template)| Some(template)))
    }
}

impl Realm {
    // Bootstrap a new Realm on this Agent's heap. Fixed intrinsic and host setup
    // runs outside Script work limits; initialize must restore an allowance
    // before executing any source. Neither initialization nor evaluation
    // collects, so the temporarily owned caller record stays live throughout.
    pub(super) fn with_new_realm<T>(
        &mut self,
        span: Span,
        initialize: impl FnOnce(&mut Self) -> Result<T, Error>,
    ) -> Result<(RealmHandle, T), Error> {
        let parent_identity = self.record.identity.clone().ok_or_else(|| Error::Host {
            span,
            message: "caller Realm is not initialized".into(),
        })?;
        let child = RealmRecord {
            unsupported_host_globals: self.record.unsupported_host_globals.clone(),
            inspectable_host_absences: self.record.inspectable_host_absences.clone(),
            supported_import_attributes: self.record.supported_import_attributes.clone(),
            time_zone: self.record.time_zone.clone(),
            ..RealmRecord::default()
        };
        let parent = std::mem::replace(&mut self.record, child);
        let caller = std::mem::take(&mut self.execution);
        let tail_scope = self.agent.tail_scope.take();
        let work = self.agent.remaining_steps;
        let job = std::mem::replace(&mut self.agent.job_active, true);
        self.agent.objects.clear_active_function_realm();
        let result = self.initialize_realm().and_then(|()| initialize(self));
        let result = match result {
            Err(error @ Error::Exception { .. }) if self.record.intrinsics.is_some() => {
                match self.language_exception_value(error) {
                    Ok(value) => Err(Error::Thrown(value)),
                    Err(error) => Err(error),
                }
            }
            result => result,
        };
        let child = std::mem::replace(&mut self.record, parent);
        let identity = child.identity.clone();
        if let Some(identity) = &identity {
            // A thrown language value may retain a partially initialized Realm.
            self.agent
                .objects
                .store_inactive_realm(identity, Box::new(child))
                .expect("bootstrap Realm remains live without collection");
        }
        self.execution = caller;
        self.agent.tail_scope = tail_scope;
        self.agent.remaining_steps = work;
        self.agent.job_active = job;
        self.agent
            .objects
            .set_active_function_realm(&parent_identity)
            .expect("caller remains live without collection");
        result.map(|value| (identity.expect("initialized child Realm"), value))
    }
}

#[cfg(test)]
pub(crate) fn child_realm_fixture(realm: &mut Realm, source: &str) -> (RealmHandle, crate::Value) {
    realm.initialize_realm().unwrap();
    assert_eq!(realm.agent.call_depth, 0);
    assert_eq!(realm.agent.evaluation_depth, 0);
    realm
        .with_new_realm(Span::new(0, 0), |realm| {
            realm.agent.remaining_steps = realm.agent.limits.max_steps;
            realm.eval(source)
        })
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::child_realm_fixture;
    use crate::{Realm, Value};

    #[test]
    fn retained_function_keeps_inactive_realm_intrinsics_and_templates_until_collection() {
        let mut realm = Realm::default();
        // A same-agent fixture: only Realm data changes, while the heap stays put.
        let (child_environment, function) = child_realm_fixture(
            &mut realm,
            "function tag(template){return template;}\
                 function keep(){return tag`held`;}keep();\
                 let held=Object.assign;Object.setPrototypeOf(held,null);delete Object.assign;\
                 delete Object.prototype.constructor;delete globalThis.Object;held",
        );
        let child = realm
            .agent
            .objects
            .inactive_realm(&child_environment)
            .unwrap();
        let child_global = child.global_object.clone().unwrap();
        let child_object = child
            .intrinsics
            .as_ref()
            .unwrap()
            .object
            .constructor
            .clone();
        let child_template = child.template_map[0].1.clone();
        assert!(matches!(&function, Value::Object(_)));
        let root = realm.root_value(function, 1000).unwrap();
        realm.collect(usize::MAX).unwrap();
        assert!(
            realm
                .agent
                .objects
                .environment(&child_environment.environment())
                .is_ok()
        );
        assert!(realm.agent.objects.inspect(&child_global).is_ok());
        assert!(realm.agent.objects.inspect(&child_object).is_ok());
        assert!(realm.agent.objects.inspect(&child_template).is_ok());

        drop(root);
        assert_eq!(
            realm.collect(usize::MAX).unwrap().live,
            crate::test_support::REALM_ENTRIES
        );
        assert!(
            realm
                .agent
                .objects
                .environment(&child_environment.environment())
                .is_err()
        );
        assert!(realm.agent.objects.inspect(&child_global).is_err());
        assert!(realm.agent.objects.inspect(&child_object).is_err());
        assert!(realm.agent.objects.inspect(&child_template).is_err());
    }
}
