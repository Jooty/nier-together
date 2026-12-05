use std::fs;
use std::path::{Path, PathBuf};

use automata_game::outfit_look::{LOOK_ITEMS, LookKind, look_item_name, look_items};
use nt_launcher::app::{KeyboardMouseExt, NierLauncher, OutfitMemoryExt};
use nt_launcher::config::LauncherConfig;
use nt_launcher::outfits::{
    CHOSEN_LOOK_KINDS, FROM_YOUR_SAVE_LABEL, OutfitBlock, choose_look, item_label, look_choice,
    outfit_slot_of, remembered_path,
};
use nt_launcher_core::{AUTOMATA, CO_OP_CAMPAIGN, FREE_ROAM, REPLICANT};

use crate::late_join::found_card;
use crate::scratch::fresh_dir;

const TWO_B: usize = 0;
const NINE_S: usize = 1;
const A2: usize = 2;
const KEPT_FILE: &str = "[2b]\noutfit = 2\naccessory = 5\n[9s]\noutfit = 1\npod_skin = 4\n";

fn launcher_in(
    root: &Path,
    profile: &'static nt_launcher_core::GameProfile,
) -> (NierLauncher, PathBuf) {
    let mut launcher = NierLauncher::with_config(LauncherConfig::default());
    launcher.profile = profile;
    launcher.game = found_card(profile, root).install;
    let game_dir = launcher.game.as_ref().expect("game").game_dir.clone();
    (launcher, game_dir)
}

fn outfit_of(launcher: &NierLauncher, guest: bool) -> nt_launcher::outfits::OutfitChoice {
    launcher
        .look_choices(guest)
        .into_iter()
        .find(|choice| choice.kind == LookKind::Outfit)
        .expect("an outfit choice")
}

fn file_text(folder: &Path) -> String {
    fs::read_to_string(remembered_path(folder)).expect("the looks file")
}

#[test]
fn each_character_is_offered_its_own_outfits_by_name() {
    let folder = fresh_dir("outfit_options");
    let expected_counts = [(TWO_B, 4), (NINE_S, 2), (A2, 2)];
    for (slot, count) in expected_counts {
        let choice = look_choice(&folder, slot, LookKind::Outfit, false);
        assert_eq!(choice.options.len(), count, "slot {slot}");
        assert_eq!(choice.options[0].label, FROM_YOUR_SAVE_LABEL);
        assert_eq!(choice.options[0].value, None);
        for (option, item) in choice.options[1..]
            .iter()
            .zip(look_items(slot, LookKind::Outfit))
        {
            assert_eq!(option.label, item_label(item.id));
            assert_eq!(option.value, Some(item.value));
        }
    }
}

#[test]
fn no_file_means_from_your_save() {
    let folder = fresh_dir("outfit_no_file");
    let choice = look_choice(&folder, TWO_B, LookKind::Outfit, false);
    assert_eq!(choice.selected_label(), FROM_YOUR_SAVE_LABEL);
    assert_eq!(choice.block, None);
    assert!(choice.usable());
}

#[test]
fn switching_character_shows_that_characters_remembered_outfit() {
    let folder = fresh_dir("outfit_switch");
    fs::write(remembered_path(&folder), KEPT_FILE).expect("written");
    let two_b = look_choice(&folder, TWO_B, LookKind::Outfit, false);
    let nine_s = look_choice(&folder, NINE_S, LookKind::Outfit, false);
    let a2 = look_choice(&folder, A2, LookKind::Outfit, false);
    assert_eq!(two_b.options[two_b.selected].value, Some(2));
    assert_eq!(nine_s.options[nine_s.selected].value, Some(1));
    assert_eq!(a2.selected_label(), FROM_YOUR_SAVE_LABEL);
}

#[test]
fn choosing_an_outfit_changes_only_that_characters_outfit() {
    let folder = fresh_dir("outfit_choose");
    fs::write(remembered_path(&folder), KEPT_FILE).expect("written");
    choose_look(&folder, TWO_B, LookKind::Outfit, Some(3)).expect("written");
    let two_b = look_choice(&folder, TWO_B, LookKind::Outfit, false);
    assert_eq!(two_b.options[two_b.selected].value, Some(3));
    let text = file_text(&folder);
    assert!(text.contains("accessory = 5"), "{text}");
    assert!(text.contains("pod_skin = 4"), "{text}");
    let nine_s = look_choice(&folder, NINE_S, LookKind::Outfit, false);
    assert_eq!(nine_s.options[nine_s.selected].value, Some(1));
}

