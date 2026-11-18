use std::{env, error::Error, io, process::ExitCode};

const USAGE: &str = "Usage: voxst [--connect HOST:PORT [--name NAME]]";

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Application error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let mut server = None;
    let mut name = None;
    while let Some(option) = args.next() {
        match option.as_str() {
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            "--connect" if server.is_none() => server = Some(args.next().ok_or_else(usage_error)?),
            "--name" if name.is_none() => name = Some(args.next().ok_or_else(usage_error)?),
            _ => return Err(usage_error().into()),
        }
    }

    if server.is_none() && name.is_some() {
        return Err(usage_error().into());
    }
    let (width, height) = termion::terminal_size()?;
    let (width, height) = (usize::from(width), usize::from(height));
    match server {
        Some(server) => {
            voxst::client::run(width, height, &server, name.as_deref().unwrap_or("Player"))
        }
        None => voxst::run(width, height),
    }
}

fn usage_error() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, USAGE)
}
