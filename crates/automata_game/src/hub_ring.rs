use core::f32::consts::{FRAC_PI_2, PI, TAU};

pub const SCROLL_MOVE_MANAGER_UPDATE_FUNCTION_START: [u8; 9] =
    [0x40, 0x55, 0x57, 0x41, 0x56, 0x48, 0x8D, 0xAC, 0x24];
pub const SCROLL_MOVE_MANAGER_UPDATE_VFTABLE_OFFSET: u32 = 0x10;
pub const SCROLL_MOVED_HANDLES_POINTER_OFFSET: u64 = 0x20;
pub const SCROLL_MOVED_HANDLE_COUNT_OFFSET: u64 = 0x28;
pub const SCROLL_MOVED_HANDLES_READ_AT_MOST: u64 = 16;
pub const SCROLL_MOVED_HANDLE_LEN: u64 = 4;
pub const ENTITY_OBJECT_POINTER_OFFSET: u64 = 0x60;
pub const OBJECT_MATRIX_OFFSET: u64 = 0x10;
pub const OBJECT_EULER_OFFSET: u64 = 0x90;
pub const RING_AXIS_SHORTEST_LEN: f32 = 1.0e-3;
pub const RING_AXIS_SKEW_TOLERANCE: f32 = 0.01;
pub const RING_PIVOT_MATCH_TOLERANCE: f32 = 0.05;
pub const HUB_RING_TURN_WORTH_A_LINE_RADIANS: f32 = 0.05;
pub const HUB_RING_TURN_LINE_INTERVAL_MS: u64 = 2_000;

/// The turn of the hub's ring, from the first object the game's scroll move manager turns.
///
/// The hub's corridors are a ring the game turns under the hero as the hero walks, carrying the
/// hero along, so the same world point is another corridor spot on each copy. Positions go on
/// the wire "unturned" (as if the ring had no turn) and are turned again by the receiving copy's
/// ring. The matrix places the ring, so positions need no guess about the axis or the sign of
/// the turn. Facings move by the ring's own euler yaw, the same euler the bodies' facings use.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HubRing {
    pub handle: u32,
    pub pivot: [f32; 3],
    pub euler: [f32; 3],
    axes: [[f32; 3]; 3],
}

impl HubRing {
    /// The ring of an object, from its matrix (row vectors: three axes, then the translation),
    /// its position and its euler turn. None when the matrix is not a turn about the position,
    /// so a misread never moves the partner.
    pub fn from_object(
        handle: u32,
        matrix: [f32; 16],
        position: [f32; 3],
        euler: [f32; 3],
    ) -> Option<Self> {
        if matrix
            .iter()
            .chain(&position)
            .chain(&euler)
            .any(|value| !value.is_finite())
        {
            return None;
        }
        let row = |index: usize| {
            [
                matrix[index * 4],
                matrix[index * 4 + 1],
                matrix[index * 4 + 2],
            ]
        };
        let rows = [row(0), row(1), row(2)];
        let lens = rows.map(|axis| dot(axis, axis).sqrt());
        if lens.iter().any(|len| *len < RING_AXIS_SHORTEST_LEN) {
            return None;
        }
        let scale = lens[0];
        let even_scale = lens
            .iter()
            .all(|len| (len - scale).abs() <= RING_AXIS_SKEW_TOLERANCE * scale);
        let square = [(0_usize, 1_usize), (0, 2), (1, 2)].iter().all(|&(a, b)| {
            dot(rows[a], rows[b]).abs() <= RING_AXIS_SKEW_TOLERANCE * lens[a] * lens[b]
        });
        let turns_about_its_position =
            row(3).iter().zip(&position).all(|(translation, position)| {
                (translation - position).abs() <= RING_PIVOT_MATCH_TOLERANCE
            });
        if !even_scale || !square || !turns_about_its_position {
            return None;
        }
        Some(Self {
            handle,
            pivot: position,
            euler,
            axes: core::array::from_fn(|index| rows[index].map(|value| value / lens[index])),
        })
    }

    /// Where a world point of this copy would be if the ring had no turn.
    pub fn unturned_position(&self, world: [f32; 3]) -> [f32; 3] {
        let offset = minus(world, self.pivot);
        let local = self.axes.map(|axis| dot(offset, axis));
        plus(self.pivot, local)
    }

    /// Where an unturned point is in this copy's world, with the ring's turn now.
    pub fn turned_position(&self, unturned: [f32; 3]) -> [f32; 3] {
        let local = minus(unturned, self.pivot);
        let mut world = self.pivot;
        for (component, axis) in local.iter().zip(self.axes) {
            world = plus(world, axis.map(|value| value * component));
        }
        world
    }

    pub fn unturned_facing(&self, facing: f32) -> f32 {
        wrapped(facing - self.yaw())
    }

    pub fn turned_facing(&self, unturned: f32) -> f32 {
        wrapped(unturned + self.yaw())
    }

    /// The turn about the up axis. An euler whose middle angle is an arcsine cannot pass a
    /// quarter turn; past it the same turn reads as half turns about the other two axes and
    /// the mirrored middle angle, which is undone here.
    pub fn yaw(&self) -> f32 {
        let [x, y, z] = self.euler;
        if x.abs() > FRAC_PI_2 && z.abs() > FRAC_PI_2 {
            wrapped(PI - y)
        } else {
            y
        }
    }
}

/// Lines for the log when this copy's hub ring appears, turns and goes, so both copies' logs
/// show both rings' turns.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HubRingWatch {
    logged: Option<LoggedRing>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct LoggedRing {
    handle: u32,
    yaw: f32,
    at_ms: u64,
}

impl HubRingWatch {
    pub const fn new() -> Self {
        Self { logged: None }
    }

    pub fn observe(&mut self, now_ms: u64, ring: Option<&HubRing>) -> Option<String> {
        let Some(ring) = ring else {
            return self.logged.take().map(|gone| {
                format!(
                    "hub ring: the ring {:#X} is gone; partner positions are plain world positions again",
                    gone.handle
                )
            });
        };
        let yaw = ring.yaw();
        let line = match self.logged {
            Some(logged) if logged.handle == ring.handle => {
                let turned = wrapped(yaw - logged.yaw).abs() >= HUB_RING_TURN_WORTH_A_LINE_RADIANS;
                let quiet_long_enough =
                    now_ms.saturating_sub(logged.at_ms) >= HUB_RING_TURN_LINE_INTERVAL_MS;
                if !(turned && quiet_long_enough) {
                    return None;
                }
                format!(
                    "hub ring: the ring {:#X} turned to yaw {yaw:.3} (euler {:.3}, {:.3}, {:.3})",
                    ring.handle, ring.euler[0], ring.euler[1], ring.euler[2]
                )
            }
            _ => format!(
                "hub ring: the ring {:#X} is seen at {:.2}, {:.2}, {:.2} with yaw {yaw:.3} (euler {:.3}, {:.3}, {:.3}); partner positions are sent unturned and placed by this ring's turn",
                ring.handle,
                ring.pivot[0],
                ring.pivot[1],
                ring.pivot[2],
                ring.euler[0],
                ring.euler[1],
                ring.euler[2]
            ),
        };
        self.logged = Some(LoggedRing {
            handle: ring.handle,
            yaw,
            at_ms: now_ms,
        });
        Some(line)
    }
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn minus(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn plus(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn wrapped(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}
