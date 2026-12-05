pub fn scene_flags_sent_line(count: usize, parts: usize) -> String {
    format!("scene flags: the host's list changed, {count} flags told in {parts} parts")
}

pub fn scene_flags_applied_line(set: &[String], clear: &[String]) -> String {
    format!(
        "scene flags: the host's list applied here: {} set ({}), {} removed ({})",
        set.len(),
        names_for_a_line(set),
        clear.len(),
        names_for_a_line(clear)
    )
}

pub fn scene_flags_short_list_line(host_count: usize, local_count: usize) -> String {
    format!(
        "scene flags: the host's list ({host_count}) is under half of this copy's ({local_count}), nothing is removed by it"
    )
}

fn names_for_a_line(names: &[String]) -> String {
    const MOST_NAMES_IN_A_LINE: usize = 6;
    let shown: Vec<&str> = names
        .iter()
        .take(MOST_NAMES_IN_A_LINE)
        .map(String::as_str)
        .collect();
    let more = names.len().saturating_sub(MOST_NAMES_IN_A_LINE);
    if more > 0 {
        format!("{}, and {more} more", shown.join(", "))
    } else {
        shown.join(", ")
    }
}
