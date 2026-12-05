use automata_game::address::FIRE_VOLLEY_FUNCTION;
use automata_game::boss_volley::{
    EVERY_VOLLEY_LOGGED_UP_TO, VolleyLead, VolleyLog, VolleyStep, told_volleys,
    volley_fight_over_line, volley_fired, volley_replayed_line, volley_sent_line, volley_step,
    volleys_to_replay,
};
use automata_game::enemies::EnemyId;
use automata_game::exe::ExeVariant;

fn first_boss() -> EnemyId {
    EnemyId::Placed {
        layout: 0x0F5D_BB7A,
        entry: 0x0999_05DE,
    }
}

#[test]
fn the_fire_function_is_the_one_found_in_both_exes() {
    assert_eq!(FIRE_VOLLEY_FUNCTION.rva(ExeVariant::Main), 0x61AC10);
    assert_eq!(FIRE_VOLLEY_FUNCTION.rva(ExeVariant::Compat), 0x613B70);
}

#[test]
fn the_guest_skips_its_own_volley_only_while_the_boss_is_led() {
    assert_eq!(
        volley_step(VolleyLead::FollowedFromTheHost, false),
        VolleyStep::Skip
    );
    assert_eq!(volley_step(VolleyLead::NotLed, false), VolleyStep::FireOwn);
}

#[test]
fn a_heard_volley_fires_on_a_boss_the_guest_follows() {
    assert_eq!(
        volley_step(VolleyLead::FollowedFromTheHost, true),
        VolleyStep::FireOwn
    );
}

#[test]
fn the_host_fires_its_own_volley_and_tells_it_for_a_boss_it_leads() {
    assert_eq!(
        volley_step(VolleyLead::LedByThisCopy, false),
        VolleyStep::FireOwnAndTell
    );
}

#[test]
fn a_volley_counts_as_fired_only_when_a_due_timer_was_reset() {
    assert!(volley_fired(-2.5, 15.0));
    assert!(volley_fired(0.0, 15.0));
    assert!(!volley_fired(7.0, 7.0), "not yet due");
    assert!(
        !volley_fired(-2.5, -2.5),
        "due but held back by the hold word"
    );
}

#[test]
fn every_early_volley_is_logged_and_then_every_tenth_with_the_count_in_each_line() {
    let mut log = VolleyLog::default();
    let logged: Vec<u32> = (1..=100)
        .filter_map(|_| {
            let (number, logged) = log.note(first_boss());
            logged.then_some(number)
        })
        .collect();
    let early = EVERY_VOLLEY_LOGGED_UP_TO as usize;
    assert_eq!(
        logged[..early],
        (1..=EVERY_VOLLEY_LOGGED_UP_TO).collect::<Vec<_>>()
    );
    assert_eq!(logged[early..], [50, 60, 70, 80, 90, 100]);
    assert!(volley_sent_line(first_boss(), 50).contains("volley 50"));
    assert!(volley_replayed_line(first_boss(), 50, 3).contains("3 own volleys skipped"));
}

#[test]
fn a_boss_that_leaves_the_list_gets_a_closing_line_with_its_volley_count() {
    let mut log = VolleyLog::default();
    for _ in 0..57 {
        log.note(first_boss());
    }
    assert!(log.keep_only(&[first_boss()]).is_empty());
    assert_eq!(
        log.keep_only(&[]),
        vec![volley_fight_over_line(first_boss(), 57)]
    );
    assert!(log.keep_only(&[]).is_empty());
}

#[test]
fn only_the_bosses_that_fired_are_told_in_the_order_they_fired() {
    let second = EnemyId::Placed {
        layout: 1,
        entry: 2,
    };
    let bosses = [(0x10, first_boss()), (0x20, second)];
    assert_eq!(
        told_volleys(&[0x20, 0x10, 0x20], &bosses),
        vec![second, first_boss(), second]
    );
    assert!(
        told_volleys(&[0x30], &bosses).is_empty(),
        "a body that left the list"
    );
    assert!(told_volleys(&[], &bosses).is_empty());
}

#[test]
fn each_heard_volley_replays_once_on_its_own_boss_and_only_when_ready() {
    let led = [(first_boss(), 0x10usize)];
    assert_eq!(
        volleys_to_replay(&[first_boss(), first_boss()], &led, |_| true),
        vec![(first_boss(), 0x10), (first_boss(), 0x10)]
    );
    assert!(volleys_to_replay(&[first_boss()], &led, |_| false).is_empty());
    assert!(volleys_to_replay(&[], &led, |_| true).is_empty());
}
