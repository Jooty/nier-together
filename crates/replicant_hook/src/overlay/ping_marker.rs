use hudhook::imgui::Ui;
use kindred_hook::ping::ping_label;
use replicant_game::Replicant;
use replicant_game::marker::{
    HEAD_OFFSET_UNITS, Projected, ProjectionMethod, project, read_camera_state,
};

use crate::memory::InProcessMemory;
use crate::overlay::hud_assets;
use crate::pings::{PingView, note_display_size, ping_views};
use crate::render_camera::frame_for_marker;

const SHADOW_COLOR: [f32; 4] = [0.0, 0.0, 0.0, 0.85];
const DIAMOND_HALF_SIZE_PIXELS: f32 = 12.0;
const DIAMOND_OUTLINE_PIXELS: f32 = 2.5;
const LABEL_GAP_PIXELS: f32 = 8.0;
const LABEL_TEXT_SIZE_PIXELS: f32 = 20.0;
const SHADOW_OFFSET_PIXELS: f32 = 1.0;
const ARROW_HALF_LENGTH_PIXELS: f32 = 16.0;
const ARROW_HALF_WIDTH_PIXELS: f32 = 11.0;
const ARROW_LABEL_GAP_PIXELS: f32 = 22.0;
const MARKER_LIFT_FRACTION_OF_HEAD: f32 = 0.5;

pub(super) fn draw_pings(ui: &Ui, game: Option<&Replicant<InProcessMemory>>) {
    let [width, height] = ui.io().display_size;
    note_display_size([width, height]);
    let views = ping_views();
    let Some(game) = game else {
        return;
    };
    if views.is_empty() {
        return;
    }
    let camera = frame_for_marker()
        .map(|(frame, _)| frame.camera)
        .or_else(|| read_camera_state(game.memory()).ok().flatten());
    let Some(camera) = camera else {
        return;
    };
    for view in &views {
        let lifted = [
            view.point[0],
            view.point[1] + HEAD_OFFSET_UNITS * MARKER_LIFT_FRACTION_OF_HEAD,
            view.point[2],
        ];
        let projected = project(
            &camera,
            ProjectionMethod::ViewProjection,
            lifted,
            width,
            height,
        );
        let label = ping_label(&view.name, view.distance);
        match projected {
            Projected::OnScreen { x, y } => draw_diamond(ui, view, &label, [x, y]),
            Projected::EdgeArrow {
                x,
                y,
                angle_radians,
            } => draw_edge_arrow(ui, view, &label, [x, y], angle_radians, [width, height]),
            Projected::Invalid => {}
        }
    }
}

fn draw_diamond(ui: &Ui, view: &PingView, label: &str, at: [f32; 2]) {
    let draw_list = ui.get_background_draw_list();
    let fill_diamond = |half: f32, colour: [f32; 4]| {
        let top = [at[0], at[1] - half];
        let right = [at[0] + half, at[1]];
        let bottom = [at[0], at[1] + half];
        let left = [at[0] - half, at[1]];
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
        DIAMOND_HALF_SIZE_PIXELS + DIAMOND_OUTLINE_PIXELS,
        faded(SHADOW_COLOR, view.alpha),
    );
    fill_diamond(DIAMOND_HALF_SIZE_PIXELS, coloured(view));
    let size = hud_assets::text_size(ui, label, LABEL_TEXT_SIZE_PIXELS);
    draw_label(
        ui,
        view,
        label,
        [
            at[0] - size[0] * 0.5,
            at[1] + DIAMOND_HALF_SIZE_PIXELS + LABEL_GAP_PIXELS,
        ],
    );
}

fn draw_edge_arrow(
    ui: &Ui,
    view: &PingView,
    label: &str,
    at: [f32; 2],
    angle_radians: f32,
    screen: [f32; 2],
) {
    let (sin, cos) = angle_radians.sin_cos();
    // screen y points down, so the arrow's up-pointing angle is mirrored in y
    let forward = [cos, -sin];
    let side = [sin, cos];
    let point = |along: f32, across: f32| {
        [
            at[0] + forward[0] * along + side[0] * across,
            at[1] + forward[1] * along + side[1] * across,
        ]
    };
    ui.get_background_draw_list()
        .add_triangle(
            point(ARROW_HALF_LENGTH_PIXELS, 0.0),
            point(-ARROW_HALF_LENGTH_PIXELS, ARROW_HALF_WIDTH_PIXELS),
            point(-ARROW_HALF_LENGTH_PIXELS, -ARROW_HALF_WIDTH_PIXELS),
            coloured(view),
        )
        .filled(true)
        .build();
    let size = hud_assets::text_size(ui, label, LABEL_TEXT_SIZE_PIXELS);
    draw_label(
        ui,
        view,
        label,
        [
            (at[0] - forward[0] * ARROW_LABEL_GAP_PIXELS - size[0] * 0.5)
                .clamp(0.0, (screen[0] - size[0]).max(0.0)),
            (at[1] - forward[1] * ARROW_LABEL_GAP_PIXELS - size[1] * 0.5)
                .clamp(0.0, (screen[1] - size[1]).max(0.0)),
        ],
    );
}

fn draw_label(ui: &Ui, view: &PingView, label: &str, at: [f32; 2]) {
    hud_assets::draw_text(
        &ui.get_background_draw_list(),
        label,
        at,
        LABEL_TEXT_SIZE_PIXELS,
        coloured(view),
        (faded(SHADOW_COLOR, view.alpha), SHADOW_OFFSET_PIXELS),
    );
}

fn coloured(view: &PingView) -> [f32; 4] {
    [view.colour[0], view.colour[1], view.colour[2], view.alpha]
}

fn faded(color: [f32; 4], alpha: f32) -> [f32; 4] {
    [color[0], color[1], color[2], color[3] * alpha]
}
