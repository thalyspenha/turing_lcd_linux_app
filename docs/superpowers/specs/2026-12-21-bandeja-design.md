# Iniciar na bandeja do sistema

Aprovado pelo usuário em 21/12/2026.

## Intenção

O usuário quer o LCD funcionando sem a janela do Turing ocupando a tela. Ao abrir, o app vai direto para a bandeja do sistema (a área de ícones do painel do KDE, ou a bandeja da Waybar no Omarchy) e já envia o painel salvo ao LCD. A janela só aparece quando ele pede.

## Comportamento

- O launcher abre o app só com o ícone na bandeja, sem janela. O envio começa sozinho com o tema, o brilho e a pausa salvos. Sem porta disponível, o ícone continua ali, e a falha aparece no menu e na janela, como acontece hoje com o botão Iniciar.
- Um clique no ícone abre a janela. Se ela já estiver aberta, o clique não faz nada além disso.
- O X da janela devolve o app para a bandeja sem parar o LCD.
- O menu do ícone tem **Abrir**, **Iniciar/Parar** (o rótulo segue o estado) e **Sair**. Sair termina o quadro em andamento antes de encerrar, como o fechamento atual.
- `turing-gui --janela` abre com a janela visível, como hoje, também com o ícone na bandeja. Nesse modo, o envio só começa com Iniciar, como antes.
- Continua fora a inicialização automática no login, por decisão do usuário.

## Restrições

- Deve funcionar no KDE (Fedora) e no Omarchy. Use o padrão StatusNotifierItem do freedesktop pelo D-Bus, sem recursos exclusivos de um desktop.
- No Wayland, o winit 0.30 não esconde a janela (`set_visible` é ignorado) e não a restaura depois de minimizada. Esconder significa destruir a janela. O eframe 0.31, com `run_and_return: true`, reutiliza o mesmo event loop em chamadas seguidas de `run_native`.
- Só a thread de envio escreve na porta, e o quadro em andamento termina antes de parar, fechar ou sair (veja a [sincronia do LCD](../../arquitetura.md#sincronia-do-lcd)). Sem janela, nada pode bloquear a thread de envio, e as imagens da prévia não podem se acumular.
- A prévia continua funcionando sem USB.

## Abordagens consideradas

1. **Fechar e recriar a janela, com o envio vivo no processo (escolhida).** A thread de envio passa a existir fora da janela. Cada abertura chama `run_native` de novo e volta a ligar a interface ao envio. Funciona no Wayland e no X11.
2. **Minimizar em vez de esconder.** É simples, mas o Hyprland não tem minimizar, e o winit não restaura a janela no Wayland. Descartada.
3. **Processo separado para o envio, com a janela como cliente.** O isolamento é melhor, mas exige um protocolo entre processos e reescreve a arquitetura. Descartada por ser grande demais para o ganho.

## Decisões do usuário

- O app abre na bandeja e começa a enviar sozinho.
- O clique no ícone abre a janela, e o X volta para a bandeja.
- O menu tem Abrir, Iniciar/Parar e Sair.
- `--janela` abre como hoje.

## Decisões minhas, para o usuário conferir

- **Uma instância só.** Se o launcher for aberto de novo com o app na bandeja, a segunda execução pede à primeira que abra a janela e termina. Sem isso, as duas disputariam a porta. Ela pode reservar um nome no D-Bus, por exemplo.
- O ícone da bandeja usa o nome `turing`, o mesmo que o `bin/install` instala.
- A janela reaberta mostra a aba e os controles do estado atual, não os da preferência salva.

## Para quem for implementar

- A escolha da biblioteca da bandeja (por exemplo `ksni`, em Rust puro com D-Bus, sem GTK), confirmada contra a versão atual.
- Como a thread de envio pede repintura a uma janela que pode não existir. Hoje ela guarda um `egui::Context` fixo.
- Como as texturas da prévia, que pertencem ao contexto de uma janela, são recriadas na janela seguinte.
- O jeito de levar os comandos da bandeja até o loop principal.
- O AppImage e o `.desktop` do `bin/install` continuam abrindo o app no modo bandeja.
