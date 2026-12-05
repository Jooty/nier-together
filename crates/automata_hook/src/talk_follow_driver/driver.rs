use std::panic;
use std::sync::{Mutex, OnceLock};

use automata_game::build::variant_of_image_size;
use automata_game::guest_watches::WatchRole;
use automata_game::talk_follow::{
    TalkFrame, TalkRole, TalkState, talk_hook_on_line, talk_presses_setting_line,
};
use automata_game::travel::JumpRole;
use automata_proto::Message;
use kindred_hook::build_gate::VerifiedBuild;
use kindred_hook::diagnostics::log_line;
use kindred_hook::net::net_clock_ms;

use crate::game_calls::GameCalls;
use crate::game_hooks::{
    install_talk_press_hook, set_talk_press_injected, take_talk_advance_seen, talk_mode_word,
};
use crate::guest_watches_driver::watch_role_now;
use crate::net::handle;
use crate::start_driver::link_reading;
use crate::start_setting::GameSettings;

static CONTEXT: OnceLock<TalkContext> = OnceLock::new();

struct TalkContext {
    calls: GameCalls,
    presses_follow_the_host: bool,
    state: Mutex<TalkState>,
}

pub fn install(build: VerifiedBuild, settings: &GameSettings) {
    let Some(variant) = variant_of_image_size(build.size_of_image()) else {
        return;
    };
    let calls = GameCalls::new(build, variant);
    if !install_talk_press_hook(&calls) {
        return;
    }
    let _ = CONTEXT.set(TalkContext {
        calls,
        presses_follow_the_host: settings.talk_presses_follow_the_host,
        state: Mutex::new(TalkState::default()),
    });
    log_line(&talk_hook_on_line());
    log_line(&talk_presses_setting_line(
        settings.talk_presses_follow_the_host,
    ));
}

pub fn tick() {
    let told = hear_the_host();
    let Some(context) = CONTEXT.get() else {
        return;
    };
    let _ = panic::catch_unwind(|| context.step(&told));
}

impl TalkContext {
    fn step(&self, told: &[u32]) {
        let advance_seen = take_talk_advance_seen();
        let link = link_reading();
        let role = match link.role {
            JumpRole::Host if link.partner_present => TalkRole::HostWithPartner,
            JumpRole::Guest => TalkRole::Guest,
            JumpRole::Host | JumpRole::Solo => TalkRole::Other,
        };
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        let result = state.frame(TalkFrame {
            role,
            now_ms: net_clock_ms(),
            advance_seen,
            told,
            watching: watch_role_now() == WatchRole::Watches,
            mode_word: talk_mode_word(&self.calls),
        });
        set_talk_press_injected(self.presses_follow_the_host && result.press_next_frame);
        for line in &result.logs {
            log_line(line);
        }
        if let (Some(count), Some(net)) = (result.tell_advance, handle()) {
            net.send_relayed(Message::TalkAdvance { count });
        }
    }
}

fn hear_the_host() -> Vec<u32> {
    let Some(net) = handle() else {
        return Vec::new();
    };
    net.take_relayed_from(|message| matches!(message, Message::TalkAdvance { .. }))
        .into_iter()
        .filter_map(|(_, message)| match message {
            Message::TalkAdvance { count } => Some(count),
            _ => None,
        })
        .collect()
}
