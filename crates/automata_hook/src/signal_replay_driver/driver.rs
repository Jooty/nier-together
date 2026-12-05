use std::panic;
use std::sync::{Mutex, OnceLock};

use automata_game::load_gate::StoryPlace;
use automata_game::signal_replay::{
    MOST_SIGNALS_TOLD_PER_TICK, ObservedPost, SignalPost, SignalRelay, signal_replay_off_line,
    signal_replay_on_line, signal_replayed_line, signal_sender_unknown_line, signal_told_line,
    signal_watched_line,
};
use automata_game::story_steps::{StepClassLookup, StoryStepsMode};
use automata_game::travel::JumpRole;
use automata_proto::Message;
use kindred_hook::diagnostics::log_line;

use crate::game_calls::GameCalls;
use crate::game_hooks::{
    install_signal_post_hook, run_as_a_signal_replay, set_signal_posts_recorded,
    story_gate_is_armed, take_observed_posts,
};
use crate::net::{handle, local_story_place};
use crate::start_driver::link_reading;

static CONTEXT: OnceLock<SignalContext> = OnceLock::new();

#[derive(Debug)]
struct SignalContext {
    calls: GameCalls,
    lookup: StepClassLookup,
    mode: StoryStepsMode,
    state: Mutex<SignalState>,
}

#[derive(Debug, Default)]
struct SignalState {
    relay: SignalRelay,
    place: StoryPlace,
}

/// Hooks the action-state post; the story-step hooks must be installed first, because the
/// echoes of their state changes are told apart by them.
pub fn install(calls: GameCalls, lookup: StepClassLookup, mode: StoryStepsMode) {
    if !mode.installs_hooks() {
        log_line(&signal_replay_off_line());
        return;
    }
    if !install_signal_post_hook(&calls) {
        return;
    }
    let _ = CONTEXT.set(SignalContext {
        calls,
        lookup,
        mode,
        state: Mutex::new(SignalState::default()),
    });
    log_line(&signal_replay_on_line(mode));
}

pub fn tick() {
    let told = hear_the_host();
    let Some(context) = CONTEXT.get() else {
        return;
    };
    let _ = panic::catch_unwind(|| context.step(&told));
}

impl SignalContext {
    fn step(&self, told: &[SignalPost]) {
        let link = link_reading();
        let armed = story_gate_is_armed() && link.partner_present;
        set_signal_posts_recorded(armed);
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        let place = local_story_place();
        if !armed || place != state.place {
            state.relay.forget_every_sender();
            state.place = place;
        }
        if !armed {
            return;
        }
        let posts = take_observed_posts();
        match link.role {
            JumpRole::Host => self.tell_the_guest(&mut state.relay, &posts),
            JumpRole::Guest => self.replay_the_hosts(&mut state.relay, &posts, told),
            JumpRole::Solo => {}
        }
    }

    fn tell_the_guest(&self, relay: &mut SignalRelay, posts: &[ObservedPost]) {
        let mut told = 0;
        for post in posts.iter().filter(|post| !post.in_a_state_change) {
            let sort = self.calls.story_action_sort_of(post.sender(), &self.lookup);
            if relay.is_new_for_the_log(post.sender(), post.hash) {
                log_line(&signal_watched_line(post, sort.map(|sort| sort.label())));
            }
            if !self.mode.holds_and_applies()
                || told >= MOST_SIGNALS_TOLD_PER_TICK
                || !post.is_told_by_the_host(sort.is_some_and(|sort| sort.is_mirrored()))
            {
                continue;
            }
            let signal = post.as_signal();
            if let Some(net) = handle() {
                net.send_relayed(Message::SignalPost(signal));
                told += 1;
                log_line(&signal_told_line(&signal));
            }
        }
    }

    fn replay_the_hosts(
        &self,
        relay: &mut SignalRelay,
        posts: &[ObservedPost],
        told: &[SignalPost],
    ) {
        for post in posts {
            relay.learn(post);
        }
        if !self.mode.holds_and_applies() {
            return;
        }
        for signal in told {
            let loaded = self
                .calls
                .look_at_story_action(signal.sender)
                .state
                .is_some();
            if !loaded {
                relay.forget_sender(signal.sender);
            }
            match relay.replay_of(signal).filter(|_| loaded) {
                Some(replay) => {
                    run_as_a_signal_replay(|| self.calls.post_action_state(&replay));
                    log_line(&signal_replayed_line(signal, &replay));
                }
                None => log_line(&signal_sender_unknown_line(signal, loaded)),
            }
        }
    }
}

fn hear_the_host() -> Vec<SignalPost> {
    let Some(net) = handle() else {
        return Vec::new();
    };
    net.take_relayed_from(|message| matches!(message, Message::SignalPost(_)))
        .into_iter()
        .filter_map(|(_, message)| match message {
            Message::SignalPost(signal) => Some(signal),
            _ => None,
        })
        .collect()
}
