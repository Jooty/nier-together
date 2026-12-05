use std::path::{Path, PathBuf};

use kindred_launcher_core::plain_error::{PlainError, plain_error};
use nt_launcher_core::{
    HostStartGate, LauncherEvent, LauncherNet, NetState, StartGateStep, seat_bytes_of,
    seat_with_name,
};

use crate::app::FailureLog;

use crate::saves::{
    ArrivedSeat, Campaign, SlotSummary, campaign_card_of, campaign_for_host_slot,
    keep_arrived_seat_aside, read_campaign_seat, store_arrived_seat, unix_seconds_now,
};
use crate::seat_round::{HOST_MEMBER_SLOT, shown_campaign_id};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayingCampaign {
    pub host_slot: u8,
    pub campaign_id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LateJoinSeat {
    Sent,
    Empty,
    NotReadable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostStartStep {
    LaunchNow,
    Waiting,
    Stop(String),
}

/// The host's side of the seat round: the card for the picked slot, the start held until the seat
/// is with the guest, and the seats that come back during play.
pub struct HostSeatRound {
    coop_file: PathBuf,
    card_for: Option<(SlotSummary, Campaign)>,
    playing: Option<PlayingCampaign>,
    gate: Option<HostStartGate>,
    pub log: Vec<String>,
    pub failures: FailureLog,
}

impl HostSeatRound {
    pub fn new(coop_file: PathBuf) -> Self {
        Self {
            coop_file,
            card_for: None,
            playing: None,
            gate: None,
            log: Vec::new(),
            failures: FailureLog::default(),
        }
    }

    pub fn coop_file(&self) -> &Path {
        &self.coop_file
    }

    pub fn card_slot(&self) -> Option<u8> {
        self.card_for.as_ref().map(|(slot, _)| slot.index)
    }

    pub fn picked_slot_has_seat(&self, slot: u8) -> Option<bool> {
        self.card_for
            .as_ref()
            .filter(|(picked, _)| picked.index == slot)
            .map(|(_, campaign)| campaign.seat.is_some())
    }

    #[cfg(feature = "snapshots")]
    pub fn hold_card_without_seat(&mut self, slot: SlotSummary) {
        let campaign = Campaign {
            id: "00c0ffee00c0ffee".to_owned(),
            host_name: slot.name.clone(),
            host_play_seconds: slot.play_seconds,
            seat: None,
            arrived_unix_seconds: None,
            seat_checksum: None,
        };
        self.card_for = Some((slot, campaign));
    }

    pub fn playing(&self) -> Option<&PlayingCampaign> {
        self.playing.as_ref()
    }

    pub fn waiting_for_seat(&self) -> bool {
        self.gate.is_some()
    }

    /// Makes or reads the slot's campaign and sends its card to the guests.
    pub fn pick(&mut self, net: &dyn LauncherNet, slot: &SlotSummary) {
        match campaign_for_host_slot(&self.coop_file, slot) {
            Ok(Some(campaign)) => {
                net.send_campaign_card(campaign_card_of(&campaign, slot));
                self.log.push(format!(
                    "campaign {}: card sent for co-op slot {} ({})",
                    shown_campaign_id(&campaign.id),
                    slot.index,
                    if campaign.seat.is_some() {
                        "the second seat has a save"
                    } else {
                        "the second seat is empty"
                    }
                ));
                self.card_for = Some((slot.clone(), campaign));
            }
            Ok(None) => self.card_for = None,
            Err(error) => {
                let what = format!("read or make the campaign for co-op slot {}", slot.index);
                self.failures
                    .record(&mut self.log, plain_error(&what, &error));
            }
        }
    }

    /// Stores a copy of the card's host save under the guest's name as the campaign's second seat and
    /// sends the card again.
    pub fn give_seat_copy(
        &mut self,
        net: &dyn LauncherNet,
        guest_name: &str,
    ) -> Result<(), PlainError> {
        let slot_index = self
            .card_for
            .as_ref()
            .map(|(slot, _)| slot.index)
            .ok_or_else(|| PlainError::plain("no campaign is picked"))?;
        let file = std::fs::read(&self.coop_file)
            .map_err(|error| plain_error("read the co-op save file", &error))?;
        let host_seat = seat_bytes_of(&file, slot_index).map_err(|error| PlainError {
            player: "The host's save failed its checks, so it was not copied.".to_owned(),
            detail: format!("the host's save failed its checks ({error:?})"),
        })?;
        self.give_seat_copy_of(net, &host_seat, guest_name)
            .map(|_| ())
    }

    /// Stores `host_seat`, already read whole and checked, under the guest's name as the campaign's
    /// second seat, sends the card again and returns the stored seat.
    pub fn give_seat_copy_of(
        &mut self,
        net: &dyn LauncherNet,
        host_seat: &[u8],
        guest_name: &str,
    ) -> Result<Vec<u8>, PlainError> {
        let (slot, campaign) = self
            .card_for
            .clone()
            .ok_or_else(|| PlainError::plain("no campaign is picked"))?;
        let renamed = seat_with_name(host_seat, guest_name).ok_or_else(|| {
            PlainError::plain("the host's save could not be given the guest's name")
        })?;
        match store_arrived_seat(
            &self.coop_file,
            slot.index,
            &campaign.id,
            &renamed,
            unix_seconds_now(),
        ) {
            Ok(ArrivedSeat::Stored { .. }) => {}
            Ok(ArrivedSeat::KeptAside { reason, .. }) => return Err(PlainError::plain(reason)),
            Err(error) => return Err(plain_error("store the guest's copy of the save", &error)),
        }
        self.log.push(format!(
            "campaign {}: gave the second seat a copy of the host's save as {}",
            shown_campaign_id(&campaign.id),
            guest_name.trim()
        ));
        self.pick(net, &slot);
        Ok(renamed)
    }

    /// Start pressed with nobody else in the lobby: the campaign of `slot` is the one being played.
    pub fn begin_alone(&mut self, net: &dyn LauncherNet, slot: &SlotSummary) {
        self.gate = None;
        self.pick(net, slot);
        self.playing = self
            .card_for
            .as_ref()
            .filter(|(picked, _)| picked.index == slot.index)
            .map(|(_, campaign)| PlayingCampaign {
                host_slot: slot.index,
                campaign_id: campaign.id.clone(),
            });
    }

    /// Someone joined while the campaign of `slot` is being played: its card goes to everyone and
    /// the second seat's stored save, when there is one, to the newcomer. The host's own save file
    /// is never touched.
    pub fn late_join(
        &mut self,
        net: &dyn LauncherNet,
        joiner: u8,
        slot: &SlotSummary,
    ) -> LateJoinSeat {
        self.pick(net, slot);
        let Some((_, campaign)) = self
            .card_for
            .clone()
            .filter(|(picked, _)| picked.index == slot.index)
        else {
            self.log.push(
                "a player joined, but the campaign being played could not be read or made; no save was sent"
                    .to_owned(),
            );
            return LateJoinSeat::NotReadable;
        };
        let id = shown_campaign_id(&campaign.id).to_owned();
        self.playing = Some(PlayingCampaign {
            host_slot: slot.index,
            campaign_id: campaign.id,
        });
        match read_campaign_seat(&self.coop_file, slot.index) {
            Ok(None) => {
                self.log.push(format!(
                    "campaign {id}: a player joined and the second seat is empty"
                ));
                LateJoinSeat::Empty
            }
            Ok(Some(seat)) => match net.send_seat(joiner, seat) {
                Some(transfer) => {
                    self.log.push(format!(
                        "campaign {id}: a player joined, sending the second seat's save (transfer {transfer})"
                    ));
                    LateJoinSeat::Sent
                }
                None => {
                    self.log.push(format!(
                        "campaign {id}: a player joined but the network is not running, so no save was sent"
                    ));
                    LateJoinSeat::NotReadable
                }
            },
            Err(error) => {
                self.log.push(format!(
                    "campaign {id}: a player joined; the second seat's stored save failed its checks and was not sent."
                ));
                self.failures
                    .record_detail(&self.log, format!("second seat check: {error}"));
                LateJoinSeat::NotReadable
            }
        }
    }

    /// Start pressed: the campaign of `slot` is the one played until the next start, and its seat
    /// goes to the guest first when there is one.
    pub fn begin_start(
        &mut self,
        net: &dyn LauncherNet,
        guest_slot: u8,
        slot: &SlotSummary,
        now_seconds: f64,
    ) -> HostStartStep {
        self.gate = None;
        self.pick(net, slot);
        let Some((_, campaign)) = self
            .card_for
            .clone()
            .filter(|(picked, _)| picked.index == slot.index)
        else {
            self.playing = None;
            return HostStartStep::Stop(
                "The campaign for this save could not be read or made; see the log. The game was not started."
                    .to_owned(),
            );
        };
        self.playing = Some(PlayingCampaign {
            host_slot: slot.index,
            campaign_id: campaign.id.clone(),
        });
        match read_campaign_seat(&self.coop_file, slot.index) {
            Ok(None) => {
                self.log.push(format!(
                    "campaign {}: the second seat is empty, starting without sending a save",
                    shown_campaign_id(&campaign.id)
                ));
                HostStartStep::LaunchNow
            }
            Ok(Some(_)) if !matches!(net.status().state, NetState::Connected { .. }) => {
                HostStartStep::Stop(
                    "The guest is not connected, so their save cannot be sent. The game was not started."
                        .to_owned(),
                )
            }
            Ok(Some(seat)) => match net.send_seat(guest_slot, seat) {
                Some(transfer) => {
                    self.log.push(format!(
                        "campaign {}: sending the second seat's save (transfer {transfer}), the game starts once it arrived",
                        shown_campaign_id(&campaign.id)
                    ));
                    self.gate = Some(HostStartGate::new(guest_slot, transfer, now_seconds));
                    HostStartStep::Waiting
                }
                None => HostStartStep::Stop(
                    "The guest's save could not be sent: the network is not running. The game was not started."
                        .to_owned(),
                ),
            },
            Err(error) => {
                self.failures
                    .record_detail(&self.log, format!("guest's stored save check: {error}"));
                HostStartStep::Stop(
                    "The guest's save stored for this campaign failed its checks. It was kept and not sent. The game was not started."
                        .to_owned(),
                )
            }
        }
    }

    pub fn on_event(
        &mut self,
        net: &dyn LauncherNet,
        event: &LauncherEvent,
    ) -> Option<StartGateStep> {
        let step = self.gate.map(|gate| gate.on_event(event));
        if step
            .as_ref()
            .is_some_and(|step| *step != StartGateStep::Wait)
        {
            self.gate = None;
        }
        match event {
            LauncherEvent::SeatReceived { slot, seat, .. } if *slot != HOST_MEMBER_SLOT => {
                self.on_arrived(net, *slot, seat);
            }
            LauncherEvent::Failed { .. } | LauncherEvent::Stopped => {
                self.playing = None;
                self.card_for = None;
            }
            _ => {}
        }
        step.filter(|step| *step != StartGateStep::Wait)
    }

    pub fn tick(&mut self, now_seconds: f64) -> Option<StartGateStep> {
        let step = self.gate?.on_tick(now_seconds);
        if step == StartGateStep::Wait {
            return None;
        }
        self.gate = None;
        Some(step)
    }

    fn on_arrived(&mut self, net: &dyn LauncherNet, from: u8, seat: &[u8]) {
        let now = unix_seconds_now();
        let Some(playing) = self.playing.clone() else {
            let kept = keep_arrived_seat_aside(&self.coop_file, "unclaimed", seat, now);
            self.log.push(match kept {
                Ok(path) => format!(
                    "a save arrived from member {from} while no campaign is being played; it was kept at {}",
                    path.display()
                ),
                Err(error) => {
                    self.failures
                        .record_detail(&self.log, format!("keeping an unclaimed save: {error}"));
                    format!(
                        "a save arrived from member {from} while no campaign is being played and could not be kept. The launcher log has the details."
                    )
                }
            });
            return;
        };
        let id = shown_campaign_id(&playing.campaign_id).to_owned();
        match store_arrived_seat(
            &self.coop_file,
            playing.host_slot,
            &playing.campaign_id,
            seat,
            now,
        ) {
            Ok(ArrivedSeat::Stored {
                unreadable_set_aside,
            }) => {
                self.log.push(format!(
                    "campaign {id}: the second seat's save came back and is stored"
                ));
                if let Some(path) = unreadable_set_aside {
                    self.log.push(format!(
                        "campaign {id}: the seat stored before failed its checks and was kept at {}",
                        path.display()
                    ));
                }
                if let Some((slot, _)) = self.card_for.clone()
                    && slot.index == playing.host_slot
                {
                    self.pick(net, &slot);
                }
            }
            Ok(ArrivedSeat::KeptAside { path, reason }) => self.log.push(format!(
                "campaign {id}: kept both copies, the save that came back was not stored ({reason}); it is at {}",
                path.display()
            )),
            Err(error) => {
                self.failures
                    .record_detail(&self.log, format!("refused a returned save: {error}"));
                self.log.push(format!(
                    "campaign {id}: refused a save that came back; the stored seat is unchanged. The launcher log has the details."
                ));
            }
        }
    }
}
