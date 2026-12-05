use std::process::ExitCode;

// The release workflow runs this tool through `cargo run -p xtask`, so it is built from the kindred pin in Cargo.lock.
fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match kindred_release::cli::run(&arguments) {
        Ok(output) => {
            println!("{output}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("xtask: {error}");
            ExitCode::FAILURE
        }
    }
}
