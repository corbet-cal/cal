//! The stand-in passes the contract.

use cal::contract::{self, Seed, block_on, cx};
use cal::convention::party::Party;
use cal::memory::{DeclaredCalendars, Memory};
use cal::noun::Owner;
use cal::noun::{Lengths, Place, WeeklyWindow, WorkingHours};
use cal::slots::f::Availability;
use cal::store::CalendarStore;
use cal::time::{Date, LocalTime, Span, Weekday, Zone};
use cal::{Slot, Stability};

#[test]
fn store() {
    block_on(contract::store(&Memory::new()));
}
#[test]
fn availability() {
    block_on(contract::availability(&Memory::new()));
}
#[test]
fn booking() {
    block_on(contract::booking(&Memory::new()));
}
#[test]
fn personal() {
    block_on(contract::personal(&Memory::new()));
}
#[test]
fn gateway() {
    block_on(contract::gateway(&Memory::new()));
}
#[test]
fn journal() {
    block_on(contract::journal(&Memory::new()));
}
#[test]
fn reminders() {
    block_on(contract::reminders(&Memory::new()));
}
#[test]
fn sharing() {
    block_on(contract::sharing(&Memory::new()));
}
#[test]
fn exchange() {
    let m = Memory::new();
    block_on(contract::exchange(&m));
    let sent = m.mail().sent();
    assert_eq!(
        sent.len(),
        2,
        "two invitations went through the mail family"
    );
    assert!(
        sent[0]
            .calendar
            .as_deref()
            .is_some_and(|c| c.contains("METHOD:REQUEST"))
    );
}
#[test]
fn zones() {
    block_on(contract::zones(&Memory::new()));
}
#[test]
fn members() {
    block_on(contract::members(&Memory::new()));
}
#[test]
fn check() {
    block_on(contract::check(&Memory::new()));
}
#[test]
fn plan() {
    let m = Memory::new();
    let owner = m.seed_member("planned");
    let d = DeclaredCalendars {
        owner,
        names: vec!["work".into(), "private".into()],
    };
    block_on(contract::plan(&m, &d));
}

#[test]
fn agent() {
    let m = Memory::new();
    let host = m.seed_member("host");
    let cal = block_on(m.create_calendar(&cx("ag0"), &host, "bookings")).unwrap();
    block_on(m.set_working_hours(&cx("ag1"), office(&host))).unwrap();
    let ty = m.seed_meeting_type(contract::TypeSeed {
        owner: host,
        lengths: Lengths::single(30).unwrap(),
        place: Place::Unset,
        needs_approval: false,
        needs_payment: false,
        calendar: cal.id,
    });
    let guest = Party::Unresolved {
        address: cal::convention::address::Address::parse("g@example.org").unwrap(),
        name: None,
    };
    let b = block_on(cal::slots::b::Bookings::book(
        &m,
        &cx("ag2"),
        cal::slots::b::BookingRequest {
            meeting_type: ty.id,
            guest: guest.clone(),
            start: contract::at(0, 10, 0),
            booked_in_zone: Zone::utc(),
            length_minutes: None,
            offer: None,
        },
    ))
    .unwrap();
    let offer = serde_json::json!({
        "meetingType": ty.id, "party": guest, "expires": contract::at(9, 0, 0),
    });
    let cancel = serde_json::json!({ "booking": b.id });
    block_on(contract::agent(
        &m,
        host,
        ("cal.b.offer", offer),
        ("cal.b.cancel", cancel),
    ));
    let after = block_on(cal::slots::b::Bookings::booking(&m, &b.id)).unwrap();
    assert_eq!(
        after.status,
        cal::noun::BookingStatus::Cancelled,
        "the approved call ran"
    );
    let kinds: Vec<String> = m.envelopes().into_iter().map(|e| e.kind).collect();
    assert!(kinds.contains(&"cal.approval.requested".to_owned()));
    assert!(kinds.contains(&"cal.approval.given".to_owned()));
}

