use automata_game::outfit_look::LookKind;
use kindred_launcher_core::plain_error::PlainError;
use nt_launcher_core::any_look_switch_offered;

use crate::app::{NierLauncher, NierLauncherExt};
use crate::lobby::lobby_picks_character_id;
use crate::outfits::{CHOSEN_LOOK_KINDS, OutfitChoice, choose_look, look_choice, outfit_slot_of};

pub const APPLIES_NEXT_START_TEXT: &str = "The game is running: this applies next start.";

pub trait OutfitMemoryExt {
    fn look_choices(&self, viewer_is_guest: bool) -> Vec<OutfitChoice>;

    fn choose_look(&mut self, slot: usize, kind: LookKind, value: Option<i32>);

    fn look_notes(&self, choices: &[OutfitChoice], viewer_is_guest: bool) -> Vec<String>;

    fn host_has_outfits_off(&self) -> bool;
}

impl OutfitMemoryExt for NierLauncher {
    fn look_choices(&self, viewer_is_guest: bool) -> Vec<OutfitChoice> {
        if !self.profile.any_look_switch || !lobby_picks_character_id(self.profile) {
            return Vec::new();
        }
        let Some(game) = self.game.as_ref() else {
            return Vec::new();
        };
        let Some(slot) = outfit_slot_of(self.own_character_id(viewer_is_guest)) else {
            return Vec::new();
        };
        let rule_off = self.host_has_outfits_off();
        CHOSEN_LOOK_KINDS
            .into_iter()
            .map(|kind| look_choice(&game.game_dir, slot, kind, rule_off))
            .filter(|choice| choice.options.len() > 1)
            .collect()
    }

    fn choose_look(&mut self, slot: usize, kind: LookKind, value: Option<i32>) {
        let Some(game) = &self.game else {
            return;
        };
        self.session.outfit_note = None;
        if let Err(error) = choose_look(&game.game_dir, slot, kind, value) {
            let plain = PlainError::from_text("change the look", &error);
            self.session.outfit_note = Some(plain.player.clone());
            self.failures.record(&mut self.log, plain);
        }
    }

    fn look_notes(&self, choices: &[OutfitChoice], viewer_is_guest: bool) -> Vec<String> {
        let block = choices
            .iter()
            .find_map(|choice| choice.block)
            .map(|block| block.text(viewer_is_guest).to_owned());
        let running = self
            .any_game_running
            .then(|| APPLIES_NEXT_START_TEXT.to_owned());
        [block, self.session.outfit_note.clone(), running]
            .into_iter()
            .flatten()
            .collect()
    }

    fn host_has_outfits_off(&self) -> bool {
        if !any_look_switch_offered(self.profile, self.session.link.rules) {
            return false;
        }
        let allowed = if self.session.link.guest {
            self.session
                .host_options_seen
                .unwrap_or_default()
                .any_look_allowed
        } else {
            self.config.game.session_options().any_look_allowed
        };
        !allowed
    }
}
