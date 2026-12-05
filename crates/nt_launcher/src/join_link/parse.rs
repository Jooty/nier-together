use nt_launcher_core::{profile_by_id, ticket_check};

use crate::join_link::{
    INVITE_PAGE_PATH, JOIN_LINK_PREFIX, LINK_SCHEME, MAX_LINK_CHARS, SITE_BASE_URL,
};

const TOO_LONG_TEXT: &str = "the link is too long";
const NOT_A_JOIN_LINK_TEXT: &str = "the link is not a join link";
const NO_TICKET_TEXT: &str = "the link holds no ticket";
const UNKNOWN_GAME_TEXT: &str = "the link names a game this launcher does not know";
const UNREADABLE_TICKET_TEXT: &str = "the link's ticket is not readable";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinLink {
    pub game_id: Option<&'static str>,
    pub ticket: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkArgument {
    Absent,
    Link(JoinLink),
    Refused(&'static str),
}

pub fn link_argument(arguments: impl IntoIterator<Item = String>) -> LinkArgument {
    let Some(link) = arguments
        .into_iter()
        .find(|argument| looks_like_a_link(argument))
    else {
        return LinkArgument::Absent;
    };
    match parse_join_link(&link) {
        Ok(link) => LinkArgument::Link(link),
        Err(reason) => LinkArgument::Refused(reason),
    }
}

pub fn parse_join_link(link: &str) -> Result<JoinLink, &'static str> {
    if link.len() > MAX_LINK_CHARS {
        return Err(TOO_LONG_TEXT);
    }
    let prefix_matches = link
        .get(..JOIN_LINK_PREFIX.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(JOIN_LINK_PREFIX));
    if !prefix_matches {
        return Err(NOT_A_JOIN_LINK_TEXT);
    }
    let rest = &link[JOIN_LINK_PREFIX.len()..];
    let path = rest
        .split(['?', '#'])
        .next()
        .unwrap_or_default()
        .trim()
        .trim_end_matches('/');
    let segments: Vec<&str> = path.split('/').collect();
    let (game, ticket) = match segments.as_slice() {
        [ticket] => (None, *ticket),
        [game, ticket] => (Some(*game), *ticket),
        _ => return Err(NO_TICKET_TEXT),
    };
    if ticket.is_empty() {
        return Err(NO_TICKET_TEXT);
    }
    let game_id = match game {
        Some(name) => Some(
            profile_by_id(&name.to_ascii_lowercase())
                .ok_or(UNKNOWN_GAME_TEXT)?
                .game_id,
        ),
        None => None,
    };
    if !ticket.bytes().all(|byte| byte.is_ascii_alphanumeric()) || ticket_check(ticket).is_err() {
        return Err(UNREADABLE_TICKET_TEXT);
    }
    Ok(JoinLink {
        game_id,
        ticket: ticket.to_owned(),
    })
}

pub fn invite_link(game_id: &str, ticket: &str) -> String {
    format!(
        "{SITE_BASE_URL}{INVITE_PAGE_PATH}#{game_id}/{}",
        ticket.trim()
    )
}

fn looks_like_a_link(argument: &str) -> bool {
    let bytes = argument.as_bytes();
    let scheme = LINK_SCHEME.as_bytes();
    bytes.len() > scheme.len()
        && bytes[..scheme.len()].eq_ignore_ascii_case(scheme)
        && bytes[scheme.len()] == b':'
}
