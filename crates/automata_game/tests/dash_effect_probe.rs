use automata_game::partner::{
    BlurBufferMade, BlurKind, PartnerDashStart, blur_buffer_line, blur_comes_with_a_dash,
    is_the_dash_state, millis_since, partner_body_effect_line, partner_dash_start_line,
};

fn made(partner: Option<u64>, own: Option<u64>) -> BlurBufferMade {
    BlurBufferMade {
        kind: BlurKind::Directional,
        millis_since_partner_dash: partner,
        millis_since_own_dash: own,
        inside_a_held_body_update: false,
    }
}

#[test]
fn only_state_0x12_is_the_dash_state() {
    assert!(is_the_dash_state(0x12));
    assert!(!is_the_dash_state(0x3));
    assert!(!is_the_dash_state(0));
}

#[test]
fn a_blur_a_moment_after_a_dash_comes_with_it() {
    assert!(blur_comes_with_a_dash(Some(0)));
    assert!(blur_comes_with_a_dash(Some(1500)));
    assert!(!blur_comes_with_a_dash(Some(1501)));
    assert!(!blur_comes_with_a_dash(None));
}

#[test]
fn time_since_a_dash_never_goes_below_zero() {
    assert_eq!(millis_since(100, Some(40)), Some(60));
    assert_eq!(millis_since(40, Some(100)), Some(0));
    assert_eq!(millis_since(40, None), None);
}

#[test]
fn a_blur_after_the_partner_dash_alone_is_named_so() {
    let line = blur_buffer_line(&made(Some(30), Some(9000)), 1, 20);
    assert!(line.contains("it came with the partner body's dash"));
    assert!(line.contains("a directional blur buffer"));
}

#[test]
fn a_blur_after_the_own_dash_alone_is_named_so() {
    let line = blur_buffer_line(&made(None, Some(30)), 1, 20);
    assert!(line.contains("it came with the hero's own dash"));
    assert!(line.contains("no dash seen"));
}

#[test]
fn a_blur_with_no_dash_near_says_so() {
    let line = blur_buffer_line(&made(Some(9000), None), 1, 20);
    assert!(line.contains("no dash is near"));
}

#[test]
fn the_dash_start_line_says_which_body_it_was() {
    let start = PartnerDashStart {
        body: 0xABC,
        is_the_possessed_body: false,
        model_id: 0x10100,
        from_state: 0x2,
    };
    let line = partner_dash_start_line(&start, 3, 20);
    assert!(line.contains("0xABC"));
    assert!(line.contains("model id 0x10100"));
    assert!(line.contains("the possessed body: no"));
}

#[test]
fn the_effect_line_names_both_ids() {
    let line = partner_body_effect_line(0x1000F, 0x12, 1, 30);
    assert!(line.contains("0x1000F/0x12"));
}
