use crate::scene_follow::{
    SCENE_FOLLOW_AFTER_DIALOG_CLOSE_MS, SCENE_FOLLOW_ALREADY_ENTERED_MS, SCENE_FOLLOW_GIVE_UP_MS,
    SCENE_FOLLOW_GRACE_MS, SCENE_FOLLOW_LOOKBACK_MS,
};
use crate::ui_scenes::PAUSE_MENU_CLOSE_MAX_REQUESTS_PER_SCENE_START;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowStep {
    Idle,
    Wait,
    Followed {
        waited_ms: u64,
    },
    CloseDialog {
        waited_ms: u64,
    },
    ClosePauseMenu {
        waited_ms: u64,
    },
    Inject {
        waited_ms: u64,
        callbacks: Vec<String>,
    },
    Restart {
        waited_ms: u64,
        callbacks: Vec<String>,
    },
    StartLoadedCut {
        waited_ms: u64,
        start: String,
    },
    GaveUp {
        waited_ms: u64,
    },
    HostSceneEnded {
        waited_ms: u64,
    },
}

#[derive(Debug, Clone, Default)]
pub struct SceneFollowWatch {
    pending: Option<Pending>,
    last_entry_ms: Option<u64>,
    was_in_scene: bool,
    host_in_scene: bool,
    host_was_in_scene: bool,
    unplayed_start_ms: Option<u64>,
    cut_loaded_here: bool,
}

#[derive(Debug, Clone)]
struct Pending {
    cut_scene: Option<CutScene>,
    callbacks: Vec<String>,
    received_ms: u64,
    dialog_closed_ms: Option<u64>,
    pause_menu_close_requests: u8,
    injected: bool,
    cut_load_queued: bool,
    host_seen_in_scene: bool,
}

#[derive(Debug, Clone)]
struct CutScene {
    event: String,
    start: String,
}

impl SceneFollowWatch {
    pub const fn new() -> Self {
        Self {
            pending: None,
            last_entry_ms: None,
            was_in_scene: false,
            host_in_scene: false,
            host_was_in_scene: false,
            unplayed_start_ms: None,
            cut_loaded_here: false,
        }
    }

    pub fn set_host_in_scene(&mut self, host_in_scene: bool) {
        self.host_in_scene = host_in_scene;
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    pub fn receive(&mut self, callbacks: Vec<String>, now_ms: u64) {
        self.pending = Some(Pending {
            cut_scene: None,
            callbacks,
            received_ms: now_ms,
            dialog_closed_ms: None,
            pause_menu_close_requests: 0,
            injected: false,
            cut_load_queued: false,
            host_seen_in_scene: false,
        });
    }

    pub fn note_cut_scene(&mut self, event: String, start: String) {
        let Some(pending) = self.pending.as_mut() else {
            return;
        };
        pending.cut_scene = Some(CutScene { event, start });
    }

    pub fn pending_cut_event(&self) -> Option<&str> {
        let pending = self.pending.as_ref()?;
        pending
            .cut_scene
            .as_ref()
            .map(|cut_scene| cut_scene.event.as_str())
    }

    pub fn set_cut_loaded_here(&mut self, cut_loaded_here: bool) {
        self.cut_loaded_here = cut_loaded_here;
    }

    pub fn note_cut_load_queued(&mut self) {
        if let Some(pending) = self.pending.as_mut() {
            pending.cut_load_queued = true;
        }
    }

    pub fn note_start_ended_unplayed(&mut self, now_ms: u64) {
        self.unplayed_start_ms = Some(now_ms);
    }

    pub fn step(
        &mut self,
        local_in_scene: bool,
        dialog_open: bool,
        pause_menu_open: bool,
        in_host_led_stretch: bool,
        now_ms: u64,
    ) -> FollowStep {
        if local_in_scene && !self.was_in_scene {
            self.last_entry_ms = Some(now_ms);
        }
        self.was_in_scene = local_in_scene;
        let host_left = self.host_was_in_scene && !self.host_in_scene;
        self.host_was_in_scene = self.host_in_scene;
        let Some(pending) = self.pending.as_mut() else {
            return FollowStep::Idle;
        };
        let waited_ms = now_ms.saturating_sub(pending.received_ms);
        pending.host_seen_in_scene |= self.host_in_scene;
        let entered_just_before = self.last_entry_ms.is_some_and(|entered| {
            entered + SCENE_FOLLOW_ALREADY_ENTERED_MS >= pending.received_ms
        });
        if entered_just_before || (local_in_scene && waited_ms > 0) {
            self.pending = None;
            return FollowStep::Followed { waited_ms };
        }
        if host_left && pending.host_seen_in_scene && !pending.injected && !local_in_scene {
            self.pending = None;
            return FollowStep::HostSceneEnded { waited_ms };
        }
        if waited_ms >= SCENE_FOLLOW_GIVE_UP_MS {
            self.pending = None;
            return FollowStep::GaveUp { waited_ms };
        }
        let last_close_settled = pending.dialog_closed_ms.is_none_or(|closed| {
            now_ms.saturating_sub(closed) >= SCENE_FOLLOW_AFTER_DIALOG_CLOSE_MS
        });
        let close_cap_applies = !self.host_in_scene;
        if pause_menu_open
            && (pending.pause_menu_close_requests < PAUSE_MENU_CLOSE_MAX_REQUESTS_PER_SCENE_START
                || !close_cap_applies)
            && (!pending.injected || !close_cap_applies)
            && last_close_settled
        {
            pending.pause_menu_close_requests += 1;
            pending.dialog_closed_ms = Some(now_ms);
            return FollowStep::ClosePauseMenu { waited_ms };
        }
        let start_ended_unplayed = self
            .unplayed_start_ms
            .is_some_and(|ended| ended + SCENE_FOLLOW_LOOKBACK_MS >= pending.received_ms);
        if !pending.injected
            && pending.cut_load_queued
            && start_ended_unplayed
            && !pending.callbacks.is_empty()
        {
            pending.injected = true;
            self.unplayed_start_ms = None;
            return FollowStep::Restart {
                waited_ms,
                callbacks: pending.callbacks.clone(),
            };
        }
        if pending.injected {
            return FollowStep::Wait;
        }
        if waited_ms < SCENE_FOLLOW_GRACE_MS
            && !(in_host_led_stretch && !pending.callbacks.is_empty())
            && pending.pause_menu_close_requests == 0
        {
            return FollowStep::Wait;
        }
        if dialog_open && pending.dialog_closed_ms.is_none() {
            pending.dialog_closed_ms = Some(now_ms);
            return FollowStep::CloseDialog { waited_ms };
        }
        let closing_settled = pending.dialog_closed_ms.is_none_or(|closed| {
            now_ms.saturating_sub(closed) >= SCENE_FOLLOW_AFTER_DIALOG_CLOSE_MS
        });
        if !closing_settled {
            return FollowStep::Wait;
        }
        if pending.callbacks.is_empty() {
            let Some(cut_scene) = pending.cut_scene.as_ref() else {
                return FollowStep::Wait;
            };
            if !self.cut_loaded_here {
                return FollowStep::Wait;
            }
            let start = cut_scene.start.clone();
            pending.injected = true;
            return FollowStep::StartLoadedCut { waited_ms, start };
        }
        pending.injected = true;
        FollowStep::Inject {
            waited_ms,
            callbacks: pending.callbacks.clone(),
        }
    }
}