#[test]
fn from_your_save_removes_only_that_characters_outfit() {
    let folder = fresh_dir("outfit_clear");
    fs::write(remembered_path(&folder), KEPT_FILE).expect("written");
    choose_look(&folder, TWO_B, LookKind::Outfit, None).expect("written");
    assert_eq!(
        look_choice(&folder, TWO_B, LookKind::Outfit, false).selected_label(),
        FROM_YOUR_SAVE_LABEL
    );
    let text = file_text(&folder);
    assert!(text.contains("accessory = 5"), "{text}");
    assert!(text.contains("outfit = 1"), "{text}");
    assert!(text.contains("pod_skin = 4"), "{text}");
}

#[test]
fn a_broken_file_shows_from_your_save_disabled_and_is_not_overwritten() {
    let folder = fresh_dir("outfit_broken");
    let (mut launcher, folder) = launcher_in(&folder, &AUTOMATA);
    fs::write(remembered_path(&folder), "[2b\noutfit = ").expect("written");
    let choice = look_choice(&folder, TWO_B, LookKind::Outfit, false);
    assert_eq!(choice.selected_label(), FROM_YOUR_SAVE_LABEL);
    assert_eq!(choice.block, Some(OutfitBlock::BrokenFile));
    assert!(!choice.usable());
    launcher.choose_look(TWO_B, LookKind::Outfit, Some(2));
    assert_eq!(file_text(&folder), "[2b\noutfit = ");
    assert_eq!(
        launcher.session.outfit_note.as_deref(),
        Some("Could not change the look. The launcher log has the details.")
    );
    assert_eq!(launcher.failures.details().len(), 1);
}

#[test]
fn the_host_rule_off_disables_the_choice_and_shows_from_your_save() {
    let folder = fresh_dir("outfit_rule_off");
    fs::write(remembered_path(&folder), KEPT_FILE).expect("written");
    let choice = look_choice(&folder, TWO_B, LookKind::Outfit, true);
    assert_eq!(choice.selected_label(), FROM_YOUR_SAVE_LABEL);
    assert_eq!(choice.block, Some(OutfitBlock::HostRuleOff));
    assert!(!choice.usable());
}

#[test]
fn the_campaign_follows_the_hosts_switch_and_free_roam_ignores_it() {
    let root = fresh_dir("outfit_rule_launcher");
    let (mut launcher, _) = launcher_in(&root, &AUTOMATA);
    launcher.session.link.rules = CO_OP_CAMPAIGN.rules();
    let blocked = outfit_of(&launcher, false);
    assert_eq!(blocked.block, Some(OutfitBlock::HostRuleOff));
    launcher.config.game.any_look_allowed = true;
    assert_eq!(outfit_of(&launcher, false).block, None);
    launcher.config.game.any_look_allowed = false;
    launcher.session.link.rules = FREE_ROAM.rules();
    assert_eq!(outfit_of(&launcher, false).block, None);
}

#[test]
fn a_guest_follows_the_switch_the_host_sent() {
    let root = fresh_dir("outfit_rule_guest");
    let (mut launcher, _) = launcher_in(&root, &AUTOMATA);
    launcher.session.link.rules = CO_OP_CAMPAIGN.rules();
    launcher.session.link.guest = true;
    launcher.config.game.any_look_allowed = true;
    assert_eq!(
        outfit_of(&launcher, true).block,
        Some(OutfitBlock::HostRuleOff)
    );
    let mut sent = launcher.config.game.session_options();
    sent.any_look_allowed = true;
    launcher.session.host_options_seen = Some(sent);
    assert_eq!(outfit_of(&launcher, true).block, None);
}

#[test]
fn the_choice_follows_the_picked_character() {
    let root = fresh_dir("outfit_picked_character");
    let (mut launcher, folder) = launcher_in(&root, &AUTOMATA);
    fs::write(remembered_path(&folder), KEPT_FILE).expect("written");
    launcher.session.link.rules = FREE_ROAM.rules();
    launcher
        .config
        .game
        .set_character_id(AUTOMATA.game_id, "9s");
    let choice = outfit_of(&launcher, false);
    assert_eq!(choice.slot, NINE_S);
    assert_eq!(choice.options[choice.selected].value, Some(1));
}

#[test]
fn the_first_game_has_no_outfit_choice() {
    let root = fresh_dir("outfit_first_game");
    let (launcher, _) = launcher_in(&root, &REPLICANT);
    assert!(launcher.look_choices(false).is_empty());
}

