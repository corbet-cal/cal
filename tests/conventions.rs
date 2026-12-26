//! The convention's example files, loaded as any family's test suite would
//! load them. The files are the shared thing; this is the calendar
//! family's reading of them.

use cal::convention::address::Address;
use cal::convention::agent::{Context, IdempotencyKey, Manifest, Refusal};
use cal::convention::envelope::{Actor, Envelope, check_operation};
use cal::convention::id::AnyId;
use cal::convention::party::Party;
use cal::convention::time::{Date, Instant, ZonedTime};
use cal::time::LocalTime;
use serde_json::Value;

fn load(name: &str) -> Value {
    let path = format!("{}/conventions/examples/{name}", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn list<'a>(v: &'a Value, key: &str) -> &'a Vec<Value> {
    v[key]
        .as_array()
        .unwrap_or_else(|| panic!("{key} is a list"))
}

fn s(v: &Value, key: &str) -> String {
    v[key]
        .as_str()
        .unwrap_or_else(|| panic!("{key} is text"))
        .to_owned()
}

#[test]
fn ids() {
    let f = load("ids.json");
    for v in list(&f, "valid") {
        let id = AnyId::parse(&s(v, "text")).unwrap_or_else(|e| panic!("{v}: {e}"));
        assert_eq!(id.to_string(), s(v, "normal"));
        let back: AnyId = serde_json::from_value(v["text"].clone()).expect("json");
        assert_eq!(back, id);
    }
    for v in list(&f, "invalid") {
        assert!(AnyId::parse(&s(v, "text")).is_err(), "{v}");
    }
}

#[test]
fn instants() {
    let f = load("instants.json");
    for v in list(&f, "valid") {
        let i = Instant::parse(&s(v, "text")).unwrap_or_else(|e| panic!("{v}: {e}"));
        assert_eq!(Some(i.unix_ms()), v["unixMs"].as_i64(), "{v}");
        assert_eq!(i.to_string(), s(v, "normal"));
    }
    for v in list(&f, "invalid") {
        assert!(Instant::parse(&s(v, "text")).is_err(), "{v}");
    }
}

/// A character of several bytes at any place is refused or accepted, but never ends the program.
#[test]
fn a_wide_character_anywhere_never_panics() {
    let instant = "2026-12-21T08:00:00.123+01:00";
    assert!(Instant::parse("2026-12-21T08:00:\u{20ac}0Z").is_err());
    let texts = [
        instant,
        "2026-12-21T08:00:00Z",
        "2026-12-21T08:00:00Z[Europe/Zurich]",
        "2026-12-21",
        "08:00",
        "0190f3a0-0000-7000-8000-000000000001",
        "mailto:a@example.org",
        "tel:+41440000000",
    ];
    for text in texts {
        for wide in ["\u{e4}", "\u{20ac}", "\u{1f600}"] {
            for from in 0..=text.len() {
                // put in between, and in place of as many bytes as it has, so the length stays
                for to in [from, (from + wide.len()).min(text.len())] {
                    let t = format!("{}{wide}{}", &text[..from], &text[to..]);
                    let _ = (Instant::parse(&t), ZonedTime::parse(&t), AnyId::parse(&t));
                    let _ = (Date::parse(&t), Address::parse(&t), LocalTime::try_from(t));
                }
            }
        }
    }
}

#[test]
fn zoned_times() {
    let f = load("zoned.json");
    for v in list(&f, "valid") {
        let z = ZonedTime::parse(&s(v, "text")).unwrap_or_else(|e| panic!("{v}: {e}"));
        assert_eq!(Some(z.at.unix_ms()), v["unixMs"].as_i64(), "{v}");
        assert_eq!(z.zone.as_str(), s(v, "zone"));
        assert_eq!(z.to_string(), s(v, "normal"));
    }
    for v in list(&f, "invalid") {
        assert!(ZonedTime::parse(&s(v, "text")).is_err(), "{v}");
    }
}

#[test]
fn addresses() {
    let f = load("addresses.json");
    for v in list(&f, "valid") {
        let a = Address::parse(&s(v, "input")).unwrap_or_else(|e| panic!("{v}: {e}"));
        assert_eq!(a.to_string(), s(v, "normal"));
        let back: Address = serde_json::from_value(v["normal"].clone()).expect("normal form reads");
        assert_eq!(back, a);
    }
    for v in list(&f, "invalid") {
        assert!(Address::parse(&s(v, "input")).is_err(), "{v}");
    }
    for v in list(&f, "notNormal") {
        assert!(
            serde_json::from_value::<Address>(v.clone()).is_err(),
            "JSON holds the normal form only: {v}"
        );
    }
}

