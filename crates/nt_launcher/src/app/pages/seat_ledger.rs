use automata_game::outfit_look::LookKind;
use eframe::egui::{
    Align2, Color32, Id, Label, Pos2, Rect, RichText, Stroke, Ui, UiBuilder, pos2, vec2,
};
use nt_launcher_core::{Easing, STATUS_INVERT_MS};

use crate::app::motion::{changed_since, with_clock};
use crate::app::pages::status_ink::status_ink;
use crate::app::palette::{hairline, ink, ink_muted, ink_unavailable, sand};
use crate::app::parts::{StepDirection, caps_galley, stepper_line};
use crate::app::style::{body_font, small_font};
use crate::lobby::PlayerStatus;

const LEDGER_ROW_HEIGHT_PX: f32 = 32.0;
const LEDGER_ROW_WITH_LOOKS_HEIGHT_PX: f32 = 26.0;
const LOOK_STEPPER_HEIGHT_PX: f32 = 30.0;
const LEDGER_SIDE_PADDING_PX: f32 = 14.0;
const LOOK_NOTE_HEIGHT_PX: f32 = 36.0;
const LOOK_NOTE_TOP_GAP_PX: f32 = 4.0;
const LOCAL_PING_TEXT: &str = "Local";
const NOTHING_YET_TEXT: &str = "-";
const STATUS_SALT: &str = "seat-status";
const STATUS_INVERT_PADDING_PX: eframe::egui::Vec2 = vec2(6.0, 3.0);

/// What a seat's CHARACTER line shows: who the player will be, or nothing for an open seat.
pub(super) enum CharacterCell {
    Fixed(String),
    Empty,
}

pub(super) enum PingCell {
    Local,
    Millis(u32),
    Unknown,
}

pub(super) struct LookCell {
    pub kind: LookKind,
    pub label: String,
    pub enabled: bool,
}

/// The look lines under CHARACTER: only your own card has them, the other card keeps the space free.
pub(super) enum LookRows {
    Absent,
    Gap(usize),
    Choices { cells: Vec<LookCell>, note: String },
}

/// The facts under a seat: CHARACTER, the look lines (your own card), STATUS and PING.
pub(super) struct SeatLedger {
    pub character: CharacterCell,
    pub looks: LookRows,
    pub status: Option<PlayerStatus>,
    pub ping: PingCell,
}

enum LedgerLine {
    Character,
    Look(usize),
    Status,
    Ping,
}

impl LookRows {
    fn count(&self) -> usize {
        match self {
            Self::Absent => 0,
            Self::Gap(count) => *count,
            Self::Choices { cells, .. } => cells.len(),
        }
    }
}

impl SeatLedger {
    pub fn height(&self) -> f32 {
        let looks = self.looks.count();
        let note = if looks == 0 { 0.0 } else { LOOK_NOTE_HEIGHT_PX };
        (3 + looks) as f32 * self.row_height() + note
    }

    fn row_height(&self) -> f32 {
        if self.looks.count() == 0 {
            LEDGER_ROW_HEIGHT_PX
        } else {
            LEDGER_ROW_WITH_LOOKS_HEIGHT_PX
        }
    }

    fn lines(&self) -> Vec<LedgerLine> {
        let mut lines = vec![LedgerLine::Character];
        lines.extend((0..self.looks.count()).map(LedgerLine::Look));
        lines.push(LedgerLine::Status);
        lines.push(LedgerLine::Ping);
        lines
    }
}

pub(super) fn draw_seat_ledger(
    ui: &mut Ui,
    rect: Rect,
    ledger: &SeatLedger,
    seat_number: usize,
) -> Option<(LookKind, StepDirection)> {
    let lines = ledger.lines();
    let row_height = ledger.row_height();
    let mut step = None;
    for (index, line) in lines.iter().enumerate() {
        let row = Rect::from_min_size(
            pos2(rect.left(), rect.top() + index as f32 * row_height),
            vec2(rect.width(), row_height),
        );
        let key = match (line, &ledger.looks) {
            (LedgerLine::Character, _) => "Character",
            (LedgerLine::Look(_), LookRows::Gap(_)) => continue,
            (LedgerLine::Look(at), LookRows::Choices { cells, .. }) => look_key(cells[*at].kind),
            (LedgerLine::Look(_), LookRows::Absent) => continue,
            (LedgerLine::Status, _) => "Status",
            (LedgerLine::Ping, _) => "Ping",
        };
        paint_row_frame(ui, row, index + 1 == lines.len());
        let key_galley = caps_galley(ui.painter(), key, ink_muted());
        ui.painter().galley(
            pos2(
                row.left() + LEDGER_SIDE_PADDING_PX,
                row.center().y - key_galley.size().y / 2.0,
            ),
            key_galley,
            ink_muted(),
        );
        let value_right = pos2(row.right() - LEDGER_SIDE_PADDING_PX, row.center().y);
        match line {
            LedgerLine::Character => draw_character(ui, value_right, &ledger.character),
            LedgerLine::Look(at) => {
                if let Some(direction) = draw_look_stepper(ui, row, &ledger.looks, *at) {
                    step = Some(direction);
                }
            }
            LedgerLine::Status => draw_status(ui, value_right, ledger.status, seat_number),
            LedgerLine::Ping => draw_ping(ui, value_right, &ledger.ping),
        }
    }
    if let LookRows::Choices { note, .. } = &ledger.looks
        && !note.is_empty()
    {
        let top = rect.top() + lines.len() as f32 * row_height + LOOK_NOTE_TOP_GAP_PX;
        let note_rect = Rect::from_min_max(
            pos2(rect.left() + LEDGER_SIDE_PADDING_PX, top),
            pos2(rect.right() - LEDGER_SIDE_PADDING_PX, rect.bottom()),
        );
        ui.scope_builder(UiBuilder::new().max_rect(note_rect), |ui| {
            ui.add(
                Label::new(
                    RichText::new(note.as_str())
                        .font(small_font())
                        .color(ink_muted()),
                )
                .wrap(),
            );
        });
    }
    step
}

