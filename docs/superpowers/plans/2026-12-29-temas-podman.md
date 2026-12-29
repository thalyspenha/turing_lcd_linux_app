# Temas do Podman: plano de implementação

> **Para agentes:** use superpowers:executing-plans. Uma tarefa por vez, com o OK do usuário entre elas, conforme o [AGENTS.md](../../../AGENTS.md). Só faça commit se o usuário pedir. Cada tarefa termina com as verificações do [fluxo](../../fluxo.md) e a atualização da [retomada](../../tarefas.md#retomada).

**Objetivo:** ver no LCD a saúde e o consumo dos contêineres. **Design:** [2026-12-29-tema-podman-design.md](../specs/2026-12-29-tema-podman-design.md).

**Restrições:** nenhuma dependência nova; `display.rs` e `partial.rs` não mudam; o app só lê, nunca altera contêineres; os testes automáticos não chamam o Podman real.

## T52: Coleta (autorizada em 29/12/2026)

Criar `src/podman.rs` e declarar em `src/lib.rs`.

- `State`: `Crashed(i64)`, `Unhealthy`, `Running`, `Stopped`. `Container`: `id`, `name`, `state`, `cpu: Option<f64>`, `memory: Option<u64>`.
- `Podman`, o que o desenho recebe: `Waiting`, `Missing`, `Silent` ou `Ready(Vec<Container>)`, já em ordem.
- `Reader` guarda o tempo de CPU anterior. `Watcher` lê a cada 5 s, com `set(active)` e `latest()`. `read()` faz duas leituras para a CLI.
- O comando é um parâmetro, para os testes usarem respostas gravadas.
- [x] Testes: estados, parada manual com 137, falta de memória, infra escondida, CPU por diferença, contêiner reiniciado, ordem, resposta inválida e 30 s sem leitura.
- [x] Testes da thread: inativa não pergunta, fechar não espera, comando lento é encerrado.
- [x] Teste à parte (`--ignored`) com o Podman real, só leitura.
- [ ] Conferir a versão final com contêineres reais em cada estado. Só foi lida com o Podman vazio.

## T53: Tema Focas (espera o OK depois da T52)

Criar `src/panel/focas.rs`. Registrar em `panel.rs`, `palette.rs`, `main.rs`, `gui/src/preview.rs` e `gui/src/ui.rs`.

- [x] Testes do desenho: cada estado, nome longo, "e mais N", vazio, sem Podman e sem resposta.
- [x] CLI (`--theme focas`) e janela com miniatura. A leitura só roda com o tema no LCD ou a janela aberta.
- [x] Prévias conferidas por imagem e roteiro para o LCD.
- [x] Aprovação do usuário no LCD, em 29/12/2026.

## T54: Quadro de luz (espera a aprovação do Focas no LCD)

- [x] [Design curto](../specs/2026-12-29-tema-quadro-design.md), aprovação e o tema, sobre a mesma coleta.
- [x] Instalado pelo usuário em 29/12/2026, que pediu o commit sem descrever o que viu no LCD.
