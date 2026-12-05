use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream};
use std::time::{Duration, Instant};

use nt_launcher::join_link::{JoinLink, JoinListener, hand_off};

use crate::scratch::fresh_dir;

const TICKET: &str = "rcn2v4dkhyzjc4koj42wygojwfondfi6y3tgmkvhppqhkr7sre4dgqoq";
const OTHER_TICKET: &str = "rcn2fxyecjpqafnpwr6oqu5o7b3sbfh7ssmmctfrxhqss46csj62b6ta";
const WAIT_FOR_TICKET: Duration = Duration::from_secs(5);

fn plain(ticket: &str) -> JoinLink {
    JoinLink {
        game_id: None,
        ticket: ticket.to_owned(),
    }
}

fn wait_for_ticket(listener: &JoinListener) -> Option<JoinLink> {
    let started = Instant::now();
    while started.elapsed() < WAIT_FOR_TICKET {
        if let Some(ticket) = listener.next_link() {
            return Some(ticket);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    None
}

fn raw_exchange(port: u16, bytes: &[u8]) -> Vec<u8> {
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).expect("listener answers");
    stream
        .set_read_timeout(Some(Duration::from_secs(3)))
        .expect("timeout");
    stream.write_all(bytes).expect("write");
    let mut reply = Vec::new();
    let _ = stream.read_to_end(&mut reply);
    reply
}

#[test]
fn a_second_process_hands_its_ticket_to_the_running_launcher() {
    let file = fresh_dir("join_handoff_basic").join("join.port");
    let listener = JoinListener::start(&file).expect("listener starts");
    assert!(hand_off(&file, &plain(TICKET)));
    assert_eq!(wait_for_ticket(&listener), Some(plain(TICKET)));
}

#[test]
fn the_game_travels_with_the_ticket() {
    let file = fresh_dir("join_handoff_game").join("join.port");
    let listener = JoinListener::start(&file).expect("listener starts");
    let link = JoinLink {
        game_id: Some("automata"),
        ticket: TICKET.to_owned(),
    };
    assert!(hand_off(&file, &link));
    assert_eq!(wait_for_ticket(&listener), Some(link));
}

#[test]
fn a_message_naming_an_unknown_game_is_ignored() {
    let file = fresh_dir("join_handoff_unknown_game").join("join.port");
    let listener = JoinListener::start(&file).expect("listener starts");
    let message = format!("NIERTOGETHER-JOIN madeup/{TICKET}\n");
    assert!(raw_exchange(listener.port(), message.as_bytes()).is_empty());
    assert!(listener.next_link().is_none());
}

#[test]
fn two_handoffs_arrive_in_order() {
    let file = fresh_dir("join_handoff_two").join("join.port");
    let listener = JoinListener::start(&file).expect("listener starts");
    assert!(hand_off(&file, &plain(TICKET)));
    assert!(hand_off(&file, &plain(OTHER_TICKET)));
    assert_eq!(wait_for_ticket(&listener), Some(plain(TICKET)));
    assert_eq!(wait_for_ticket(&listener), Some(plain(OTHER_TICKET)));
}

#[test]
fn no_file_means_nobody_answers() {
    let file = fresh_dir("join_handoff_none").join("join.port");
    assert!(!hand_off(&file, &plain(TICKET)));
}

#[test]
fn a_stale_file_naming_a_closed_port_means_nobody_answers() {
    let file = fresh_dir("join_handoff_stale").join("join.port");
    let port = {
        let listener = JoinListener::start(&file).expect("listener starts");
        listener.port()
    };
    std::fs::write(&file, port.to_string()).expect("stale file");
    assert!(!hand_off(&file, &plain(TICKET)));
}

#[test]
fn a_file_that_is_not_a_port_means_nobody_answers() {
    let dir = fresh_dir("join_handoff_junk");
    for (name, text) in [
        ("empty", ""),
        ("words", "hello"),
        ("zero", "0"),
        ("big", "99999999"),
    ] {
        let file = dir.join(name);
        std::fs::write(&file, text).expect("junk file");
        assert!(!hand_off(&file, &plain(TICKET)), "{name}");
    }
}

#[test]
fn dropping_the_listener_takes_its_file_away() {
    let file = fresh_dir("join_handoff_drop").join("join.port");
    drop(JoinListener::start(&file).expect("listener starts"));
    assert!(!file.exists());
}

#[test]
fn a_newer_listeners_file_is_left_alone_when_an_older_one_closes() {
    let file = fresh_dir("join_handoff_newer").join("join.port");
    let older = JoinListener::start(&file).expect("older starts");
    let newer = JoinListener::start(&file).expect("newer starts");
    drop(older);
    assert!(hand_off(&file, &plain(TICKET)));
    assert_eq!(wait_for_ticket(&newer), Some(plain(TICKET)));
}

#[test]
fn anything_but_a_short_join_message_is_ignored() {
    let file = fresh_dir("join_handoff_ignored").join("join.port");
    let listener = JoinListener::start(&file).expect("listener starts");
    let port = listener.port();
    let long_ticket = format!("NIERTOGETHER-JOIN {TICKET}{}\n", "a".repeat(2000));
    let garbage: Vec<&[u8]> = vec![
        b"GET / HTTP/1.1\r\n\r\n",
        b"\n",
        b"NIERTOGETHER-JOIN \n",
        b"NIERTOGETHER-JOIN not-a-ticket\n",
        b"NIERTOGETHER-JOIN rcn2v4dkhyzjc4koj42wygojwfondfi6y3tgmkvhppqhkr7sre4dgqoq",
        b"niertogether-join rcn2v4dkhyzjc4koj42wygojwfondfi6y3tgmkvhppqhkr7sre4dgqoq\n",
        b"\xff\xfe\x00\x01\n",
        long_ticket.as_bytes(),
    ];
    for bytes in garbage {
        let reply = raw_exchange(port, bytes);
        assert!(reply.is_empty(), "{bytes:?} got {reply:?}");
    }
    assert!(hand_off(&file, &plain(TICKET)));
    assert_eq!(wait_for_ticket(&listener), Some(plain(TICKET)));
    assert!(listener.next_link().is_none());
}
