# chathist

<p align="center">
  <a href="https://github.com/lucascampos42/chathist/releases"><img src="https://img.shields.io/github/v/release/lucascampos42/chathist?include_prereleases&label=vers%C3%A3o" alt="versão"></a>
  <a href="https://github.com/lucascampos42/chathist/actions/workflows/ci.yml"><img src="https://github.com/lucascampos42/chathist/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <img src="https://img.shields.io/badge/licen%C3%A7a-MIT-blue" alt="licença MIT">
  <img src="https://img.shields.io/badge/plataformas-Linux%20%7C%20Windows%20%7C%20macOS-555" alt="plataformas">
</p>

<p align="center">
  <img src="assets/banner.png" width="720" alt="chathist — seu histórico de conversas de IA em um só lugar">
</p>

**Um só lugar para encontrar, reler e limpar suas conversas com agentes de código.**

Quem usa mais de um assistente de IA no terminal ou no editor acaba com centenas de
conversas espalhadas em pastas ocultas, cada app no seu formato: SQLite, JSONL,
protobuf. Achar *aquela* sessão em que você resolveu um bug semana passada vira
arqueologia. E apagar sessões velhas exige saber onde cada ferramenta guarda o quê.

O **chathist** é um app de desktop nativo, leve e escrito em Rust, que lê o histórico
local de **OpenCode**, **Claude Code**, **Codex**, **Goose** e **Antigravity** e junta
tudo numa lista só, ordenada pela última atividade.

### O que ele faz

- 🔎 **Encontra rápido**: busca no título, no projeto, no id e no texto da conversa,
  sem ligar para maiúsculas nem acentos (`codigo` acha `código`), com filtro por app,
  período e projeto.
- 📖 **Mostra a conversa inteira**: lê a transcrição completa da sessão, inclusive
  de bancos que o próprio app não deixa ler com facilidade, como o do Antigravity.
- ↩️ **Retoma onde parou**: gera o comando que reabre a conversa no app de origem
  (`claude --resume`, `codex resume`, `opencode --session`…), pronto para copiar.
- 🗑️ **Limpa sem medo**: exclui uma conversa, várias ou um projeto inteiro. Nada some
  na hora: tudo vai para uma lixeira com a transcrição salva em JSON, onde dá para
  reler, restaurar no app de origem, apagar de vez ou esvaziar depois.
- 🔒 **Local e somente leitura**: suas conversas nunca saem da máquina e os dados
  dos apps só mudam quando você exclui algo. A única conexão é uma consulta aos
  releases do GitHub ao abrir, para avisar de versão nova (dá para desligar).
- 🧰 **Essenciais**: uma aba com MCPs e skills que valem a pena (Context7, GitHub,
  Playwright, Code Review, Superpowers…) e o comando de instalação pronto para Claude Code,
  OpenCode, Codex e Gemini CLI. Lista fixa e curada: nada do seu histórico é lido.
- 💻 **Multiplataforma**: Linux, macOS e Windows, com interface gráfica e um modo de
  linha de comando para scripts (`--list`, `--dump`).

<p align="center">
  <img src="assets/screenshot.png" width="900" alt="Tela do chathist: lista de conversas com filtros por app, período e projeto à esquerda">
</p>

## Download