fn office(owner: &cal::id::PersonId) -> WorkingHours {
    WorkingHours {
        owner: *owner,
        time_zone: Zone::utc(),
        weekly: [
            Weekday::Mo,
            Weekday::Tu,
            Weekday::We,
            Weekday::Th,
            Weekday::Fr,
        ]
        .into_iter()
        .map(|day| WeeklyWindow {
            day,
            from: LocalTime::new(9, 0).unwrap(),
            to: LocalTime::new(17, 0).unwrap(),
        })
        .collect(),
        overrides: vec![],
    }
}

#[test]
fn slots_have_promises() {
    for s in Slot::ALL {
        assert!(!s.promise().is_empty());
    }
    assert_eq!(Slot::L.stability(), Stability::NoInterface);
    assert_eq!(Slot::R.stability(), Stability::Unstable);
    assert_eq!(Slot::H.stability(), Stability::Draft);
}

#[test]
fn civil_dates_round_trip() {
    let d = Date::new(2027, 1, 4).unwrap();
    assert_eq!(Weekday::of(d), Weekday::Mo);
    assert_eq!(Date::from_days_since_epoch(d.days_since_epoch()), Ok(d));
    assert!(Date::new(2027, 2, 29).is_err());
    assert!(Date::new(2028, 2, 29).is_ok());
    for days in [-700_000, -1, 0, 59, 365, 11_016, 2_932_896] {
        let date = Date::from_days_since_epoch(days).expect("in range");
        assert_eq!(date.days_since_epoch(), days);
    }
    assert!(LocalTime::new(24, 0).is_ok());
    assert!(LocalTime::new(24, 1).is_err());
}

#[test]
fn hours_in_a_zone_east_of_utc() {
    let m = Memory::new();
    let p = m.seed_member("east");
    block_on(m.set_working_hours(
        &cx("e1"),
        WorkingHours {
            owner: p,
            time_zone: Zone::parse("Etc/GMT-1").unwrap(),
            weekly: vec![WeeklyWindow {
                day: Weekday::Mo,
                from: LocalTime::new(9, 0).unwrap(),
                to: LocalTime::new(10, 0).unwrap(),
            }],
            overrides: vec![],
        },
    ))
    .unwrap();
    let day = Span::new(contract::at(0, 0, 0), contract::at(1, 0, 0)).unwrap();
    let found = block_on(m.find_time(&[p], day, 60)).unwrap();
    assert_eq!(
        found,
        vec![Span::new(contract::at(0, 8, 0), contract::at(0, 9, 0)).unwrap()]
    );
}

#[test]
fn calendar_event_json_uses_jscalendar_names() {
    let m = Memory::new();
    let p = m.seed_member("json");
    let cal = block_on(m.create_calendar(&cx("j1"), &p, "work")).unwrap();
    let new = cal::noun::NewEvent::simple(
        "x",
        cal::time::When::timed(contract::at(0, 9, 0), contract::at(0, 10, 0), Zone::utc()).unwrap(),
    );
    let e = block_on(m.create_event(&cx("j2"), &cal.id, new)).unwrap();
    let v = serde_json::to_value(&e).unwrap();
    for key in [
        "uid",
        "sequence",
        "title",
        "utcStart",
        "utcEnd",
        "timeZone",
        "status",
        "freeBusyStatus",
    ] {
        assert!(v.get(key).is_some(), "member {key}");
    }
    let back: cal::noun::CalendarEvent = serde_json::from_value(v).unwrap();
    assert_eq!(back, e);
}

/// The wall-clock form is the calendar's own; the convention's forms are
/// tried the same way in `conventions.rs`.
#[test]
fn a_wide_character_in_a_time_of_day_never_panics() {
    for wide in ["\u{e4}", "\u{20ac}", "\u{1f600}"] {
        for from in 0..=5 {
            for to in [from, (from + wide.len()).min(5)] {
                let t = format!("{}{wide}{}", &"08:00"[..from], &"08:00"[to..]);
                let _ = LocalTime::try_from(t);
            }
        }
    }
}

