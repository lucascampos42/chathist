//! Modo de linha de comando: `--list`, `--dump`, `--help` e `--version`.

use crate::sources::{self};

const USAGE: &str = "\
chathist: histórico de conversas de agentes de código

Uso:
  chathist                 abre a interface gráfica
  chathist --list          lista as conversas: chave, app, data, projeto, título
  chathist --dump <chave>  imprime a transcrição (chave como em --list, ex. claude/abc123)
  chathist --help          mostra esta ajuda
  chathist --version       mostra a versão";

/// Trata os argumentos. Devolve `true` se já fez o trabalho (não abrir a GUI);
/// em erro de uso, encerra o processo com código 2.
pub(crate) fn handle_cli() -> bool {
    // O Finder antigo passa `-psn_…` ao abrir o .app; não é um argumento nosso.
    let mut args = std::env::args().skip(1).filter(|a| !a.starts_with("-psn_"));
    let Some(flag) = args.next() else {
        return false;
    };

    match flag.as_str() {
        "-h" | "--help" => println!("{USAGE}"),
        "-V" | "--version" => println!("chathist {}", env!("CARGO_PKG_VERSION")),
        "--list" => {
            use std::io::Write;
            let listing = sources::list_all();
            // `writeln!` em vez de `println!`: com `| head` o pipe fecha cedo e
            // `println!` entraria em pânico.
            let mut out = std::io::stdout().lock();
            for session in &listing.sessions {
                let line = writeln!(
                    out,
                    "{}\t{}\t{}\t{}\t{}",
                    session.key(),
                    session.source.key(),
                    session.updated_str(),
                    session.project,
                    session.title_or_id()
                );
                if line.is_err() {
                    break;
                }
            }
            for warning in &listing.warnings {
                eprintln!("aviso: {warning}");
            }
        }
        "--dump" => {
            let Some(key) = args.next() else {
                usage_error("--dump precisa da chave da conversa");
            };
            let listing = sources::list_all();
            let Some(session) = listing.sessions.iter().find(|s| s.key() == key) else {
                eprintln!("conversa não encontrada: {key}");
                std::process::exit(1);
            };
            match sources::detail_text(session) {
                Ok(text) => println!("{text}"),
                Err(err) => {
                    eprintln!("erro: {err:#}");
                    std::process::exit(1);
                }
            }
        }
        other => usage_error(&format!("opção desconhecida: {other}")),
    }
    true
}

fn usage_error(message: &str) -> ! {
    eprintln!("{message}\n\n{USAGE}");
    std::process::exit(2);
}
