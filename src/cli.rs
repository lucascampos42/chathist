//! Modo de linha de comando: `--list` e `--dump`.

use crate::sources::{self};

pub(crate) fn handle_cli() -> bool {
    let mut args = std::env::args().skip(1);
    let Some(flag) = args.next() else {
        return false;
    };

    match flag.as_str() {
        "--list" => {
            let listing = sources::list_all();
            for session in &listing.sessions {
                println!(
                    "{}\t{}\t{}\t{}",
                    session.source.key(),
                    session.updated_str(),
                    session.project,
                    session.title_or_id()
                );
            }
            for warning in &listing.warnings {
                eprintln!("aviso: {warning}");
            }
            true
        }
        "--dump" => {
            let key = args.next().unwrap_or_default();
            let listing = sources::list_all();
            match listing.sessions.iter().find(|s| s.key() == key) {
                Some(session) => match sources::detail_text(session) {
                    Ok(text) => println!("{text}"),
                    Err(err) => eprintln!("erro: {err:#}"),
                },
                None => eprintln!("sessão não encontrada: {key}"),
            }
            true
        }
        _ => false,
    }
}