#[test]
fn an_owner_is_read_in_the_old_and_the_new_form() {
    let person = cal::id::PersonId::mint().unwrap();
    let mailbox = cal::id::MailboxId::mint().unwrap();
    let read = serde_json::from_value::<Owner>;
    let tagged = serde_json::json!({ "person": person });
    assert_eq!(read(tagged.clone()).unwrap(), Owner::Person(person));
    assert_eq!(
        read(serde_json::json!(person)).unwrap(),
        Owner::Person(person)
    );
    assert_eq!(serde_json::to_value(Owner::Person(person)).unwrap(), tagged);
    let later = serde_json::json!({ "mailbox": mailbox, "later": 1 });
    assert_eq!(read(later).unwrap(), Owner::Mailbox(mailbox));
    for wrong in [
        serde_json::json!({ "person": person, "mailbox": mailbox }),
        serde_json::json!({ "later": person }),
    ] {
        assert!(read(wrong.clone()).is_err(), "{wrong}");
    }
}

#[test]
fn the_ends_of_the_years_are_refused_or_cut_not_panics() {
    use cal::time::When;
    let last = Date::new(9999, 12, 31).unwrap();
    assert!(When::all_day(last, 2, Zone::utc()).is_err());
    assert!(When::all_day(last, u32::MAX, Zone::utc()).is_err());
    let span = When::all_day(last, 1, Zone::utc())
        .unwrap()
        .span(-3_600_000);
    assert!(span.start() < span.end());
    let first = Date::new(0, 1, 1).unwrap();
    let span = When::all_day(first, 1, Zone::utc())
        .unwrap()
        .span(3_600_000);
    assert!(span.start() < span.end());
}

#[test]
fn decide_replay_is_bound_to_the_deciding_person() {
    use cal::convention::agent::{Code, Context, Effect, Grant};
    use cal::convention::envelope::{Actor, Cause};
    use cal::convention::external::External;
    use cal::slots::a::Agent;
    use cal::slots::b::{BookingRequest, Bookings};
    let m = Memory::new();
    let host = m.seed_member("host");
    let cal = block_on(m.create_calendar(&cx("dr0"), &host, "bookings")).unwrap();
    block_on(m.set_working_hours(&cx("dr1"), office(&host))).unwrap();
    let ty = m.seed_meeting_type(contract::TypeSeed {
        owner: host,
        lengths: Lengths::single(30).unwrap(),
        place: Place::Unset,
        needs_approval: false,
        needs_payment: false,
        calendar: cal.id,
    });
    let guest = Party::Unresolved {
        address: cal::convention::address::Address::parse("g@example.org").unwrap(),
        name: None,
    };
    let b = block_on(Bookings::book(
        &m,
        &cx("dr2"),
        BookingRequest {
            meeting_type: ty.id,
            guest,
            start: contract::at(0, 10, 0),
            booked_in_zone: Zone::utc(),
            length_minutes: None,
            offer: None,
        },
    ))
    .unwrap();
    let agent_cx = Context {
        actor: Actor::Agent {
            name: "helper".into(),
            for_person: host,
        },
        ..cx("dr3")
    };
    let grant = Grant {
        for_person: host,
        effects: vec![Effect::Read, Effect::Act],
        operations: None,
        until: None,
    };
    let err = block_on(Agent::call(
        &m,
        &agent_cx,
        &grant,
        "cal.b.cancel",
        &serde_json::json!({ "booking": b.id }),
    ))
    .expect_err("needs approval");
    assert_eq!(err.code, Code::NeedsApproval);
    let approval = err.approval.expect("approval id");
    // a decision whose envelope would be refused changes nothing: the approval is still there afterwards
    let nameless = Context {
        actor: Actor::Person(host),
        cause: Cause::Outside(External {
            system: "example.org".into(),
            kind: "message".into(),
            value: String::new(),
        }),
        ..cx("dec0")
    };
    let err = block_on(Agent::decide(&m, &nameless, &approval, true)).expect_err("empty cause");
    assert_eq!(err.code, Code::Invalid);
    let host_cx = Context {
        actor: Actor::Person(host),
        ..cx("dec1")
    };
    let first = block_on(Agent::decide(&m, &host_cx, &approval, true)).expect("host decides");
    let repeat = block_on(Agent::decide(&m, &host_cx, &approval, true)).expect("host repeats");
    assert_eq!(repeat, first);
    let other_cx = Context {
        actor: Actor::Other("service/later".into()),
        ..cx("dec1")
    };
    let err = block_on(Agent::decide(&m, &other_cx, &approval, true)).expect_err("other refused");
    assert_eq!(err.code, Code::NotAllowed);
    let stranger_cx = Context {
        actor: Actor::Person(cal::id::PersonId::mint().unwrap()),
        ..cx("dec1")
    };
    assert!(block_on(Agent::decide(&m, &stranger_cx, &approval, true)).is_err());
}

