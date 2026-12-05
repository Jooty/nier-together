pub mod app;
pub mod config;
pub mod controllers;
pub mod game_link;
pub mod home;
pub mod join_link;
pub mod lobby;
pub mod logs;
pub mod net;
pub mod nier_app;
pub mod outfits;
pub mod saves;
pub mod seat_round;
pub mod second_copy;
pub mod two_copies;

pub const DEV_BUILD: bool = cfg!(feature = "dev");
