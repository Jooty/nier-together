use kindred_ui_style::{
    BarTitleFont, BarTitleStyle, ConsoleStrings, ControlStyle, DisabledLook, GameLook, GameMark,
    LabelCase, LabelMark, LobbyStyle, Palette, SerifFace, ShadowStyle, Theme, TitleFace, TitleRule,
};

const GARAMOND_FONT_FAMILY_NAME: &str = "EB Garamond";
const GARAMOND_FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/EBGaramond-Variable.ttf");
const UNTINTED_ART: [u8; 4] = [255, 255, 255, 255];

const NIER_GAME_LOOKS: [GameLook; 2] = [
    GameLook {
        game_id: "replicant",
        mark: GameMark::Circle,
        title_face: TitleFace::Serif,
        title_words: None,
    },
    GameLook {
        game_id: "automata",
        mark: GameMark::Diamond,
        title_face: TitleFace::SpacedCapitals,
        title_words: None,
    },
];

const NIER_PALETTE: Palette = Palette {
    ground: [0x1f, 0x1d, 0x18, 255],
    band: [0x25, 0x22, 0x1c, 255],
    ink: [0xd8, 0xd0, 0xb7, 255],
    ink_muted: [0xa4, 0x9c, 0x85, 255],
    ink_unavailable: [0x6d, 0x67, 0x56, 255],
    ink_on_sand: [0x1f, 0x1d, 0x18, 255],
    ink_muted_on_sand: [0x5f, 0x58, 0x48, 255],
    sand: [0xd8, 0xd0, 0xb7, 255],
    hard_shadow: [0x4d, 0x48, 0x39, 255],
    hairline: [0xd8, 0xd0, 0xb7, 38],
    hairline_strong: [0xd8, 0xd0, 0xb7, 87],
    grid_line: [0xd8, 0xd0, 0xb7, 9],
    hatch_line: [0xd8, 0xd0, 0xb7, 26],
    hatch_line_dense: [0xd8, 0xd0, 0xb7, 51],
    hover_wash: [0xd8, 0xd0, 0xb7, 15],
    ready: [0x9e, 0xc2, 0x7f, 255],
    not_ready: [0xdf, 0x8e, 0x73, 255],
    ready_on_sand: [0x3a, 0x55, 0x27, 255],
    not_ready_on_sand: [0x8e, 0x34, 0x20, 255],
    scan_line: [0x00, 0x00, 0x00, 46],
};

const NIER_BAR_TITLE_SIZE_PX: f32 = 22.0;
const NIER_BAR_TITLE_SPACING_EM: f32 = 0.26;

const NIER_CONTROL_STYLE: ControlStyle = ControlStyle {
    bar_title: BarTitleStyle {
        font: BarTitleFont::Light,
        case: LabelCase::SpacedCapitals,
        spacing_em: NIER_BAR_TITLE_SPACING_EM,
        size_px: NIER_BAR_TITLE_SIZE_PX,
    },
    label_mark: LabelMark::Square,
    shadow: ShadowStyle::Offset,
    label_case: LabelCase::SpacedCapitals,
    disabled_look: DisabledLook::Hatched,
    title_rule: TitleRule::Double,
    filled_buttons: false,
    corner_radius_px: 0.0,
    border_width_px: 1.0,
    padding_scale: 1.0,
    row_height_scale: 1.0,
};

pub static NIER_THEME: Theme = Theme {
    palette: NIER_PALETTE,
    display_face: None,
    text_face: None,
    text_strong_face: None,
    title_extra_letter_spacing_px: 0.0,
    serif_face: SerifFace {
        family_name: GARAMOND_FONT_FAMILY_NAME,
        bytes: GARAMOND_FONT_BYTES,
    },
    art_tint: UNTINTED_ART,
    game_looks: &NIER_GAME_LOOKS,
    control_style: NIER_CONTROL_STYLE,
    console_strings: ConsoleStrings {
        failed_word: "FAILED",
        lobby_label: "LOBBY",
        lobby_word: "READY",
    },
    lobby_style: LobbyStyle::PLAIN,
};
