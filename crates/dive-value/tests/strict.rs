//! `Value::is_strict` over every kind of value: a value is strict exactly
//! when no deferred set sits anywhere inside it, and the check never calls
//! the deferred set's provider.
#![allow(clippy::expect_used, reason = "test construction")]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use dive_value::{Ctx, DeferredKind, DeferredSet, Int, Interner, Value};

#[derive(Debug, Default)]
struct Probe(AtomicUsize);

impl DeferredSet for Probe {
    fn kind(&self) -> DeferredKind {
        DeferredKind::Filter
    }
    fn elements(&self, _: Ctx) -> dive_value::Result<Vec<Value>> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Ok(Vec::new())
    }
    fn member(&self, _: &Value, _: Ctx) -> Option<dive_value::Result<bool>> {
        self.0.fetch_add(1, Ordering::Relaxed);
        None
    }
}

/// Every way to build a value around `inner`, one per representation.
fn around(inner: &Value, names: &Interner, ctx: Ctx) -> Vec<(&'static str, Value)> {
    let a = names.intern("a");
    let one = Value::Int(1);
    vec![
        (
            "raw set",
            Value::set_raw(vec![one.clone(), inner.clone()], ctx),
        ),
        ("SUBSET", Value::subset(inner.clone(), ctx)),
        (
            "function set domain",
            Value::fcn_set(inner.clone(), one.clone(), ctx),
        ),
        (
            "function set range",
            Value::fcn_set(one.clone(), inner.clone(), ctx),
        ),
        (
            "record set",
            Value::record_set(vec![(a.clone(), inner.clone())], ctx).expect("record set"),
        ),
        (
            "product",
            Value::product(vec![one.clone(), inner.clone()], ctx),
        ),
        ("Seq", Value::seq_set(inner.clone(), ctx)),
        ("tuple", Value::tuple(vec![one.clone(), inner.clone()])),
        ("tuple function", Value::tuple_fcn(vec![inner.clone()])),
        (
            "record",
            Value::record(vec![(a, inner.clone())], ctx).expect("record"),
        ),
        (
            "function value",
            Value::fcn(vec![(Value::Int(7), inner.clone())], ctx).expect("function"),
        ),
    ]
}

#[test]
fn a_value_is_strict_exactly_when_it_holds_no_deferred_set() {
    let names = Interner::new();
    for ctx in [Ctx::dive(), Ctx::tlc()] {
        let scalars = [
            Value::TRUE,
            Value::Int(3),
            Value::int(Int::from_big(
                "123456789012345678901234567890".parse().expect("big"),
            )),
            Value::string(&names, "s"),
            Value::Model(names.intern("m")),
        ];
        let sets = [
            Value::set(vec![Value::Int(1), Value::Int(2)], ctx).expect("set"),
            Value::set_raw(vec![Value::Int(2), Value::Int(1)], ctx),
            Value::interval(Int::Small(1), Int::Small(3), ctx),
            Value::nat(ctx),
            Value::int_set(ctx),
            Value::string_set(ctx),
        ];
        for value in scalars.iter().chain(&sets) {
            assert!(value.is_strict(), "{value:?}");
            for (kind, wrapped) in around(value, &names, ctx) {
                assert!(wrapped.is_strict(), "{kind} of {value:?}");
            }
        }

        let source = Arc::new(Probe::default());
        let deferred = Value::deferred(source.clone(), ctx);
        // Building a value may consult the provider; the check may not.
        let mut built = vec![("deferred".to_owned(), deferred.clone())];
        for (kind, wrapped) in around(&deferred, &names, ctx) {
            // One level further in, through each representation again.
            for (outer, nested) in around(&wrapped, &names, ctx) {
                built.push((format!("{outer} of {kind}"), nested));
            }
            built.push((kind.to_owned(), wrapped));
        }
        // A deferred set as a function's key.
        let key = Value::tuple(vec![deferred.clone()]);
        if let Ok(keyed) = Value::fcn(vec![(key, Value::Int(1))], ctx) {
            built.push(("function key".to_owned(), keyed));
        }
        let calls = source.0.load(Ordering::Relaxed);
        for (kind, value) in &built {
            assert!(!value.is_strict(), "{kind}");
        }
        assert_eq!(source.0.load(Ordering::Relaxed), calls, "no provider call");
    }
}