pub(super) fn look_key(kind: LookKind) -> &'static str {
    match kind {
        LookKind::Outfit => "Outfit",
        LookKind::Accessory => "Accessory",
        LookKind::Hair => "Hair colour",
        LookKind::PodSkin => "Pod skin",
        LookKind::GunSkin => "Gun skin",
        LookKind::ClothState => "Cloth",
    }
}

fn draw_look_stepper(
    ui: &mut Ui,
    row: Rect,
    looks: &LookRows,
    at: usize,
) -> Option<(LookKind, StepDirection)> {
    let LookRows::Choices { cells, .. } = looks else {
        return None;
    };
    let cell = &cells[at];
    let slot = Rect::from_center_size(
        row.center(),
        vec2(
            row.width() - 2.0 * LEDGER_SIDE_PADDING_PX,
            LOOK_STEPPER_HEIGHT_PX,
        ),
    );
    ui.scope_builder(UiBuilder::new().max_rect(slot), |ui| {
        stepper_line(ui, "", &cell.label, cell.enabled)
    })
    .inner
    .map(|direction| (cell.kind, direction))
}

fn paint_row_frame(ui: &Ui, row: Rect, last: bool) {
    let stroke = Stroke::new(1.0, hairline());
    ui.painter().hline(row.x_range(), row.top() + 0.5, stroke);
    if last {
        ui.painter()
            .hline(row.x_range(), row.bottom() - 0.5, stroke);
    }
}

fn draw_character(ui: &Ui, right: Pos2, cell: &CharacterCell) {
    match cell {
        CharacterCell::Fixed(label) => paint_plain(ui, right, label, ink()),
        CharacterCell::Empty => paint_plain(ui, right, NOTHING_YET_TEXT, ink_unavailable()),
    }
}

fn draw_status(ui: &Ui, right: Pos2, status: Option<PlayerStatus>, seat_number: usize) {
    let Some(status) = status else {
        paint_plain(ui, right, NOTHING_YET_TEXT, ink_unavailable());
        return;
    };
    let since = changed_since(ui, Id::unique((STATUS_SALT, seat_number)), status.text());
    let flash = with_clock(ui, |clock, _| {
        clock.entrance(since, 0.0, STATUS_INVERT_MS, Easing::Linear)
    });
    if flash >= 1.0 {
        paint_caps(ui, right, status.text(), status_ink(status, false));
        return;
    }
    // A new word shows inverted for an instant, then settles.
    let ink = status_ink(status, true);
    let galley = caps_galley(ui.painter(), status.text(), ink);
    let at = Align2::RIGHT_CENTER.anchor_size(right, galley.size()).min;
    let block = Rect::from_min_size(at, galley.size()).expand2(STATUS_INVERT_PADDING_PX);
    ui.painter().rect_filled(block, 0.0, sand());
    ui.painter().galley(at, galley, ink);
}

fn draw_ping(ui: &Ui, right: Pos2, ping: &PingCell) {
    match ping {
        PingCell::Local => paint_caps(ui, right, LOCAL_PING_TEXT, ink_muted()),
        PingCell::Millis(millis) => paint_plain(ui, right, &format!("{millis} ms"), ink()),
        PingCell::Unknown => paint_plain(ui, right, NOTHING_YET_TEXT, ink_unavailable()),
    }
}

fn paint_caps(ui: &Ui, right: Pos2, text: &str, ink: Color32) {
    let galley = caps_galley(ui.painter(), text, ink);
    let at = Align2::RIGHT_CENTER.anchor_size(right, galley.size()).min;
    ui.painter().galley(at, galley, ink);
}

fn paint_plain(ui: &Ui, right: Pos2, text: &str, ink: Color32) {
    ui.painter()
        .text(right, Align2::RIGHT_CENTER, text, body_font(), ink);
}
