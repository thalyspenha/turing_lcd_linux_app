# Tarefas do Turing

## Retomada

**22/12/2026 · Temas de tokens (T40 a T43) e horizontais (T44 e T45) concluídos · Sem tarefa definida**

| Situação | Detalhes |
| --- | --- |
| Última entrega | Quatro temas novos, todos aprovados pelo usuário no LCD em 22/12/2026. **Ampulhetas** mostra quanto resta dos limites do Claude e do Codex, e **Cupom**, quanto foi usado (T40 a T43). **Cassete** e **Planta** são horizontais e mostram CPU, GPU e RAM (T44 e T45). O usuário ativou a coleta dos limites do Claude no Claude Code. O `~/.local` está atualizado, com oito temas. O AppImage continua anterior ao Sprite. A entrega anterior foi a [bandeja do sistema](#bandeja-do-sistema), T37 a T39. |
| Em andamento | Nada. |
| Próxima | Nenhuma tarefa definida. Pendências conhecidas, sem pedido do usuário: gerar o AppImage com `./bin/appimage` (precisa de Docker); investigar `thumbnails_share_one_sample_and_switch_the_preview_at_once`, que falha neste Fedora desde antes da T37; deixar mais robusto `interval_changes_during_transmission_and_stop_interrupts_the_pause`, que às vezes falha, mesmo sozinho (1 vez em 5 em 22/12/2026). Pela leitura do código, se a virada do segundo cai durante o primeiro envio, `next_frame` já passou, o comando `Interval` não o adia e sai uma atualização a mais. Não comece nenhuma sem o OK do usuário. |
| Verificação mais recente | T45, em 22/12/2026. Formatação e Clippy aprovados nos dois manifestos, e `./bin/build` concluído. Raiz: 119 testes aprovados. GUI: 83 de 85 aprovados, um ignorado e uma falha, a das miniaturas, listada nas pendências. Os executáveis em `~/.local/bin` são iguais aos compilados. Os oito temas juntos levam 4 ms para desenhar na versão otimizada. A aba Temas com oito cartões foi testada em memória, em dez tamanhos de janela, e não foi vista numa janela real durante o desenvolvimento. |
| Validação física | Em 22/12/2026, o usuário rodou cada tema novo com `turing run` no LCD e respondeu "ficou bom" para Ampulhetas, Cupom, Cassete e Planta. Depois de ativar a coleta, confirmou que os percentuais do Claude apareceram certos. Não houve foto. Em 21/12/2026, o usuário respondeu "deu tudo certo" ao roteiro da bandeja no LCD: abrir pelo launcher com o LCD começando sozinho e sem janela, voltar sozinho depois de sair e entrar na sessão, abrir e fechar a janela pelo X três vezes durante o envio, Parar e Iniciar pelo menu, abrir o launcher de novo com o app aberto, Sair durante o envio e a falha de porta ocupada no menu. Não houve foto. Em 18/12/2026, o usuário respondeu "tudo certo" ao roteiro da T36: relógio e métricas a cada segundo nos três temas, sem listras nem restos de números. Não houve foto. Em 18/12/2026, o usuário respondeu "tudo certo" ao roteiro da selva: cores no brilho de uso, leitura dos números, os três estados e a troca de temas. Não houve foto. Em 18/12/2026, o usuário respondeu "tudo certo" ao roteiro das abas e do Batman: passar pelas abas, enviar o Batman com a tela girada, trocar de tema e mudar o brilho durante o envio. Não houve print. Em 18/12/2026, o usuário respondeu "tudo certo" ao roteiro da T32: Sprite pela janela no LCD, troca entre os itens, brilho, janela fora de vista, parar, fechar e reabrir. Em 18/12/2026, o usuário viu a animação do Sprite no LCD, ainda com relógio, e respondeu "tudo certo". Em 18/12/2026, o usuário respondeu "tudo ok" ao roteiro da T25: escolher a imagem, deixar a janela em outra área de trabalho, enviar a foto ao LCD e alternar com o Terminal. Não houve print. Em 17/12/2026, confirmou o LCD com iniciar, parar, brilho, pausa e troca de tema pela GUI, as preferências salvas e o launcher. O alinhamento do texto do botão Iniciar/Parar ficou como está, por decisão do usuário |

### Onde continuar após o OK

1. Defina a próxima tarefa com o usuário. As [ideias para ciclos futuros](#ideias-para-ciclos-futuros) estão sem ordem decidida. A inicialização automática já existe desde a T39.
2. Em 21/12/2026, o usuário decidiu ficar no **Fedora 45 com KDE Plasma (Wayland)** e deixar o Omarchy de lado. As mudanças só precisam funcionar ali. Prefira padrões freedesktop, que o KDE segue. O nome do projeto e as cores do tema Omarchy continuam como estão. No Fedora, a porta pertence ao grupo `dialout`, e a regra udev do projeto (`./bin/install --udev`) dispensa o grupo. A compilação, os testes e a instalação funcionaram no Fedora em 21/12/2026, com o Rust do sistema e os pacotes `rustfmt` e `clippy`. Em 21/12/2026, já no Fedora 45, o usuário entrou no `dialout`, mas a sessão aberta não tinha o grupo e a porta recusou a conexão. Com `sg dialout`, `/dev/ttyACM0` abriu para leitura e escrita. A solução é sair e entrar de novo na sessão ou usar a regra udev.
3. Antes de mexer no envio ao LCD, leia a [seção de sincronia](arquitetura.md#sincronia-do-lcd). A folha de sprites está em `~/Downloads/donkey-kong-4.png` e não deve entrar no projeto. Em 21/12/2026, o usuário apagou e baixou de novo a folha (1510 × 2588, SHA-256 `94a988f4…5a55d60`). O `recortar_folha` compilado gerou dela os mesmos tamanhos registrados na T28, e as figuras foram conferidas por imagem. Em 22/12/2026, `~/.config/turing/sprites` já existia com os desenhos, e a prévia do Sprite funcionou.
4. Arrastar e soltar só funciona no X11, porque o winit 0.30 não implementa isso no Wayland. O eframe 0.38 ainda usa o winit 0.30. Reavalie quando ele mudar de versão.
5. Ao adicionar uma dependência no crate raiz, rode `./bin/build` ou `cargo update -p turing --manifest-path gui/Cargo.toml` para atualizar o `gui/Cargo.lock`. Sem isso, os testes da GUI com `--locked` falham.
6. O launcher abre a versão de `~/.local/bin`. Depois de mudar o código e receber a aprovação, rode `./bin/install`.
7. Para atualizar o AppImage, rode `./bin/appimage` depois de mudar o código.

**Velocidade medida no LCD** — Em 17/12/2026, `turing once --image` levou 2,42 s em três execuções, contando abertura, inicialização e um quadro de 307.200 bytes. Não há esperas no código de `display.rs`. Um GIF animado em tela inteira daria menos de 0,5 quadro por segundo. Para animação, o caminho é enviar só a região que muda, já que o cabeçalho do bitmap aceita coordenadas. Foi o que o tema Sprite fez depois.

**Envio parcial medido no LCD** — Em 18/12/2026, a pedido do usuário, o experimento [teste_parcial.rs](../examples/teste_parcial.rs) enviou retângulos pequenos com um quadrado em movimento. Resultado: 64 × 64 a 15,6 quadros/s, 96 × 96 a 6,9 e 128 × 128 a 3,9, sempre perto de 128 KB/s. Com quatro barras de 280 × 20 por segundo, o 96 × 96 caiu para 4,8 quadros/s, com intervalo máximo de 496 ms, porque as barras foram enviadas juntas. O usuário observou o LCD e não viu listras, rastro nem o redesenho de cima para baixo, e achou aceitável o movimento em 96 × 96. O experimento ainda mandava o cabeçalho junto dos pixels, o que deslocava a imagem sem que ninguém notasse. Isso foi corrigido na T30, nele também. Rode de novo com `cargo run --release --example teste_parcial`.

**Atenção ao hardware** — Houve relato de listras ao trocar de tema. Foi possível reproduzir uma transmissão interrompida no pseudoterminal. A causa dessas listras continua sem confirmação. A faixa de lixo vista na T30 foi outro defeito, já corrigido e explicado na [sincronia do LCD](arquitetura.md#sincronia-do-lcd). Preserve a espera pelo fim do quadro descrita na [arquitetura](arquitetura.md).

## Ciclo 2 — Interface gráfica e personalização

Consulte o [README](../README.md) para usar as funcionalidades disponíveis e o [fluxo de trabalho](fluxo.md) para verificar a entrega. Trabalhamos em uma tarefa por vez, com aprovação do usuário entre elas.

### Fila do ciclo 2

As 11 tarefas originais estão em [Concluído](#concluído). O usuário pediu imagens próprias antes do ciclo 3. Os detalhes de cada tarefa estão no [plano](superpowers/plans/2026-12-17-imagem-propria.md).

A fila está vazia.

### Cuidados com a tela

- A prévia funciona sem conexão. Somente a ação de iniciar o envio reserva a porta.
- Uma única rotina escreve na serial. Alterações de brilho e tema aguardam o fim do quadro atual.
- Ao mudar o envio, simular uma interrupção durante um quadro. Conferir os seis bytes de cabeçalho e os 307.200 bytes de pixels antes do próximo comando. Na tela física, alternar os temas e observar se surgem listras. A causa das listras relatadas no primeiro ciclo continua sem confirmação.

## Sprite reativo

Personagem 16-bit que reage à CPU. Uma tarefa por vez, com aprovação do usuário entre elas.

A fila está vazia. As seis tarefas estão em [Concluído](#concluído), com o [design](superpowers/specs/2026-12-18-sprite-reativo-design.md) e o [plano](superpowers/plans/2026-12-18-sprite-reativo.md).

## Batman, janela em abas, selva e relógio

Pedidos avulsos do usuário, feitos em 18/12/2026 depois do sprite. A fila está vazia. A T33, a T34, a T35, que redesenhou o Sprite, e a T36, que corrigiu o ritmo do relógio e das métricas, estão em [Concluído](#concluído).

## Bandeja do sistema

Pedido do usuário em 21/12/2026: abrir o app na bandeja do painel do KDE, já enviando ao LCD. Veja o [design](superpowers/specs/2026-12-21-bandeja-design.md) e o [plano](superpowers/plans/2026-12-21-bandeja.md). A fila está vazia. A T37, a T38 e a T39 estão em [Concluído](#concluído). Duas mudanças em relação ao plano: o eframe foi atualizado para 0.38, com o laço do winit no `main` em vez de `run_and_return`, e a inicialização automática entrou na T39 a pedido do usuário.

## Temas de uso de tokens

Pedido do usuário em 22/12/2026. Uma tarefa por vez, com aprovação entre elas. Os passos estão no [plano](superpowers/plans/2026-12-22-temas-tokens.md). As quatro tarefas, T40 a T43, estão em [Concluído](#concluído).

A fila está vazia.

## Temas horizontais

Escolhidos pelo usuário em 22/12/2026. Uma tarefa por vez, com aprovação no LCD entre elas. Veja o [design](superpowers/specs/2026-12-22-temas-horizontais-design.md).

A fila está vazia. A T44 e a T45 estão em [Concluído](#concluído).

## Ideias para ciclos futuros

- **Ciclo 3 — Temas** · Entregues: Batman (T33), Ampulhetas, Cupom, Cassete e Planta. Já desenhados e não escolhidos: [Partidas, Corrida, Fundo do mar e Horizonte](superpowers/specs/2026-12-22-temas-horizontais-desenhos.html), e [Duelo, Painel de carro e Tanques](superpowers/specs/2026-12-22-temas-tokens-desenhos.html). Ainda sem desenho: Cyberpunk, Matrix e um editor visual de painéis.
- **Ciclo 4 — Widgets** · Música em reprodução, GitHub, clima e rede. O mascote animado virou o tema Sprite.
- **Ciclo 5 — Integração** · Reconexão USB.

## Concluído

| ID | Entrega | Evidência |
| --- | --- | --- |
| T00 | Painel vertical com relógio, uptime, CPU, GPU e RAM, prévia PNG e envio serial | O usuário confirmou a exibição física. Os testes cobrem cálculo de CPU, inicialização serial e envio de um quadro. |
| T01 | Calcular o comando de brilho em [display.rs](../src/display.rs) | Testes em memória confirmaram os pacotes de 0%, 20%, 50% e 100% e a rejeição de 101 e 255 sem escrita. O teste serial confirmou os mesmos bytes de inicialização a 20%. |
| T02 | Aceitar `once --brightness N` | Sete testes passaram. O pacote de 15% foi verificado em memória e o padrão de 20% em pseudoterminal. O executável rejeitou texto, negativos, 101 e a opção sem valor. |
| T03 | Aceitar `run --brightness N` | Oito testes passaram. Os comandos compartilham a validação e o teste em memória confirmou um único comando de brilho para dois quadros. |
| T04 | Ajustar a pausa com `run --interval N` | Dez testes passaram. Cobrem o padrão de 1 segundo, intervalos positivos e as duas ordens das opções. O executável rejeitou zero, negativos, frações, texto e opções repetidas. |
| T05 | Testar a prévia pelo terminal | [Teste de integração](../tests/preview.rs) executou o binário sem USB, decodificou o PNG de 320 × 480 e confirmou que a segunda execução retornou código 1 e preservou todos os bytes. |
| T06 | Testar o painel sem sensores AMD | `cargo test amd_sensors` passou com diretório de sensores vazio e painel simulado. A prévia mostrou GPU com `--`, temperaturas em branco, CPU a 100% e RAM a 75%. |
| T07 | Separar a leitura da paleta do desenho | Quatro testes em [palette.rs](../src/palette.rs) verificaram temas claro, escuro, incompleto e ausente. A prévia manteve as cores do Omarchy. |
| T08 | Criar o tema Terminal para a prévia | Os testes de integração verificaram as cores de fundo do Terminal e do Omarchy, a seleção padrão e a rejeição de temas inválidos. As duas prévias foram conferidas em 320 × 480. |
| T09 | Selecionar o tema em `once` e `run` | O teste em memória confirmou o fundo Terminal em RGB565 nos dois comandos. O executável rejeitou temas desconhecidos antes de abrir a porta. O usuário relatou que a troca funcionou após aparecerem listras. |
| T10 | Melhorar o diagnóstico de porta ocupada | Duas aberturas independentes do mesmo pseudoterminal confirmaram o aviso com caminho e instruções. A primeira conexão continuou transmitindo e a porta pôde ser reaberta após o fechamento. |
| T11 | Criar a [janela principal](../gui/src/main.rs) em egui | O print do usuário confirmou a abertura. Testes do egui sem sessão gráfica verificaram três tamanhos e os comandos de fechar por clique e Q. Os 24 testes da CLI passaram sem sessão gráfica. |
| T12 | Aplicar as cores do Omarchy à janela | Testes do [tema da janela](../gui/src/theme.rs) verificaram a renderização clara e escura, contraste, arquivo ausente e troca da pasta de tema em tempo real. |
| T13 | Exibir a prévia em tempo real | [Testes da prévia](../gui/src/preview.rs) confirmaram o avanço do relógio sem USB, igualdade dos 153.600 pixels com o PNG e proporção de 2:3 em quatro tamanhos de janela. O print do usuário confirmou o painel centralizado. |
| T14 | Mostrar o estado da conexão USB | [Testes de detecção](../src/usb.rs) cobriram conexão, remoção e porta já reservada. A janela exibiu os três estados e o erro de detecção em quatro larguras simuladas. |
| T15 | Iniciar e parar o envio | Testes do egui e do pseudoterminal confirmaram os cliques, a prévia com porta ocupada, a nova tentativa e a conclusão do quadro ao parar ou fechar. Validação no LCD físico pendente. |
| T16 | Ajustar o brilho com um controle deslizante | O egui simulou o arraste antes e durante o envio. O pseudoterminal recebeu 15% na abertura e os comandos de 0% e 100% entre dois quadros completos. |
| T17 | Ajustar a pausa entre envios | Testes em memória confirmaram o padrão de 1 s e a rejeição de zero. No pseudoterminal, a pausa foi alterada para 3600 s durante o envio e não houve quadro em 1,5 s. Depois foi reduzida para 2 s, e o quadro seguinte chegou completo. **Parar** respondeu em menos de 500 ms durante a pausa longa. O egui simulou o arraste antes e durante o envio, sem chegar a zero. Validação no LCD físico pendente. |
| T18 | Selecionar temas por miniaturas | A thread entregou as duas imagens da mesma amostra, com o fundo Terminal correto e a mesma máscara de pixels de fundo. No pseudoterminal, o tema foi trocado no meio do primeiro quadro: esse quadro terminou em Omarchy e o seguinte chegou completo em Terminal, mesmo com pausa de 3600 s. O egui simulou cliques nas miniaturas em três tamanhos, parado e enviando, sem sobreposição com a prévia. A troca na prévia foi imediata. O print do usuário confirmou a janela com o envio ativo. Falta o relato do LCD físico. |
| T19 | Salvar preferências em TOML | [Testes de preferências](../gui/src/config.rs) em diretório temporário cobriram ida e volta com criação da pasta, arquivo ausente, TOML inválido, brilho 101 e -5, pausa 0 e 3600+1, tema desconhecido, arquivo parcial, chave extra, falha de gravação e caminho XDG. Um arquivo inválido só é sobrescrito depois de uma mudança. O teste da prévia confirmou que aplicar as preferências não abre a porta. O executável real avisou sobre o brilho 101 e manteve o arquivo. Reabertura com o usuário pendente. |
| T20 | Instalação padrão em qualquer distro | Redefinida pelo usuário: a integração exclusiva ao Omarchy virou instalação freedesktop. O [teste de instalação](../tests/install.rs) cobriu a instalação repetida em `HOME` com espaço, as permissões, o `Exec` absoluto e o `desktop-file-validate`, a desinstalação sem apagar outros atalhos, o executável ausente, a opção inválida e a regra udev. Os scripts rodaram no Debian 13 e no Alpine. Na máquina do usuário, `gtk-launch turing` abriu a janela com a classe `turing`. O usuário confirmou o launcher em 17/12/2026. |
| T21 | Empacotar como AppImage | A base mudou de Debian 11 para Ubuntu 22.04, porque o Debian 11 saiu de suporte e os pacotes de segurança deram 404. Os executáveis exigem no máximo GLIBC_2.35. O Debian 13 e o Fedora 41, ambos sem `libcairo`, rodaram `turing preview` com o `libcairo` incluído, e a janela parou só por falta de tela. A imagem de servidor `postgres:16` falhou por não ter fontconfig nem X11, que ficam a cargo do sistema. A janela abriu neste Omarchy. Os testes de instalação passaram a cobrir o modelo do `.desktop` e a recusa de caminhos com caracteres especiais. |
| T22 | Carregar e enquadrar a imagem | Oito testes em [picture.rs](../src/picture.rs): corte central horizontal e vertical, ampliação de 32 × 48, PNG transparente e semitransparente sobre preto, JPEG com EXIF 6 girado, JPEG com dados depois do fim aceito, foto de 4000 × 3000 e arquivo ausente, texto com extensão .jpg e JPEG truncado rejeitados com o nome do arquivo. |
| T23 | `--image` em `preview` e `once` | O teste `image_option_rules` cobriu nome com espaço, `--image` com `--theme` nas duas ordens, `--image` repetido e `run --image`. O teste `invalid_image_fails_before_the_port_is_touched` mostrou que o erro cita a imagem, sem chegar à porta. Nos testes de integração, a prévia de "foto com espaço.png" saiu azul nas bordas, com o vermelho cortado. Texto com extensão .jpg, arquivo ausente e conflito com `--theme` deram saída 1 sem criar o arquivo. `once --image` enviou 1 quadro completo ao LCD físico, com uma imagem gerada a pedido do usuário. |
| T24 | Imagem na thread de envio da janela | No pseudoterminal, a imagem vermelha chegou em um quadro completo e não houve bytes por 1,5 s. Mudar tema, pausa e brilho não a reenviou. A troca durante um quadro azul deixou o quadro terminar, e o vermelho veio inteiro em seguida. Voltar ao Terminal, voltar à imagem e reiniciar o envio geraram um quadro cada. Um `foto.jpg` com texto manteve a escolha anterior sem abrir a porta, e uma rejeição atrasada não desfez uma escolha mais nova. Com uma imagem de 4000 × 3000, `apply` e `update` retornaram em menos de 50 ms. Sem validação na janela real ou no LCD, que depende da T25. |
| T25 | Item Imagem, seletor e arrastar e soltar | O egui simulou cliques em três tamanhos de janela, com três miniaturas sem sobreposição, Pausa desativada no modo imagem e aviso visível. Um processo filho sem portal confirmou que a falha do seletor não é confundida com cancelamento. Num compositor invisível, o executável escolheu uma imagem, voltou ao painel e avisou sobre arquivo inválido e seletor ausente. O usuário relatou o aviso "não está respondendo" do Hyprland: a pilha mostrou `swap_buffers` esperando com vsync, e desligá-lo resolveu. O usuário confirmou o roteiro na janela real e no LCD em 18/12/2026. O arraste só existe no X11 e não foi testado com um arquivo real. |
| T26 | Salvar a imagem nas preferências e fechar | [Testes de preferências](../gui/src/config.rs) cobriram ida e volta de caminho com espaço, acento e aspas, `theme = "imagem"` sem caminho, foto ausente e foto rejeitada pela thread sem regravar o arquivo. Duas mutações na regra de rejeição foram detectadas. O executável e o AppImage foram exercitados num compositor invisível. `./bin/install` atualizou `~/.local/bin` e `./bin/appimage` gerou o arquivo com GLIBC_2.35 no máximo. O seletor real dentro do AppImage não foi testado. |
| T27 | Envio por partes | Oito testes em [partial.rs](../src/partial.rs): tela inteira no início e após `reset`, retângulo que cobre a posição antiga e a nova e contornos irregulares, limite de 6 KB por quadro fora da faixa do personagem, chegada de todos os pedaços e rodízio que não deixa nenhum esperando. O cabeçalho da tela inteira e os bytes são idênticos aos de `display::send`, e um retângulo inválido não escreve nada. Três mutações foram detectadas. Testado em memória, sem LCD. |
| T28 | Sprites e estados | Quatro testes em [sprite.rs](../src/sprite.rs): divisão e ampliação 2× sem suavizar, erros que citam o arquivo, duas leituras seguidas para mudar de estado com os limites 30 e 70, e o caminho XDG. Três mutações foram detectadas. A folha real gerou `parado` (8 quadros de 44 × 40), `andando` (6 de 48 × 41) e `furioso` (6 de 66 × 59), conferidos por imagem e lidos por `Sprites::load`. O script se recusa a sobrescrever a pasta. |
| T29 | Desenho do tema e prévia em PNG | Três testes em [scene.rs](../src/scene.rs): personagem centralizado com os pés na linha 300, o maior sprite dentro da faixa de 110 a 310 e métricas que nunca alteram essa faixa. O teste de integração gerou a prévia com sprites próprios e, sem a pasta, saiu com erro sem criar o arquivo. A prévia com os sprites reais foi conferida por imagem e segue o esboço aprovado. |
| T30 | Animação pelo terminal | Cinco testes em [show.rs](../src/show.rs). O usuário encontrou uma faixa de lixo e a imagem deslocada no LCD: `send_rect` mandava o cabeçalho junto dos pixels. Com ele separado, 180 de 180 envios mantiveram a [sincronia](arquitetura.md#sincronia-do-lcd), e o usuário confirmou a imagem. |
| T31 | Animação na thread da janela | Seis testes em [preview.rs](../gui/src/preview.rs), no pseudoterminal: tela inteira e depois pedaços, volta ao Sprite a partir de outro tema ou da imagem, animação sem USB, sprites ausentes, parada com o pedaço completo e miniaturas que não se perdem. Seis mutações foram detectadas. Corrigido também um defeito anterior: mudar tema e pausa juntos adiava o tema novo. |
| T32 | Miniatura, preferências e fechamento | Testes da coluna com quatro itens em três tamanhos de janela, da dica da pausa e das preferências, com seis mutações detectadas. A janela foi conferida num compositor invisível, e o usuário confirmou o roteiro na janela e no LCD. |
| T33 | Batman horizontal | CLI, miniatura, prévia e rotação de quadro testadas em software. O usuário aprovou o roteiro no LCD. |
| T34 | Janela em abas | Prévia e Iniciar/Parar fixos em todas as abas, testados em dez tamanhos. Capturas conferidas num compositor invisível. Aprovada pelo usuário e instalada em `~/.local`. |
| T35 | Selva no tema Sprite | Cenário em pixel, bananas no lugar das barras e algarismos próprios. Testes da cena cobrem a faixa do personagem, as margens, as bananas e os textos mais longos. Aprovada pelo usuário no LCD e instalada em `~/.local`. |
| T36 | Relógio de segundo em segundo | O usuário viu saltos de 3 a 5 s. A causa era o envio da tela inteira, de 2,4 s, somado à pausa. Um teste no pseudoterminal reproduziu o envio inteiro e agora exige pedaços a cada segundo. Aprovada pelo usuário no LCD e instalada em `~/.local`. |
| T37 | Envio independente da janela | `Repaint`, `attach`, `detach`, `poll` e `Latest` em [preview.rs](../gui/src/preview.rs). Dois testes no pseudoterminal: a janela reaberta recupera as miniaturas, e o envio sem janela segue a cada segundo e para. Uma mutação foi detectada. |
| T38 | Janela que abre e fecha, e eframe 0.38 | [session.rs](../gui/src/session.rs), com seis testes e três mutações detectadas. O eframe foi atualizado de 0.31 para 0.38, com o usuário de acordo, porque no 0.31 a janela fechada ficava na tela sem responder. O `main` controla o laço do winit, e `OneTurn` destrói a janela. No KWin, com fechamento automático, a janela abriu, sumiu, reabriu e o processo saiu com código 0. O usuário confirmou o X no LCD na T39. |
| T39 | Ícone na bandeja, instância única e inicialização automática | [tray.rs](../gui/src/tray.rs) e [instance.rs](../gui/src/instance.rs), com `ksni` e `zbus`. Teste do menu com uma mutação detectada. O teste da segunda instância falhou até desligar a troca de dono do nome no zbus. Dois testes de instalação para `~/.config/autostart` e `Hidden=true`. Conferida no KDE pelo D-Bus e pelo KWin com a porta travada. Instalada pelo usuário, que respondeu "deu tudo certo" ao roteiro no LCD em 21/12/2026. |
| T40 | Leitura do uso do Claude e do Codex | [usage.rs](../src/usage.rs), com dez testes em pastas temporárias. Totais conferidos com uma soma independente sobre os registros reais. A leitura dos limites do Claude foi testada só com arquivo de exemplo, porque a coleta chega na T42. |
| T41 | Tema Ampulhetas na CLI e na janela | [ampulhetas.rs](../src/panel/ampulhetas.rs), com seis testes do desenho, um da prévia e um do envio. Aprovado pelo usuário no LCD em 22/12/2026. |
| T42 | Percentuais do Claude pela barra de status | [claude.rs](../src/claude.rs), com seis testes e um do caminho inteiro. Ativada pelo usuário em 22/12/2026, com o resto do `settings.json` igual à cópia. O usuário confirmou os percentuais no LCD. |
| T43 | Tema Cupom na CLI e na janela | [cupom.rs](../src/panel/cupom.rs), com seis testes. A trava em [panel.rs](../src/panel.rs) evita letras diferentes em desenhos simultâneos, com teste que falha sem ela. Aprovado pelo usuário no LCD em 22/12/2026. |
| T44 | Tema Fita cassete na CLI e na janela | [cassete.rs](../src/panel/cassete.rs), com quatro testes do desenho. A lista de temas da janela esconde as descrições quando falta espaço. Aprovado pelo usuário no LCD em 22/12/2026. |
| T45 | Tema Planta técnica na CLI e na janela | [planta.rs](../src/panel/planta.rs), com cinco testes do desenho. Aprovado pelo usuário no LCD em 22/12/2026. |

Veja [como trabalhar em uma tarefa](fluxo.md) e o [mapa do código](arquitetura.md).
