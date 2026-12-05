use automata_game::partner_hud::{
    HUD_REFERENCE_SCREEN_HEIGHT, Projected, TAG_HEAD_OFFSET_UNITS, project_tag,
};
use hudhook::imgui::Ui;
use kindred_hook::ping::ping_label;

use crate::hud::assets;
use crate::hud::name_tag::{ArrowAt, TagLook, draw_arrow, draw_label, read_camera, with_alpha};
use crate::hud::ping_state::{PingView, note_display_size, ping_views};
use crate::hud::{
    PING_DIAMOND_HALF_SIZE_REFERENCE_PIXELS, PING_DIAMOND_OUTLINE_REFERENCE_PIXELS,
    PING_LABEL_GAP_REFERENCE_PIXELS, TAG_TEXT_CELL_REFERENCE_PIXELS, TEXT_SHADOW_ALPHA,
};

pub(crate) fn draw_pings(ui: &Ui) {
    let [width, height] = ui.io().display_size;
    note_display_size([width, height]);
    let views = ping_views();
    if views.is_empty() {
        return;
    }
    let Some(camera) = read_camera() else {
        return;
    };
    for view in &views {
        let look = TagLook {
            scale: height / HUD_REFERENCE_SCREEN_HEIGHT,
            alpha: view.alpha,
        };
        let label = ping_label(&view.name, view.distance);
        let lifted = [
            view.point[0],
            view.point[1] + TAG_HEAD_OFFSET_UNITS * 0.5,
            view.point[2],
        ];
        match project_tag(&camera, lifted, width, height) {
            Projected::OnScreen { x, y } => draw_diamond(ui, view, &label, [x, y], &look),
            Projected::EdgeArrow {
                x,
                y,
                angle_radians,
            } => draw_arrow(
                ui,
                &label,
                ArrowAt {
                    at: [x, y],
                    angle_radians,
                    screen: [width, height],
                },
                (&look, view.colour),
            ),
            Projected::Invalid => {}
        }
    }
}

fn draw_diamond(ui: &Ui, view: &PingView, label: &str, at: [f32; 2], look: &TagLook) {
    let draw_list = ui.get_background_draw_list();
    let palette = assets::palette();
    let corners = |half: f32| {
        let half = half * look.scale;
        [
            [at[0], at[1] - half],
            [at[0] + half, at[1]],
            [at[0], at[1] + half],
            [at[0] - half, at[1]],
        ]
    };
    let fill_diamond = |half: f32, colour: [f32; 4]| {
        let [top, right, bottom, left] = corners(half);
        draw_list
            .add_triangle(top, right, bottom, colour)
            .filled(true)
            .build();
        draw_list
            .add_triangle(top, bottom, left, colour)
            .filled(true)
            .build();
    };
    fill_diamond(
        PING_DIAMOND_HALF_SIZE_REFERENCE_PIXELS + PING_DIAMOND_OUTLINE_REFERENCE_PIXELS,
        with_alpha(palette.dark, TEXT_SHADOW_ALPHA * look.alpha),
    );
    fill_diamond(
        PING_DIAMOND_HALF_SIZE_REFERENCE_PIXELS,
        with_alpha(view.colour, look.alpha),
    );
    let cell = TAG_TEXT_CELL_REFERENCE_PIXELS * look.scale;
    let text = assets::measure(ui, label, cell);
    let label_at = [
        at[0] - text.width * 0.5,
        at[1]
            + (PING_DIAMOND_HALF_SIZE_REFERENCE_PIXELS + PING_LABEL_GAP_REFERENCE_PIXELS)
                * look.scale
            - text.ink_top,
    ];
    draw_label(&draw_list, label, label_at, look);
}
