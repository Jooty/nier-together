use kindred_launcher::two_copies::{TwoCopiesSpec, two_copies_shown};
use nt_launcher::DEV_BUILD;
use nt_launcher::app::NierLauncher;
use nt_launcher::config::{LauncherConfig, NierSettings};
use nt_launcher::home::GameInstall;
use nt_launcher::nier_app::nier_config;
use nt_launcher::two_copies::open_linked_cores;
use nt_launcher_core::REPLICANT;

#[test]
fn two_copies_get_their_own_cores_and_the_host_core_becomes_the_launchers() {
    let config = nier_config();
    config.install();
    let mut launcher =
        NierLauncher::from_parts(&config, LauncherConfig::<NierSettings>::default(), None);
    launcher.profile = &REPLICANT;
    let ports = open_linked_cores(&mut launcher, &TwoCopiesSpec::DEFAULT).unwrap();
    assert_ne!(ports.host, ports.guest);
    assert_eq!(launcher.session.link_port, Some(ports.host));
    assert_eq!(
        launcher.session.core.as_ref().map(|core| core.link_port()),
        Some(ports.host)
    );
    assert_eq!(
        launcher
            .session
            .guest_core
            .as_ref()
            .map(|core| core.link_port()),
        Some(ports.guest)
    );
}

#[test]
fn the_start_two_copies_button_is_shown_in_a_dev_build_only() {
    let config = nier_config();
    config.install();
    let mut launcher =
        NierLauncher::from_parts(&config, LauncherConfig::<NierSettings>::default(), None);
    launcher.profile = &REPLICANT;
    assert!(!two_copies_shown(&launcher));
    launcher.game = Some(GameInstall {
        profile: &REPLICANT,
        game_dir: "game".into(),
        steamapps_dir: "steamapps".into(),
        proton_prefix: None,
    });
    assert_eq!(two_copies_shown(&launcher), DEV_BUILD);
}
