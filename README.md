# chathist

Leitor de histórico de chats locais para **OpenCode**, **Claude Code**, **Codex** e **Antigravity**.
Lista as sessões, mostra a transcrição e move sessões para uma lixeira recuperável.

## Uso

```sh
cargo run --release
```

Ou, sem abrir a janela:

```sh
cargo run -- --list                 # uma linha por sessão (tsv)
cargo run -- --dump opencode/<id>   # transcrição completa no stdout
```

## Onde ele lê

| App | Caminho | Formato |
|---|---|---|
| OpenCode | `~/.local/share/opencode/opencode.db` | SQLite (`session_v2`, `session_message`, `session_part`) |
| Claude Code | `~/.claude/projects/<projeto>/<id>.jsonl` | JSONL |
| Codex | `~/.codex/sessions/AAAA/MM/DD/rollout-*.jsonl` (ou `$CODEX_HOME`) | JSONL |
| Antigravity | `~/.gemini/antigravity/conversation_summaries.db` + `conversations/<id>.db` | SQLite |

Tudo é aberto em modo somente leitura.

O Antigravity não guarda o texto de forma legível: o índice FTS cobre só parte das
conversas e as mais antigas perderam o banco bruto. A ordem de fallback é
FTS → varredura de strings no blob protobuf → preview do índice.

## Reabrir

No topo do detalhe aparece o comando que retoma a conversa no app original,
com um botão **Copiar** (clicar na barra do comando também copia):

| App | Comando |
|---|---|
| OpenCode | `cd <projeto> && opencode --session <id>` |
| Claude Code | `cd <projeto> && claude --resume <id>` |
| Codex | `cd <projeto> && codex resume <id>` |

O Antigravity não tem linha de comando para retomar uma conversa; nesse caso
o app mostra um aviso em vez do comando.

## Filtros

A busca no topo da lista casa título, projeto e id. Os chips limitam por app e o
seletor **projeto** mostra só as conversas daquele diretório. Os filtros se combinam.

## Exclusão

Nada é apagado de verdade:

1. um JSON com metadados + transcrição vai para `~/.local/share/chathist/trash/<app>/`;
2. o arquivo/registro original é movido ou removido.

Para recuperar, abra o JSON. Para apagar de vez, remova a pasta da lixeira.
Feche o app original antes de excluir — com ele aberto a sessão pode continuar na UI.

## Excluir várias

Clique em **Selecionar** no topo da lista, marque as conversas e use **Excluir**.
**Todas** marca as conversas visíveis, **Limpar** desmarca e `Esc` sai do modo.
A confirmação lista o que será movido antes de qualquer coisa.

A tecla `Delete` também funciona: no modo normal abre a confirmação da conversa
aberta; no modo de seleção, das conversas marcadas. Com a confirmação aberta,
`Enter` move para a lixeira e `Esc` cancela. O ícone de lixeira também aparece
no lado direito de cada linha da lista.

## Estado

MVP. Escopo atual: listar, filtrar por app, projeto e texto, ver transcrição, copiar o comando de reabertura, excluir uma ou várias.
