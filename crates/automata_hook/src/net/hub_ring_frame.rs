use std::sync::Mutex;

use automata_game::hub_ring::HubRing;
use automata_game::partner::BodySnapshot;
use automata_proto::PlayerState;

static LOCAL_HUB_RING: Mutex<Option<HubRing>> = Mutex::new(None);

/// This copy's hub ring as the game thread read it last; none outside the hub.
pub fn set_local_hub_ring(ring: Option<HubRing>) {
    if let Ok(mut held) = LOCAL_HUB_RING.lock() {
        *held = ring;
    }
}

/// The hero's place and facings as the wire carries them: in the hub, as if this copy's ring
/// had no turn. The snapshot kept here stays in this copy's world for the overlay and pings.
pub fn unturned_by_the_local_ring(snapshot: &BodySnapshot) -> BodySnapshot {
    let ring = LOCAL_HUB_RING.lock().ok().and_then(|held| *held);
    let Some(ring) = ring else {
        return *snapshot;
    };
    BodySnapshot {
        position: ring.unturned_position(snapshot.position),
        body_facing: ring.unturned_facing(snapshot.body_facing),
        world_facing: ring.unturned_facing(snapshot.world_facing),
        ..*snapshot
    }
}

/// A partner's place and facings in this copy's world: the sender put them on the wire as if
/// its ring had no turn, so this copy's ring turns them.
pub fn turned_by_the_local_ring(state: PlayerState, ring: Option<HubRing>) -> PlayerState {
    let Some(ring) = ring else {
        return state;
    };
    PlayerState {
        position: ring.turned_position(state.position),
        body_facing: ring.turned_facing(state.body_facing),
        world_facing: ring.turned_facing(state.world_facing),
        ..state
    }
}