#[test]
fn a_running_game_is_told_the_change_waits_for_the_next_start() {
    let root = fresh_dir("outfit_running");
    let (mut launcher, _) = launcher_in(&root, &AUTOMATA);
    assert!(launcher.look_notes(&[], false).is_empty());
    launcher.any_game_running = true;
    let notes = launcher.look_notes(&[], false);
    assert_eq!(notes.len(), 1);
    assert!(notes[0].contains("applies next start"), "{}", notes[0]);
    launcher.choose_look(TWO_B, LookKind::Outfit, Some(2));
    assert_eq!(launcher.session.outfit_note, None);
}

#[test]
fn every_character_slot_has_a_character_id() {
    assert_eq!(outfit_slot_of("2b"), Some(TWO_B));
    assert_eq!(outfit_slot_of("9s"), Some(NINE_S));
    assert_eq!(outfit_slot_of("a2"), Some(A2));
    assert_eq!(outfit_slot_of("nobody"), None);
}

#[test]
fn an_id_with_no_name_shows_its_number() {
    assert_eq!(item_label(4242), "4242");
}

#[test]
fn every_offered_look_item_has_a_name() {
    for item in LOOK_ITEMS {
        assert!(
            look_item_name(item.id).is_some(),
            "no name for id {}",
            item.id
        );
    }
}

#[test]
fn each_kind_is_offered_the_ids_the_hook_accepts_for_the_slot() {
    let folder = fresh_dir("look_kind_options");
    for slot in [TWO_B, NINE_S, A2] {
        for kind in CHOSEN_LOOK_KINDS {
            let choice = look_choice(&folder, slot, kind, false);
            let offered = look_items(slot, kind);
            assert_eq!(choice.options.len(), offered.len() + 1, "{slot} {kind:?}");
            for (option, item) in choice.options[1..].iter().zip(offered) {
                assert_eq!(option.value, Some(item.value));
                assert_eq!(option.label, item_label(item.id));
            }
        }
    }
}

#[test]
fn each_kind_writes_and_clears_alone() {
    let folder = fresh_dir("look_kinds_alone");
    for kind in CHOSEN_LOOK_KINDS {
        let first = look_choice(&folder, TWO_B, kind, false).options[1].value;
        choose_look(&folder, TWO_B, kind, first).expect("written");
    }
    let mut remembered = Vec::new();
    for kind in CHOSEN_LOOK_KINDS {
        let choice = look_choice(&folder, TWO_B, kind, false);
        remembered.push(choice.options[choice.selected].value);
    }
    assert!(remembered.iter().all(Option::is_some), "{remembered:?}");
    choose_look(&folder, TWO_B, LookKind::Hair, None).expect("cleared");
    for kind in CHOSEN_LOOK_KINDS {
        let choice = look_choice(&folder, TWO_B, kind, false);
        let picked = choice.options[choice.selected].value.is_some();
        assert_eq!(picked, kind != LookKind::Hair, "{kind:?}");
    }
    assert!(look_choice(&folder, A2, LookKind::PodSkin, false).selected == 0);
}

#[test]
fn the_rule_off_disables_all_four_with_one_note() {
    let root = fresh_dir("look_rule_off");
    let (mut launcher, _) = launcher_in(&root, &AUTOMATA);
    launcher.session.link.rules = CO_OP_CAMPAIGN.rules();
    let choices = launcher.look_choices(false);
    assert_eq!(choices.len(), 4);
    assert!(choices.iter().all(|choice| !choice.usable()));
    assert!(
        choices
            .iter()
            .all(|choice| choice.selected_label() == FROM_YOUR_SAVE_LABEL)
    );
    assert_eq!(launcher.look_notes(&choices, false).len(), 1);
    assert_eq!(launcher.look_notes(&choices, true).len(), 1);
}

#[test]
fn a_character_with_no_hair_choice_gets_three_rows() {
    let root = fresh_dir("look_no_hair");
    let (mut launcher, _) = launcher_in(&root, &AUTOMATA);
    launcher.session.link.rules = FREE_ROAM.rules();
    launcher
        .config
        .game
        .set_character_id(AUTOMATA.game_id, "9s");
    let kinds: Vec<LookKind> = launcher
        .look_choices(false)
        .iter()
        .map(|choice| choice.kind)
        .collect();
    assert_eq!(
        kinds,
        [LookKind::Outfit, LookKind::Accessory, LookKind::PodSkin]
    );
}