Baixe a última versão em **[Releases](https://github.com/lucascampos42/chathist/releases)**:

| Sistema | Arquivo | Como abrir |
|---|---|---|
| Linux | `chathist-linux-x86_64.AppImage` | `chmod +x` no arquivo e abrir com dois cliques |
| Linux | `chathist-linux-x86_64.tar.gz` | extrair; `packaging/linux/install.sh` cria o atalho no menu |
| Windows | `chathist-windows-x64.zip` | extrair e abrir `chathist.exe` |
| macOS | `chathist-macos-universal.zip` | extrair e mover `chathist.app` para Aplicativos |

Os binários ainda não são assinados:

- **Windows**: se o SmartScreen avisar, clique em *Mais informações → Executar assim mesmo*.
- **macOS**: na primeira vez, clique com o botão direito no app → *Abrir* (ou rode
  `xattr -dr com.apple.quarantine /Applications/chathist.app`).

O `SHA256SUMS` do release confere a integridade dos arquivos. A versão instalada aparece
na ajuda (botão **?**).

> A leitura é segura, mas a exclusão mexe nos dados dos outros apps. Mesmo com a
> lixeira, faça backup do que for importante.

## Requisitos (para compilar)

- Rust 1.91+ (edition 2024)
- Linux, macOS ou Windows com OpenGL (interface em `egui`/`eframe`)
- No Linux, as bibliotecas de janela do `eframe` (X11/Wayland, `libxkbcommon`)
- No Windows, toolchain MSVC (Build Tools do Visual Studio) ou GNU
- O SQLite vem do `rusqlite`; não precisa de instalação à parte

## Instalação pelo código

Instala o binário `chathist` em `~/.cargo/bin` (no Windows, `%USERPROFILE%\.cargo\bin`):

```sh
git clone https://github.com/lucascampos42/chathist.git
cd chathist
cargo install --path .
```

Depois é só rodar `chathist`.

## Build

### Publicar uma versão

Atualize `version` no `Cargo.toml`, faça commit e crie a tag. O workflow `release.yml`
compila Linux, Windows e macOS e publica o release com os arquivos e o `SHA256SUMS`.
Tags com hífen (ex. `v0.3.0-beta.1`) viram *pre-release*.

```sh
git tag v0.3.0
git push origin v0.3.0
```

### Desenvolvimento

```sh
cargo run              # compila em modo debug e abre o app
cargo test             # roda os testes
cargo fmt              # formata o código (regras em rustfmt.toml)
cargo clippy --all-targets -- -D warnings   # lint, como no CI
```

As regras de lint ficam em `[lints]` no `Cargo.toml` (mais o `clippy.toml`). O CI
(`.github/workflows/ci.yml`) roda `cargo fmt --check` e o clippy sem nenhum aviso
tolerado, e os testes no Linux, macOS e Windows, a cada push na `master` e em pull
requests.

### Release

```sh
cargo build --release
```

O executável sai em:

| Sistema | Arquivo |
|---|---|
| Linux | `target/release/chathist` |
| macOS | `target/release/chathist` |
| Windows | `target\release\chathist.exe` |

É um binário único, sem dependências além das bibliotecas gráficas do sistema: dá
para copiar para qualquer pasta do `PATH`.

### Compilar para outro sistema

A forma mais simples é compilar em cada sistema. Para gerar o `.exe` do Windows a
partir do Linux, com o MinGW instalado (`mingw-w64-gcc` no Arch,
`gcc-mingw-w64-x86-64` no Debian/Ubuntu):

```sh
rustup target add x86_64-pc-windows-gnu
cargo build --release --target x86_64-pc-windows-gnu
# target/x86_64-pc-windows-gnu/release/chathist.exe
```

No macOS, para um binário que roda em Intel e Apple Silicon:

```sh
rustup target add x86_64-apple-darwin aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin
lipo -create -output chathist \
  target/x86_64-apple-darwin/release/chathist \
  target/aarch64-apple-darwin/release/chathist
```

## Ícone e pacotes

O ícone vem de `assets/icon.svg` (o banner, de `assets/banner.svg`) e fica em `assets/`: `icon.png` (1024×1024),
`icon.ico` (Windows) e `icon.icns` (macOS). Os PNGs por tamanho estão em
`assets/icons/hicolor/`. Depois de trocar o logo, regere tudo com ImageMagick e
python3 instalados:

```sh
packaging/icons.sh
```

O app embute o PNG de 256 px e usa o mesmo ícone na janela.

### Linux

Com o `chathist` no `PATH` (`cargo install --path .`), este comando instala o atalho
e o ícone no menu do usuário:

```sh
packaging/linux/install.sh                    # ~/.local, só para você
sudo PREFIX=/usr packaging/linux/install.sh   # /usr, para o sistema todo
```

### macOS

O script monta o `chathist.app` com o `Info.plist` e o ícone:

```sh
packaging/macos/make-app.sh
open target/release/chathist.app
```

O bundle não é assinado. Na primeira abertura, clique com o botão direito e escolha
**Abrir**, ou rode `xattr -dr com.apple.quarantine target/release/chathist.app`.

### Windows

Ao compilar para Windows, o `build.rs` embute `assets/icon.ico` e a descrição no
`.exe`; não há passo extra.

## Uso

```sh
cargo run --release
```

Ou, sem abrir a janela:

```sh
cargo run -- --list                 # uma linha por sessão (tsv), chave na 1ª coluna
cargo run -- --dump opencode/<id>   # transcrição completa no stdout
```

A primeira coluna do `--list` é a chave que o `--dump` usa: `<app>/<id>`, com `<app>`
em `opencode`, `claude`, `codex`, `goose`, `antigravity` ou `antigravity-ide`. As
demais colunas são app, data, projeto e título. `--help` e `--version` também
funcionam; opção desconhecida sai com código 2.

```sh
# exemplo
cargo run -- --dump claude/<id>
```

## Onde ele lê

| App | Caminho | Formato |
|---|---|---|
| OpenCode | `~/.local/share/opencode/opencode.db` | SQLite (`session_v2`, `session_message`, `session_part`) |
| Claude Code | `~/.claude/projects/<projeto>/<id>.jsonl` | JSONL |
| Codex | `~/.codex/sessions/AAAA/MM/DD/rollout-*.jsonl` (ou `$CODEX_HOME`) | JSONL |
| Goose | `~/.local/share/goose/sessions/sessions.db` | SQLite (`sessions`, `messages`) |
| Antigravity | `~/.gemini/antigravity/conversation_summaries.db` + `conversations/<id>.db` | SQLite |
| Antigravity IDE | `~/.gemini/antigravity-ide/` (mesma estrutura) | SQLite |

`~` é a pasta do usuário: `/home/<você>` no Linux, `/Users/<você>` no macOS,
`C:\Users\<você>` no Windows. Os caminhos acima valem para as três plataformas,
porque esses apps usam pastas fixas na home. Exceções:

- **OpenCode** respeita `$XDG_DATA_HOME` se estiver definida;
- **Codex** respeita `$CODEX_HOME`.

A lixeira do chathist fica na pasta de dados do sistema:

| Sistema | Lixeira |
|---|---|
| Linux | `~/.local/share/chathist/trash/` |
| macOS | `~/Library/Application Support/chathist/trash/` |
| Windows | `%APPDATA%\chathist\trash\` |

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
| Goose | `cd <projeto> && goose session --resume --session-id <id>` |

No Windows o comando sai no formato do PowerShell (`cd '<projeto>'; claude --resume <id>`).

O Antigravity não tem linha de comando para retomar uma conversa; nesse caso
o app mostra um aviso em vez do comando.

## Lista e teclado

A lista vem agrupada por data da última atividade: **Hoje**, **Ontem**, **Últimos 7
dias**, **Últimos 30 dias** e depois por mês. As setas `↑`/`↓` percorrem a lista e
abrem cada conversa; com a busca em foco, `↓` entra na lista.

Cada linha mostra o projeto e, quando se sabe, o número de mensagens e o modelo
usado (ex.: `chathist · 42 msgs · opus-5-5`). O modelo vem do próprio app: Claude
Code, Codex, OpenCode e Goose registram; o Antigravity não. A contagem aparece assim
que a conversa é lida em segundo plano.

O menu ao lado do total de conversas ordena a lista por **Mais recentes** (padrão),
**Mais antigas**, **Nome** ou **Mais mensagens**. Os grupos por data só aparecem nas
duas ordens por data. No modo
**Selecionar**, `Enter` marca ou desmarca a conversa atual.

## Exportar

O menu **Exportar**, no topo da conversa aberta, gera um Markdown com título, app,
projeto, data, id e todas as mensagens:

- **Copiar como Markdown** põe o texto na área de transferência;
- **Salvar .md em Downloads** grava `chathist-<título>.md` na pasta Downloads do
  sistema (ou na home, se ela não existir), sem sobrescrever arquivos.

## Ajuda

O botão **?** no canto superior direito (ou `F1`) abre uma janela com as funções do
app e todos os atalhos de teclado.

## Essenciais

A aba **Essenciais**, no topo, é uma vitrine fixa de MCPs e skills recomendados,
agrupados por categoria (Documentação, Código e Git, Navegador e testes, Web, Arquivos,
Produtividade e skills de design, código, fluxo de trabalho e documentos). Cada item mostra o que faz, por que usar, a fonte oficial e o
comando de instalação para o agente escolhido:

| Agente | Servidor local | Servidor remoto |
|---|---|---|
| Claude Code | `claude mcp add <nome> -- <comando>` | `claude mcp add --transport http <nome> <url>` |
| OpenCode | `opencode mcp add <nome> -- <comando>` | `opencode mcp add <nome> --url <url>` |
| Codex | `codex mcp add <nome> -- <comando>` | `codex mcp add <nome> --url <url>` |
| Gemini CLI | `gemini mcp add <nome> <comando>` | `gemini mcp add --transport http <nome> <url>` |

Skills são instaladas como plugins do Claude Code (`/plugin install …`). O app **só copia**
o comando, nunca executa nada. O catálogo fica em `src/essentials.rs` e é revisado a
cada versão; sugestões são bem-vindas em issues.

## Atualizações

Ao abrir, o app consulta a lista de releases públicos no GitHub (sem enviar nenhum
dado seu) e, se houver versão mais nova, mostra **↑ nova versão** no rodapé, com link
para o download. Versões beta só avisam de outras betas enquanto você estiver numa.
Para desligar, ponha `"check_updates": false` no arquivo de preferências.

## Tema

O seletor no canto superior direito alterna entre **Sistema**, **Claro** e **Escuro**.
**Sistema** segue o tema do desktop (no Linux, consulta o GNOME quando a janela não
informa o tema). A escolha fica salva para a próxima vez.

## Preferências

Tema, apps ligados, projeto, período, ordenação, largura da lista e tamanho da janela
(o tamanho normal, não o maximizado) ficam em
`~/.local/share/chathist/settings.json` (macOS: `~/Library/Application Support/chathist/settings.json`;
Windows: `%APPDATA%\chathist\settings.json`). Apagar o arquivo volta aos padrões. A
busca digitada não é salva.

## Filtros

Todos os filtros se combinam:

- **Busca**: casa título, projeto, id e o texto das conversas. O texto é lido em
  segundo plano ao abrir o app, então uma conversa pode demorar um instante para
  entrar na busca. Ao abrir uma conversa, os trechos encontrados aparecem
  destacados, a transcrição rola até o primeiro e o topo mostra quantas ocorrências
  há. `Ctrl+F` (`⌘F` no macOS) foca o campo, `Esc` ou o **✕** limpam o texto.
Abaixo da busca fica uma linha de pílulas, uma por filtro. Cada uma abre um menu, fica
destacada quando sai do padrão e mostra o valor escolhido. Em painel estreito, as
pílulas quebram linha sozinhas.

- **Apps**: caixas de seleção com o número de conversas de cada app, mais *Todos* e
  *Nenhum*.
- **Período**: *Tudo*, *Hoje*, *7 dias*, *30 dias* ou *Mais antigas*, pela data da
  última atividade, com a contagem de cada um.
- **Projeto**: busca no topo do menu e os projetos com mais conversas primeiro. Com um
  projeto escolhido, o menu oferece mover todas as conversas dele para a lixeira.
- **Ordenar**: mais recentes, mais antigas, nome ou mais mensagens.

Com qualquer filtro ativo, aparece embaixo uma etiqueta para cada um (`7 dias ✕`,
`codesdevs ✕`, a busca digitada…). O **✕** remove só aquele filtro e **Limpar**
remove todos.

## Exclusão

Nada é apagado de verdade:

1. um JSON com metadados, transcrição e o que for preciso para restaurar vai para a
   lixeira (`<lixeira>/<app>/`, veja acima): o caminho original do arquivo
   (Claude Code, Codex, Antigravity) e as linhas apagadas do banco (OpenCode,
   Goose, índice do Antigravity);
2. o arquivo/registro original é movido ou removido.

Para recuperar, use **Restaurar** na **Lixeira** do app. Para apagar de vez, use
**Apagar de vez** ou **Esvaziar** na Lixeira.
Feche o app original antes de excluir — com ele aberto a sessão pode continuar na UI.

## Excluir várias

Clique em **Selecionar** no topo da lista, marque as conversas e use **Excluir**.
**Todas** marca as conversas visíveis, **Limpar** desmarca e `Esc` sai do modo.
A confirmação lista o que será movido antes de qualquer coisa.

A tecla `Delete` também funciona: no modo normal abre a confirmação da conversa
aberta; no modo de seleção, das conversas marcadas. Com a confirmação aberta,
`Enter` move para a lixeira e `Esc` cancela. O ícone de lixeira também aparece
no lado direito de cada linha da lista.

## Lixeira

O botão **Lixeira**, ao lado de **Selecionar**, abre as conversas excluídas com a
transcrição salva, o app, o projeto e a data da exclusão. Clicar em uma delas mostra
o texto; **Restaurar** devolve a conversa ao app de origem, **Apagar de vez** remove
só aquela, e **Esvaziar** remove todas de uma vez. Apagar e esvaziar pedem confirmação.

A restauração reinsere as linhas no banco e move o arquivo de volta ao caminho
original, e só tira a conversa da lixeira se tudo der certo. Ela recusa se já houver
um arquivo no lugar ou se a conversa foi para a lixeira antes desta versão; nesses
casos o JSON continua lá para recuperar à mão. Feche o app de origem antes de
restaurar. O caminho da pasta aparece no topo da Lixeira.

## Estado

MVP. Escopo atual: listar, filtrar por app, projeto e texto, ver transcrição, copiar o comando de reabertura, excluir uma ou várias.

## Estrutura

```
src/
├── main.rs          # inicia o app
├── essentials.rs    # catálogo da aba Essenciais
├── cli.rs           # --list, --dump, --help e --version
├── app.rs           # estado do app, recarga, índice da busca, teclado
├── filters.rs       # período e ordenação
├── search.rs        # casamento da busca e destaque
├── export.rs        # salvar conversa em Markdown
├── model.rs         # Session, Message, Source, Role, Markdown, grupos por data
├── settings.rs      # preferências salvas
├── theme.rs         # cores, fontes e temas claro/escuro
├── ui/              # um arquivo por parte da janela
│   ├── header.rs    # cabeçalho, logo, seletor de tema
│   ├── list.rs      # busca, filtros e lista de conversas
│   ├── detail.rs    # conversa aberta e transcrição
│   ├── trash.rs     # tela da lixeira
│   ├── modals.rs    # confirmações e ajuda
│   └── widgets.rs   # peças visuais pequenas
└── sources/         # um leitor por app: listar, detalhar, mover p/ lixeira
    ├── mod.rs       # junta todos os apps
    ├── trash.rs     # snapshot, apagar de vez e restaurar
    ├── util.rs      # utilidades comuns
    └── opencode.rs, claude.rs, codex.rs, goose.rs, antigravity.rs
```

## Licença

Distribuído sob a licença MIT. Veja [LICENSE](LICENSE).
