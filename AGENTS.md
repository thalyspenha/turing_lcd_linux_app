# Turing para Omarchy

**Comece pelo [ponto de retomada](docs/tarefas.md#retomada)**. Ele reúne o último resultado, a próxima tarefa, o estado da aprovação e as verificações pendentes. Mantenha o progresso somente ali e na fila do mesmo arquivo.

## Como trabalhar com o usuário

- Converse em português do Brasil. Trabalhe em uma tarefa pequena por vez.
- Confira a mensagem mais recente do usuário. Se ela autorizar a tarefa indicada, prossiga sem pedir o mesmo OK de novo. Uma solicitação de revisão, diagnóstico ou atualização das docs não autoriza avançar na fila.
- Se a tarefa aguarda aprovação, apresente o próximo passo e espere o OK. Ao concluir uma entrega, pare antes de começar a seguinte.
- Se a sessão foi interrompida, confira o que já existe nos arquivos antes de retomar. Preserve alterações e capturas do usuário.

## Onde procurar

- [README](README.md) explica como compilar, abrir a janela e usar a CLI.
- [Arquitetura](docs/arquitetura.md) mapeia os módulos compartilhados, a interface e a comunicação com a tela.
- [Fluxo](docs/fluxo.md) reúne os comandos de teste e as instruções para encerrar a sessão.
- [docs/superpowers](docs/superpowers) guarda os designs aprovados (`specs/`) e os planos com arquivos, assinaturas e testes por tarefa (`plans/`). A fila em `tarefas.md` aponta para eles.

Há dois manifestos Cargo. Os testes da raiz não executam os testes de `gui/`. Use `./bin/build` para gerar os dois executáveis no mesmo diretório.

A prévia deve funcionar sem USB. Somente a thread de envio escreve na porta. Preserve a conclusão de cada quadro antes de parar, fechar ou aplicar ajustes. Escreva o cabeçalho de cada imagem separado dos pixels, conforme a [sincronia do LCD](docs/arquitetura.md#sincronia-do-lcd). Diferencie o que foi testado em memória, no pseudoterminal, na janela e no LCD físico.

## Antes de encerrar

Atualize a [retomada](docs/tarefas.md#retomada) quando o estado do trabalho mudar, inclusive em caso de pausa ou bloqueio. Registre o que falta com precisão suficiente para continuar sem o histórico da conversa.