#[test]
fn old_percent_sendto_is_refused() {
    let bad = serde_json::json!({ "imip": "mailto:a%2Fb@example.org" });
    assert!(serde_json::from_value::<cal::noun::SendTo>(bad).is_err());
}

#[test]
fn change_envelope_rejects_unchecked_changed_and_rule() {
    use cal::change::Change;
    use cal::convention::envelope::{Actor, Cause};
    use cal::convention::external::External;
    use cal::id::ReminderId;
    use cal::noun::NewEvent;
    use cal::time::When;
    let m = Memory::new();
    let host = m.seed_member("host");
    let cal = block_on(m.create_calendar(&cx("ce0"), &host, "work")).unwrap();
    let ev = block_on(m.create_event(
        &cx("ce1"),
        &cal.id,
        NewEvent::simple(
            "x",
            When::timed(contract::at(0, 9, 0), contract::at(0, 10, 0), Zone::utc()).unwrap(),
        ),
    ))
    .unwrap();
    let cause = Cause::Outside(External::new("test", "event", "1").unwrap());
    let updated = Change::EventUpdated {
        event: ev.clone(),
        changed: vec!["alice@example.org".into()],
    };
    assert!(
        updated
            .envelope_with(
                Actor::rule("cal.l.sync"),
                cause.clone(),
                None,
                contract::at(0, 9, 0),
                None,
            )
            .is_err()
    );
    let due = Change::ReminderDue {
        reminder: ReminderId::mint().unwrap(),
        event: ev.id,
        at: contract::at(0, 9, 0),
        rule: Some("alice@example.org".into()),
        about: None,
    };
    assert!(
        due.envelope_with(
            Actor::rule("cal.n.remind"),
            cause,
            None,
            contract::at(0, 9, 0),
            None,
        )
        .is_err()
    );
}

#[test]
fn find_time_bad_json_does_not_repeat_input() {
    use cal::convention::agent::{Code, Context, Effect, Grant};
    use cal::convention::envelope::Actor;
    use cal::slots::a::Agent;
    let m = Memory::new();
    let host = m.seed_member("host");
    let agent_cx = Context {
        actor: Actor::Agent {
            name: "helper".into(),
            for_person: host,
        },
        ..cx("ft0")
    };
    let grant = Grant {
        for_person: host,
        effects: vec![Effect::Read],
        operations: None,
        until: None,
    };
    let err = block_on(Agent::call(
        &m,
        &agent_cx,
        &grant,
        "cal.f.find_time",
        &serde_json::json!({
            "people": [host],
            "window": { "start": contract::at(0, 9, 0), "end": contract::at(0, 10, 0) },
            "lengthMinutes": "secret@example.org",
        }),
    ))
    .expect_err("invalid lengthMinutes");
    assert_eq!(err.code, Code::Invalid);
    assert!(!err.to_string().contains("secret@example.org"), "{err}");
}

#[test]
fn point_span_round_trips_through_json() {
    use cal::time::When;
    let t = contract::at(0, 9, 0);
    let span = When::timed(t, t, Zone::utc()).unwrap().span(0);
    let wire = serde_json::to_value(span).expect("serialize point span");
    let back: Span = serde_json::from_value(wire).expect("deserialize point span");
    assert_eq!(back, span);
    assert!(back.is_point());
    let reversed =
        serde_json::json!({ "start": contract::at(0, 10, 0), "end": contract::at(0, 9, 0) });
    assert!(serde_json::from_value::<Span>(reversed).is_err());
}

