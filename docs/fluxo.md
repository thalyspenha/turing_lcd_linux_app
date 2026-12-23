# Como trabalhar em uma tarefa

1. Leia o [AGENTS.md](../AGENTS.md) e a [retomada](tarefas.md#retomada). Confira o ID, a aprovação e as dependências. Execute uma tarefa por vez. Ao terminar, aguarde o OK do usuário antes de iniciar a próxima.
2. Escreva o resultado esperado em uma frase. Se houver duas mudanças que podem ser verificadas separadamente, dê um ID a cada uma.
5. O projeto usa git, na branch `main`. Antes de uma mudança grande, confira com `git status` se o trabalho anterior já está em um commit.
4. Verifique o resultado e anote o que foi testado. Se faltar uma validação necessária, deixe a tarefa aberta e descreva o que falta.
5. O projeto não usa git. Antes de uma mudança grande, copie `src/`, `gui/`, `tests/` e `docs/` para uma pasta temporária, mantendo a estrutura.
6. Ao concluir, mova o ID para a tabela de concluídos com uma evidência curta. Atualize a retomada conforme a lista abaixo. Revise o README se mudou o uso do aplicativo.

## Passagem para a próxima sessão

Edite o bloco **Retomada** no início de [tarefas.md](tarefas.md#retomada). Substitua o resumo anterior e mantenha o histórico na tabela de concluídos.

- Atualize a data, o ciclo e a contagem. Confira se cada ID aparece em uma única tabela.
- Informe a última entrega, a tarefa em andamento ou pausada e o próximo passo. Registre se o usuário já autorizou esse passo.
- Aponte os arquivos e funções relevantes. Se houve interrupção, indique a última alteração e o teste que ainda falta executar.
- Registre resultados e limites da validação. Uma porta ausente na sessão de desenvolvimento pode estar acessível no PC do usuário.
- Se o ciclo terminar, indique que a próxima etapa depende de planejamento com o usuário.

## Verificação

Para mudanças em Rust, use os comandos abaixo na raiz do projeto. O [README](../README.md) explica como configurar o Cargo neste PC.

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

Para conferir a janela sem abrir uma sessão gráfica, execute na raiz do projeto os testes do egui e o Clippy do pacote gráfico.

```sh
cargo fmt --manifest-path gui/Cargo.toml --check
cargo test --locked --manifest-path gui/Cargo.toml --release --target-dir target
cargo clippy --locked --manifest-path gui/Cargo.toml --release --target-dir target --all-targets -- -D warnings
```

Ao adicionar uma dependência no crate raiz, atualize também o lockfile da GUI com `./bin/build` ou `cargo update -p turing --manifest-path gui/Cargo.toml`. Sem isso, os testes da GUI com `--locked` falham antes de rodar. Confira se a linha `test result` da GUI aparece na saída.

Para testar apenas o comando de prévia, use `cargo test --test preview`. O teste cria e remove sua própria pasta temporária.

**Mudança na janela** — Verifique a janela em tamanho normal e reduzido, com a tela USB indisponível. Se a tarefa incluir emissão de dados, teste também a porta ocupada. Registre separadamente o que foi observado na janela, no pseudoterminal e no LCD. Passe pelas três abas e confira que trocar de aba não muda a prévia.

Ao abrir a janela para testes automáticos, use um `XDG_CONFIG_HOME` temporário com **caminho absoluto**. Um caminho relativo é ignorado, e a janela grava em `~/.config/turing/config.toml`, a configuração real do usuário. Isso aconteceu na T34. Não clique em **Iniciar** nesses testes, porque a porta da tela é a verdadeira.

**Mudança visual no painel** — Gere uma prévia em um arquivo novo e examine as margens, o contraste, os números com três dígitos e a ausência de sensores.

```sh
cargo run -- preview "$(mktemp -d)/painel.png"
```

**Tema novo** — Mostre um desenho ao usuário antes de escrever o código. Depois, crie o arquivo em `src/panel/` e inclua o tema em `Theme` ([palette.rs](../src/palette.rs)), `draw_theme` ([panel.rs](../src/panel.rs)), `PANELS` ([preview.rs](../gui/src/preview.rs)), `description` ([ui.rs](../gui/src/ui.rs)), na ajuda da CLI e no README. O compilador aponta parte desses lugares, mas não `PANELS`, `Theme::ALL` nem a ajuda. Se o tema for horizontal, inclua-o em `Theme::landscape`. Se as métricas mudarem a cada segundo, inclua-o também em `panels_are_updated_exactly_with_few_bytes`. Os testes do desenho devem passar por `draw_theme`, porque a trava dele evita letras diferentes em testes simultâneos. O módulo `probe` de `panel.rs` tem as funções comuns.

**Mudança nos temas de uso** — Teste com `HOME` temporário, sem os registros reais. Não rode `turing claude ativar` com o `HOME` do usuário: ele muda a configuração do Claude Code, e essa decisão é do usuário. Para conferir os totais, compare com uma soma independente dos mesmos registros. Os limites devem bater com o `/usage` do Claude Code e o `/status` do Codex.

```sh
cargo test --locked --lib usage
cargo test --locked --lib claude
HOME="$(mktemp -d)" ./target/release/turing preview --theme ampulhetas "$(mktemp -d)/vazio.png"
```

**Mudança na imagem própria** — Rode `cargo test --locked picture` e gere uma prévia com uma foto real e outra de celular, para conferir o corte e a rotação. Os testes criam as imagens em pastas temporárias. Não guarde fotos do usuário no projeto.

```sh
cargo run --release -- preview --image foto.jpg "$(mktemp -d)/imagem.png"
```

**Mudança no tema Sprite** — Rode `cargo test --locked --lib` e gere uma prévia. No LCD, o teste de referência dura 60 segundos, com carga de CPU no meio para passar pelos três estados.

```sh
cargo run --release -- preview --theme sprite "$(mktemp -d)/sprite.png"
./target/release/turing run --theme sprite
```

O resumo mostrado ao encerrar mede só o envio. Ele não prova que a imagem está certa, então peça ao usuário para olhar a tela ou mandar foto. A [seção de sincronia](arquitetura.md#sincronia-do-lcd) explica como saber se o LCD ainda está ouvindo.

**Mudança no ritmo ou no envio dos temas com relógio** — Rode `cargo test --locked --lib` e os testes da GUI. `panels_are_updated_exactly_with_few_bytes` compara os pedaços com o quadro inteiro, e `panels_tick_every_second_and_send_only_what_changed` mede o ritmo. No LCD, observe o relógio por um minuto e procure restos de números. Um erro de envio agora pode ficar na tela até a próxima troca de tema ou reinício, porque o quadro inteiro não é mais repetido.

**Mudança na comunicação** — Confira os bytes no pseudoterminal. Quando a tarefa depender da tela física, encerre outros monitores que usam a mesma porta e teste um quadro antes de iniciar o modo contínuo.

```sh
cargo run -- detect
cargo run -- once
```

Se o ambiente só enxergar a tela pelo sysfs, registre a limitação. O teste simulado verifica os bytes, mas não como eles se dividem em pacotes USB, e isso muda o que o LCD mostra. A confirmação visual precisa da tela conectada.

**Mudança de documentação** — Confira os links relativos, os IDs e as dependências. Compare os exemplos de uso atual com `turing --help`.

## Modelo para detalhar a próxima tarefa

```md
### TXX · Verbo e resultado

**Objetivo** — O que muda para quem usa ou mantém o projeto?

**Escopo** — Qual parte do código muda? O que fica para outro ID?

- [ ] Comportamento esperado em um caso comum.
- [ ] Comportamento esperado em um caso limite.

**Verificação** — Comando, teste ou observação que comprova o resultado.
```