#[test]
fn parties() {
    let f = load("parties.json");
    for v in list(&f, "valid") {
        let p: Party = serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{v}: {e}"));
        assert_eq!(&serde_json::to_value(&p).expect("json"), v, "round trip");
    }
    for v in list(&f, "invalid") {
        assert!(serde_json::from_value::<Party>(v.clone()).is_err(), "{v}");
    }
}

#[test]
fn envelopes() {
    let f = load("envelopes.json");
    for v in list(&f, "valid") {
        let e: Envelope = serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{v}: {e}"));
        e.check().expect("valid");
        let mut want = v.clone();
        if want.get("datacontenttype").is_none() {
            want["datacontenttype"] = "application/json".into();
        }
        assert_eq!(serde_json::to_value(&e).expect("json"), want, "round trip");
    }
    for v in list(&f, "invalid") {
        assert!(
            serde_json::from_value::<Envelope>(v["event"].clone()).is_err(),
            "{}",
            v["why"]
        );
    }
}

#[test]
fn refusals() {
    let f = load("refusals.json");
    for v in list(&f, "valid") {
        let r: Refusal = serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{v}: {e}"));
        assert_eq!(&serde_json::to_value(&r).expect("json"), v, "round trip");
    }
    for v in list(&f, "invalid") {
        assert!(
            serde_json::from_value::<Refusal>(v["problem"].clone()).is_err(),
            "{}",
            v["why"]
        );
    }
}

#[test]
fn manifests() {
    let f = load("manifests.json");
    for v in list(&f, "valid") {
        let m: Manifest = serde_json::from_value(v.clone()).unwrap_or_else(|e| panic!("{v}: {e}"));
        assert_eq!(&serde_json::to_value(&m).expect("json"), v, "round trip");
    }
    for v in list(&f, "invalid") {
        assert!(
            serde_json::from_value::<Manifest>(v["manifest"].clone()).is_err(),
            "{}",
            v["why"]
        );
    }
}

#[test]
fn id_map_contract() {
    cal::contract::block_on(cal::convention::external::id_map(
        &cal::convention::external::MemoryIdMap::default(),
    ));
}

#[test]
fn a_derived_key_stays_a_key_and_two_steps_never_share_one() {
    let key = IdempotencyKey::new("k1").expect("a key");
    let step = "a\nb \"c\" \u{e9}";
    let derived = key.derive(step);
    assert_eq!(derived.as_str(), "k1/a%0Ab%20\"c\"%20%C3%A9");
    assert_eq!(IdempotencyKey::new(derived.as_str()), Ok(derived.clone()));
    assert_eq!(key.derive(step), derived);
    // What the escape writes, a step cannot write itself.
    assert_ne!(key.derive("a\nb"), key.derive("a%0Ab"));
    assert_ne!(key.derive("a/b"), key.derive("a").derive("b"));
}

#[test]
fn a_long_derived_key_keeps_its_step() {
    let long = IdempotencyKey::new(&"x".repeat(128)).expect("a key");
    let (a, b) = (long.derive("a"), long.derive("b"));
    assert_ne!(a, b);
    assert_ne!(a, long);
    assert_eq!(IdempotencyKey::new(a.as_str()), Ok(a.clone()));
    // Pinned: a stored key derives the same way in the next release.
    let pinned = format!("{}%#26207a458fb6506437c847aa772fc3ad", "x".repeat(94));
    assert_eq!(a.as_str(), pinned);
    // The cut never splits an escape, wherever it falls.
    for length in 1..=3 {
        let key = IdempotencyKey::new(&"x".repeat(length)).expect("a key");
        let derived = key.derive(&"\n".repeat(60));
        assert!(derived.as_str().len() <= 128, "{derived:?}");
        let (head, hash) = derived.as_str().split_once("%#").expect("cut");
        assert_eq!(hash.len(), 32, "{derived:?}");
        let escaped = head.split_once('/').expect("a step").1;
        assert_eq!(escaped, "%0A".repeat(escaped.len() / 3), "{derived:?}");
    }
}

#[test]
fn the_key_of_a_reaction_is_a_key() {
    let f = load("envelopes.json");
    let e: Envelope = serde_json::from_value(list(&f, "valid")[0].clone()).expect("an envelope");
    let cx = Context::reacting(Actor::rule("cal.b.paid"), &e, "a\nb");
    assert_eq!(cx.key.as_str(), format!("{}/a%0Ab", e.id));
}

#[test]
fn an_operation_names_a_slot_or_a_noun() {
    for name in ["cal.b.book", "cgs.order.submit", "cso.post.create"] {
        assert_eq!(check_operation(name), Ok(()), "{name}");
    }
    for name in [
        "order.submit",
        "cgs.Order.submit",
        "cgs..submit",
        "cgs.order",
        "cgs.a.b.c",
        "cgs.1.submit",
    ] {
        assert!(check_operation(name).is_err(), "{name}");
    }
}