#[test]
fn point_at_maximum_instant_is_found_by_terminal_window() {
    use cal::noun::NewEvent;
    use cal::time::{Instant, When};
    let last = Instant::parse("9999-12-31T23:59:59.999Z").unwrap();
    let start = Instant::parse("9999-12-31T23:00:00.000Z").unwrap();
    let m = Memory::new();
    let host = m.seed_member("host");
    let cal = block_on(m.create_calendar(&cx("pm0"), &host, "work")).unwrap();
    let ev = block_on(m.create_event(
        &cx("pm1"),
        &cal.id,
        NewEvent::simple("due", When::timed(last, last, Zone::utc()).unwrap()),
    ))
    .unwrap();
    assert_eq!(
        block_on(m.events(&cal.id, Span::new(start, last).unwrap())).unwrap(),
        vec![ev]
    );
    assert!(
        block_on(m.events(
            &cal.id,
            Span::new(start, last.plus_ms(-1).unwrap()).unwrap()
        ))
        .unwrap()
        .is_empty()
    );
    let t9 = contract::at(0, 9, 0);
    let t10 = contract::at(0, 10, 0);
    let mid = block_on(m.create_event(
        &cx("pm2"),
        &cal.id,
        NewEvent::simple("mid", When::timed(t10, t10, Zone::utc()).unwrap()),
    ))
    .unwrap();
    let found = block_on(m.events(&cal.id, Span::new(t9, t10).unwrap())).unwrap();
    assert!(!found.contains(&mid));
}

#[test]
fn working_hours_to_midnight_on_last_day_still_yield_slots() {
    use cal::noun::{DateOverride, DayWindow};
    use cal::time::Instant;
    let m = Memory::new();
    let p = m.seed_member("last");
    let last_day = Date::new(9999, 12, 31).unwrap();
    block_on(m.set_working_hours(
        &cx("ld0"),
        WorkingHours {
            owner: p,
            time_zone: Zone::utc(),
            weekly: vec![],
            overrides: vec![DateOverride {
                date: last_day,
                windows: vec![DayWindow {
                    from: LocalTime::new(9, 0).unwrap(),
                    to: LocalTime::new(24, 0).unwrap(),
                }],
            }],
        },
    ))
    .unwrap();
    let s = Instant::parse("9999-12-31T09:00:00Z").unwrap();
    let e = Instant::parse("9999-12-31T10:00:00Z").unwrap();
    let found = block_on(m.find_time(&[p], Span::new(s, e).unwrap(), 60)).unwrap();
    assert_eq!(found, vec![Span::new(s, e).unwrap()]);
}

