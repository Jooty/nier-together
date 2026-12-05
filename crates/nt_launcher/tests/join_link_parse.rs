use nt_launcher::join_link::{JoinLink, LinkArgument, invite_link, link_argument, parse_join_link};

const TICKET: &str = "rcn2v4dkhyzjc4koj42wygojwfondfi6y3tgmkvhppqhkr7sre4dgqoq";
const OTHER_TICKET: &str = "rcn2fxyecjpqafnpwr6oqu5o7b3sbfh7ssmmctfrxhqss46csj62b6ta";

fn plain(ticket: &str) -> JoinLink {
    JoinLink {
        game_id: None,
        ticket: ticket.to_owned(),
    }
}

fn for_game(game_id: &'static str, ticket: &str) -> JoinLink {
    JoinLink {
        game_id: Some(game_id),
        ticket: ticket.to_owned(),
    }
}

fn args(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

#[test]
fn a_join_link_gives_its_ticket() {
    assert_eq!(
        parse_join_link(&format!("niertogether://join/{TICKET}")),
        Ok(plain(TICKET))
    );
}

#[test]
fn a_link_with_a_game_gives_the_game_and_the_ticket() {
    assert_eq!(
        parse_join_link(&format!("niertogether://join/automata/{TICKET}")),
        Ok(for_game("automata", TICKET))
    );
    assert_eq!(
        parse_join_link(&format!("niertogether://join/replicant/{TICKET}/?x=1#y")),
        Ok(for_game("replicant", TICKET))
    );
    assert_eq!(
        parse_join_link(&format!("niertogether://join/AUTOMATA/{TICKET}")),
        Ok(for_game("automata", TICKET))
    );
}

#[test]
fn an_unknown_game_is_refused_like_a_bad_ticket() {
    for game in ["madeup", "", "auto", "automata2", "..", "a b"] {
        assert!(
            parse_join_link(&format!("niertogether://join/{game}/{TICKET}")).is_err(),
            "{game:?}"
        );
    }
    assert!(parse_join_link(&format!("niertogether://join/automata/automata/{TICKET}")).is_err());
    assert!(parse_join_link("niertogether://join/automata/").is_err());
    assert!(parse_join_link("niertogether://join/automata/rcn1notbase32!").is_err());
}

#[test]
fn a_trailing_slash_query_and_fragment_are_stripped() {
    for tail in ["/", "//", "?from=chat", "/?x=1", "#top", "/#top", "?a=b#c"] {
        assert_eq!(
            parse_join_link(&format!("niertogether://join/{TICKET}{tail}")),
            Ok(plain(TICKET)),
            "tail {tail:?}"
        );
    }
}

#[test]
fn the_scheme_and_host_may_be_written_in_capitals() {
    assert_eq!(
        parse_join_link(&format!("NierTogether://JOIN/{TICKET}")),
        Ok(plain(TICKET))
    );
}

#[test]
fn a_link_with_an_unreadable_ticket_is_refused() {
    for link in [
        "niertogether://join/",
        "niertogether://join//",
        "niertogether://join/rcn2",
        "niertogether://join/rcn1notbase32!",
        "niertogether://join/not-a-ticket",
        "niertogether://join/rcn2v4dkhyzjc4koj42wygojwfondfi6y3tgmkvhppqhkr7sre4dgqo",
    ] {
        assert!(parse_join_link(link).is_err(), "{link:?}");
    }
}

#[test]
fn another_host_or_scheme_is_not_a_join_link() {
    for link in [
        format!("niertogether://other/{TICKET}"),
        format!("niertogether:join/{TICKET}"),
        format!("https://niertogether.ctrldevil.com/join#{TICKET}"),
        format!("xniertogether://join/{TICKET}"),
        TICKET.to_owned(),
    ] {
        assert!(parse_join_link(&link).is_err(), "{link:?}");
    }
}

#[test]
fn a_long_link_is_refused_without_reading_it() {
    let link = format!("niertogether://join/{TICKET}{}", "a".repeat(600));
    assert!(parse_join_link(&link).is_err());
}

#[test]
fn odd_strings_never_panic() {
    let long = "niertogether://join/".to_owned() + &"\u{1F600}".repeat(200);
    let odd = [
        "",
        "n",
        "niertogether",
        "niertogether:",
        "niertogether://",
        "niertogether://join",
        "niertogether://join/\u{0}",
        "niertogether://join/\n",
        "niertogether://join/ \t ",
        "niertogether://join/\u{e9}\u{e9}\u{e9}",
        "niertogether:\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}",
        "niertogether\u{e9}",
        "\u{e9}niertogether://join/x",
        "niertogether://join/%72%63%6e%32",
        "niertogether://join/rcn2\u{200b}v4dkhyzjc4koj42wygojwfondfi6y3tgmkvhppqhkr7sre4dgqoq",
        "niertogether://join/?#",
        "niertogether://join/#?",
        long.as_str(),
    ];
    for text in odd {
        let _ = parse_join_link(text);
        let _ = link_argument(args(&[text]));
    }
}

#[test]
fn the_first_link_among_the_arguments_is_the_one_used() {
    let arguments = args(&[
        "--tab",
        "settings",
        &format!("niertogether://join/{TICKET}"),
        &format!("niertogether://join/{OTHER_TICKET}"),
    ]);
    assert_eq!(link_argument(arguments), LinkArgument::Link(plain(TICKET)));
}

#[test]
fn no_link_among_the_arguments_is_absent() {
    assert_eq!(link_argument(args(&[])), LinkArgument::Absent);
    assert_eq!(
        link_argument(args(&["--tab", "settings"])),
        LinkArgument::Absent
    );
}

#[test]
fn a_bad_link_is_refused_and_does_not_echo_the_input() {
    let LinkArgument::Refused(reason) = link_argument(args(&["niertogether://join/secret!"]))
    else {
        panic!("a bad link is refused");
    };
    assert!(!reason.contains("secret"));
}

#[test]
fn the_invite_link_puts_the_ticket_after_the_hash() {
    assert_eq!(
        invite_link("automata", TICKET),
        format!("https://niertogether.ctrldevil.com/join#automata/{TICKET}")
    );
    assert_eq!(
        invite_link("replicant", &format!("  {TICKET}\n")),
        invite_link("replicant", TICKET)
    );
}
