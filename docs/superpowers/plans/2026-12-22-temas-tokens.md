# Temas Ampulhetas e Cupom: plano de implementação

> **Para agentes:** use superpowers:executing-plans. Uma tarefa por vez, com o OK do usuário entre elas, conforme o [AGENTS.md](../../../AGENTS.md). O projeto não usa git, então não há commits. Antes de cada tarefa, copie `src/`, `gui/`, `tests/` e `docs/` para uma pasta temporária. Cada tarefa termina com a verificação completa do [fluxo](../../fluxo.md) e a atualização da [retomada](../../tarefas.md#retomada).

**Objetivo:** dois temas que mostram no LCD os limites e os tokens de hoje do Claude e do Codex.

**Arquitetura:** `src/usage.rs` lê os registros locais e entrega um `Usage` pronto. Uma thread (`Watcher`) o renova a cada 10 s. Cada tema é um arquivo em `src/panel/` que só desenha.

**Tecnologias:** Rust 2024, Cairo, `serde_json` 1.

**Design:** [2026-12-22-temas-tokens-design.md](../specs/2026-12-22-temas-tokens-design.md)

## Restrições gerais

- Sem internet e sem ler credenciais. Nenhuma mudança em `src/display.rs` e `src/partial.rs`.
- Só a thread do `Watcher` lê os registros. O desenho nunca espera por ela.
- Os testes usam pastas temporárias e dados fixos, nunca o uso real.
- Só o usuário ativa a coleta no `~/.claude/settings.json` real.
- Textos em português do Brasil.

## Pontos de atenção na revisão

1. **Linha gravada pela metade:** é lida quando ficar completa, sem perder nem repetir tokens. T40, `half_written_line_waits_for_its_end`.
2. **Virada da meia-noite com o app aberto:** "hoje" recomeça do zero. T40, `midnight_restarts_the_day`.
3. **Nada instalado:** sem as pastas do Claude ou do Codex, os temas mostram `--` e 0. T40, `missing_folders_give_empty_accounts`.
4. **Limite renovado sem uso novo:** volta a 0% usado. T40, `limit_resets_when_its_time_passes`.
5. **`settings.json` inválido ou com outra barra:** o comando recusa e não altera o arquivo. T42, `activation_refuses_what_it_cannot_keep`.

---

### T40: Leitura do uso

**Arquivos:** criar `src/usage.rs`. Modificar `src/lib.rs`, `Cargo.toml` e os dois lockfiles.

**Interfaces que produz:**
- `pub struct Limit { pub used: u64, pub resets_at: i64 }`, com `used_at(now: i64) -> u64` (0 após a volta) e `returns_at(now: i64) -> Option<i64>`.
- `pub struct Account { pub five_hours: Option<Limit>, pub week: Option<Limit>, pub read_at: Option<i64>, pub today: u64 }`, com `is_stale(now: i64) -> bool` (mais de 3600 s).
- `pub struct Usage { pub claude: Account, pub codex: Account }`. Os três derivam `Clone`, `Debug`, `Default` e `PartialEq`.
- `pub struct Folders { pub claude: PathBuf, pub codex: PathBuf, pub limits: PathBuf }`, com `from_env() -> Option<Folders>`. `limits` é o `claude.json` do Turing.
- `Reader::new(Folders)` e `Reader::read(&mut self, now: i64) -> Usage`.
- `Watcher::start(Folders) -> Watcher` e `Watcher::latest(&self) -> Usage`. A thread termina quando o `Watcher` é descartado.
- `claude.json`: `{"read_at": i64, "five_hour": {"used_percentage": n, "resets_at": n}, "seven_day": {…}}`. As janelas podem faltar.

**Passos:**
- [x] Testes, com pasta temporária: `claude_counts_each_answer_once` (duas linhas do mesmo id e uma de ontem), `codex_adds_what_grew_today` (sessão iniciada ontem), `codex_uses_the_newest_limits`, `claude_limits_come_from_the_status_file` e os quatro citados acima para a T40.
- [x] Confirme que falham, implemente e confirme que passam.
- [x] Compare os totais reais do dia com uma soma independente em Python.

### T41: Tema Ampulhetas

**Arquivos:** criar `src/panel/ampulhetas.rs`. Modificar `src/panel.rs`, `src/palette.rs`, `src/main.rs`, `gui/src/preview.rs`, `gui/src/ui.rs`, `gui/src/config.rs`, `tests/preview.rs` e o README.

**Interfaces:**
- Consome `Usage` e `Watcher` (T40).
- `Theme::Ampulhetas`, nome `ampulhetas`, ao fim de `Theme::ALL` e de `PANELS`.
- `panel::draw_theme(stats: &Stats, usage: &Usage, now: i64, theme: Theme)`. Os temas atuais ignoram `usage` e `now`.
- `ampulhetas::draw(clock: &str, usage: &Usage, now: i64)`. Usa os cinco primeiros caracteres do relógio.
- Em `usage.rs`: `short_tokens(u64) -> String` (`2,2 mi`, `312 mil`, `0`), `date(now) -> String` (`22 dez`), `time(at) -> String` (`18:00`).

**Passos:**
- [x] Testes de formato para as três funções, com 0, 999, 312480, 999999 e 2220187.
- [x] Testes do desenho: mais uso deixa menos areia em cima; com 10% restantes a areia é `#ff4d5e`; sem dados não há areia; só o relógio, a areia e os textos mudam entre dois quadros.
- [x] Traduza a função `areia` dos desenhos para o Cairo. Compare a prévia com o desenho.
- [x] CLI: `preview` e `once` leem o uso uma vez com `Reader`; `run` usa `Watcher`. Só o fazem nos temas de uso.
- [x] Janela: `Watcher` na thread de envio, miniatura e descrição "Quanto resta do Claude e do Codex.".
- [x] Roteiro no LCD com o usuário: degradê, texto pequeno e relógio por um minuto.

### T42: Percentuais do Claude

**Arquivos:** criar `src/claude.rs`. Modificar `src/main.rs`, `src/lib.rs`, `bin/install` e o README.

**Interfaces:** `activate(settings: &Path, exe: &Path) -> Result<(), String>`, `deactivate(settings: &Path) -> Result<(), String>` e `bar(input: &str, limits: &Path, now: i64) -> String`.

**Passos:**
- [x] `bar_saves_limits_and_prints_them`: com 68 e 41, devolve `5 h 68% | semana 41%` e grava o `claude.json` por arquivo temporário renomeado.
- [x] `bar_keeps_old_limits_when_none_come`.
- [x] `activation_keeps_the_other_settings`: cópia em `settings.json.turing-backup`; chamar de novo não muda nada; `deactivate` remove só a nossa barra.
- [x] `activation_refuses_what_it_cannot_keep`: JSON inválido e barra de outro programa.
- [x] `turing claude ativar|desativar|barra`, com o caminho absoluto do executável. O `bin/install` informa o comando.
- [x] O usuário ativa e compara com o `/usage`.

### T43: Tema Cupom

**Arquivos:** criar `src/panel/cupom.rs`. Modificar os mesmos pontos de tema da T41.

**Interfaces:** `Theme::Cupom`, nome `cupom`; `cupom::draw(clock: &str, usage: &Usage, now: i64)`; `stamp(usage: &Usage, now: i64) -> Option<Stamp>`, com `enum Stamp { Balance, Attention, Ending }`; `grouped(u64) -> String` (`2.220.187`).

**Passos:**
- [x] Testes do carimbo com o pior limite em 69, 70, 89, 90 e sem limites; testes de `grouped` com 0, 999, 1000 e 2220187.
- [x] Testes do desenho: a barra acompanha o uso e fica vermelha a partir de 90%.
- [x] Traduza a função `cupom` dos desenhos, inclua nas listas de temas e faça o roteiro no LCD.