#[test]
fn reminder_before_year_zero_clamps_to_earliest_instant() {
    use cal::noun::{NewEvent, Trigger};
    use cal::slots::n::{NewReminder, Reminders};
    use cal::time::{Instant, When};
    let m = Memory::new();
    let p = m.seed_member("zero");
    let cal = block_on(m.create_calendar(&cx("rz0"), &p, "work")).unwrap();
    let ev = block_on(
        m.create_event(
            &cx("rz1"),
            &cal.id,
            NewEvent::simple(
                "early",
                When::timed(
                    Instant::parse("0000-01-01T00:10:00Z").unwrap(),
                    Instant::parse("0000-01-01T01:00:00Z").unwrap(),
                    Zone::utc(),
                )
                .unwrap(),
            ),
        ),
    )
    .unwrap();
    block_on(Reminders::add_reminder(
        &m,
        &cx("rz2"),
        NewReminder {
            event: ev.id,
            trigger: Trigger::BeforeStart(15),
            to: Some(Party::Person(p)),
            rule: None,
            about: None,
        },
    ))
    .unwrap();
    let midnight = Instant::parse("0000-01-01T00:00:00Z").unwrap();
    let fired = m.advance_to(midnight).unwrap();
    assert_eq!(fired.len(), 1);
    assert_eq!(fired[0].kind, "cal.reminder.due");
    assert_eq!(fired[0].data["at"], "0000-01-01T00:00:00.000Z");
    assert!(
        m.advance_to(Instant::parse("0000-01-01T00:10:00Z").unwrap())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn invalid_outside_cause_is_rejected_on_reminder_insert() {
    use cal::convention::agent::{Code, Context};
    use cal::convention::envelope::Cause;
    use cal::convention::external::External;
    use cal::noun::{NewEvent, Trigger};
    use cal::slots::n::{NewReminder, Reminders};
    use cal::time::When;
    let m = Memory::new();
    let p = m.seed_member("rem");
    let cal = block_on(m.create_calendar(&cx("ri0"), &p, "work")).unwrap();
    let ev = block_on(m.create_event(
        &cx("ri1"),
        &cal.id,
        NewEvent::simple(
            "ev",
            When::timed(contract::at(0, 10, 0), contract::at(0, 11, 0), Zone::utc()).unwrap(),
        ),
    ))
    .unwrap();
    let bad_cx = Context {
        cause: Cause::Outside(External {
            system: "bad system".into(),
            kind: "k".into(),
            value: "1".into(),
        }),
        ..cx("ri2")
    };
    let err = block_on(Reminders::add_reminder(
        &m,
        &bad_cx,
        NewReminder {
            event: ev.id,
            trigger: Trigger::At(contract::at(0, 10, 0)),
            to: Some(Party::Person(p)),
            rule: None,
            about: None,
        },
    ))
    .expect_err("invalid outside cause");
    assert_eq!(err.code, Code::Invalid);
}

#[test]
fn two_people_approving_different_cancellations_with_same_key_do_not_collide() {
    use cal::convention::agent::{Code, Context, Effect, Grant};
    use cal::convention::envelope::Actor;
    use cal::noun::BookingStatus;
    use cal::slots::a::Agent;
    use cal::slots::b::{BookingRequest, Bookings};
    let m = Memory::new();
    let alice = m.seed_member("alice");
    let bob = m.seed_member("bob");
    let setup = |host: cal::id::PersonId, prefix: &str, guest_email: &str| {
        let cal = block_on(m.create_calendar(&cx(&format!("{prefix}0")), &host, "bookings"))
            .expect("calendar");
        block_on(m.set_working_hours(&cx(&format!("{prefix}1")), office(&host))).expect("hours");
        let ty = m.seed_meeting_type(contract::TypeSeed {
            owner: host,
            lengths: Lengths::single(30).unwrap(),
            place: Place::Unset,
            needs_approval: false,
            needs_payment: false,
            calendar: cal.id,
        });
        let guest = Party::Unresolved {
            address: cal::convention::address::Address::parse(guest_email).unwrap(),
            name: None,
        };
        let b = block_on(Bookings::book(
            &m,
            &cx(&format!("{prefix}2")),
            BookingRequest {
                meeting_type: ty.id,
                guest,
                start: contract::at(0, 10, 0),
                booked_in_zone: Zone::utc(),
                length_minutes: None,
                offer: None,
            },
        ))
        .expect("booking");
        let agent_cx = Context {
            actor: Actor::Agent {
                name: "helper".into(),
                for_person: host,
            },
            ..cx(&format!("{prefix}3"))
        };
        let grant = Grant {
            for_person: host,
            effects: vec![Effect::Read, Effect::Act],
            operations: None,
            until: None,
        };
        let err = block_on(Agent::call(
            &m,
            &agent_cx,
            &grant,
            "cal.b.cancel",
            &serde_json::json!({ "booking": b.id }),
        ))
        .expect_err("needs approval");
        assert_eq!(err.code, Code::NeedsApproval);
        (b.id, err.approval.expect("approval id"))
    };
    let (b_alice, approval_alice) = setup(alice, "al", "g1@example.org");
    let (b_bob, approval_bob) = setup(bob, "bo", "g2@example.org");
    let alice_cx = Context {
        actor: Actor::Person(alice),
        ..cx("shared-dec")
    };
    let bob_cx = Context {
        actor: Actor::Person(bob),
        ..cx("shared-dec")
    };
    let first_alice =
        block_on(Agent::decide(&m, &alice_cx, &approval_alice, true)).expect("alice decides");
    let first_bob = block_on(Agent::decide(&m, &bob_cx, &approval_bob, true)).expect("bob decides");
    assert_eq!(
        block_on(Bookings::booking(&m, &b_alice))
            .expect("alice booking")
            .status,
        BookingStatus::Cancelled
    );
    assert_eq!(
        block_on(Bookings::booking(&m, &b_bob))
            .expect("bob booking")
            .status,
        BookingStatus::Cancelled
    );
    assert_eq!(
        block_on(Agent::decide(&m, &alice_cx, &approval_alice, true)).expect("alice replays"),
        first_alice
    );
    assert_eq!(
        block_on(Agent::decide(&m, &bob_cx, &approval_bob, true)).expect("bob replays"),
        first_bob
    );
}

#[test]
fn a_booking_that_would_run_past_the_last_instant_is_refused() {
    use cal::convention::agent::Code;
    use cal::noun::{DateOverride, DayWindow};
    use cal::slots::b::{BookingRequest, Bookings};
    use cal::time::Instant;
    let m = Memory::new();
    let host = m.seed_member("host");
    let cal = block_on(m.create_calendar(&cx("lb0"), &host, "bookings")).unwrap();
    block_on(m.set_working_hours(
        &cx("lb1"),
        WorkingHours {
            owner: host,
            time_zone: Zone::utc(),
            weekly: vec![],
            overrides: vec![DateOverride {
                date: Date::new(9999, 12, 31).unwrap(),
                windows: vec![DayWindow {
                    from: LocalTime::new(9, 0).unwrap(),
                    to: LocalTime::new(24, 0).unwrap(),
                }],
            }],
        },
    ))
    .unwrap();
    let ty = m.seed_meeting_type(contract::TypeSeed {
        owner: host,
        lengths: Lengths::single(30).unwrap(),
        place: Place::Unset,
        needs_approval: false,
        needs_payment: false,
        calendar: cal.id,
    });
    let at = |time: &str| Instant::parse(&format!("9999-12-31T{time}:00Z")).unwrap();
    let ask = |start| BookingRequest {
        meeting_type: ty.id,
        guest: Party::Unresolved {
            address: cal::convention::address::Address::parse("g@example.org").unwrap(),
            name: None,
        },
        start,
        booked_in_zone: Zone::utc(),
        length_minutes: None,
        offer: None,
    };
    let err = block_on(Bookings::book(&m, &cx("lb2"), ask(at("23:59")))).expect_err("too late");
    assert_eq!(err.code, Code::Invalid);
    let b = block_on(Bookings::book(&m, &cx("lb3"), ask(at("22:00")))).expect("fits");
    let err = block_on(Bookings::reschedule(&m, &cx("lb4"), &b.id, at("23:59"))).expect_err("late");
    assert_eq!(err.code, Code::Invalid);
}

#[test]
fn whole_days_past_the_last_date_are_not_written() {
    use cal::noun::NewEvent;
    use cal::time::When;
    let when = |days| When::AllDay {
        first: Date::new(9999, 12, 31).unwrap(),
        days,
        zone: Zone::utc(),
    };
    assert!(serde_json::to_string(&when(1)).is_ok());
    assert!(serde_json::to_string(&when(2)).is_err());
    assert!(serde_json::to_string(&when(0)).is_err());
    let m = Memory::new();
    let host = m.seed_member("host");
    let cal = block_on(m.create_calendar(&cx("wd0"), &host, "work")).unwrap();
    let new = NewEvent::simple("too long", when(2));
    assert!(block_on(m.create_event(&cx("wd1"), &cal.id, new)).is_err());
}
