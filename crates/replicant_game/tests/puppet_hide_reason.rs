use replicant_game::puppet::{PuppetHideReason, puppet_hide_reason};

#[test]
fn an_event_scene_hides_the_puppet() {
    assert_eq!(
        puppet_hide_reason(true, false),
        Some(PuppetHideReason::EventScene)
    );
}

#[test]
fn the_boss_fight_hides_the_puppet() {
    assert_eq!(
        puppet_hide_reason(false, true),
        Some(PuppetHideReason::BossFight)
    );
}

#[test]
fn a_scene_during_the_boss_fight_hides_it_for_both_reasons() {
    assert_eq!(
        puppet_hide_reason(true, true),
        Some(PuppetHideReason::EventSceneAndBossFight)
    );
}

#[test]
fn neither_shows_the_puppet() {
    assert_eq!(puppet_hide_reason(false, false), None);
}
