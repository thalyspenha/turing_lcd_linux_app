# Como o painel funciona

O programa em Rust coleta métricas do Linux e desenha um quadro de 320 × 480 ou 480 × 320 em memória. O mesmo desenho alimenta a prévia PNG e a tela USB. Para os temas horizontais, como o [Batman](../src/panel/batman.rs), `display::turned` gira o quadro 90° no sentido horário antes da comparação e do envio. O controlador permanece em modo vertical. O projeto Python serviu de referência para o protocolo e não participa da execução.

| Onde mexer | Responsabilidade atual |
| --- | --- |
| [gui/src/main.rs](../gui/src/main.rs) | Abre a janela, liga a interface à prévia, às preferências e ao seletor de arquivos. |
| [gui/src/ui.rs](../gui/src/ui.rs) | Desenha tudo o que aparece na janela: abas, prévia, avisos e Iniciar/Parar. |
| [gui/src/preview.rs](../gui/src/preview.rs) | Gerencia o estado de envio, a thread de trabalho, a textura, os comandos e os temporizadores. |
| [gui/src/picker.rs](../gui/src/picker.rs) | Abre o seletor de arquivos do sistema pelo portal, numa thread própria. |
| [gui/src/cities.rs](../gui/src/cities.rs) | Guarda o texto e o resultado da busca de cidades, feita numa thread própria. |
| [gui/src/config.rs](../gui/src/config.rs) | Lê e grava as preferências da janela em `config.toml`. |
| [gui/src/theme.rs](../gui/src/theme.rs) | Acompanha a paleta do desktop e mantém o contraste dos controles. |
| [src/lib.rs](../src/lib.rs) | Expõe os módulos compartilhados entre a CLI e a GUI. |
| [src/main.rs](../src/main.rs) | Interpreta comandos, escolhe entre painel e imagem, escolhe a saída e controla o intervalo entre quadros. No tema Sprite, `animate` conduz o `Show`. |
| [metrics.rs](../src/metrics.rs) | Calcula o uso médio de CPU entre duas amostras, lê RAM e uptime em `/proc`, consulta sensores AMD em `/sys` e monta `Stats`. |
| [palette.rs](../src/palette.rs) | Lista os temas em `Theme::ALL`, diz quais são horizontais (`landscape`) e quais mostram o uso do Claude e do Codex (`shows_usage`), define as paletas Terminal e Batman e lê o arquivo de cores do Omarchy, quando existe, com valores padrão para cores ausentes ou inválidas. |
| [panel.rs](../src/panel.rs) | Recebe as métricas e a paleta e desenha relógio, indicadores e barras com Cairo. A trava `DRAWING` faz os desenhos se revezarem, porque o Cairo prepara as letras num lugar comum às threads e desenhos simultâneos saem com letras um pouco diferentes. |
| [panel/batman.rs](../src/panel/batman.rs) | Desenha o tema Batman em 480 × 320, com o Bat-Sinal, Gotham e as métricas. |
| [panel/ampulhetas.rs](../src/panel/ampulhetas.rs) | Desenha o tema Ampulhetas em 320 × 480 a partir de `Usage`. O relógio não mostra segundos, então nada é enviado ao LCD enquanto os dados e o minuto não mudam. |
| [panel/cassete.rs](../src/panel/cassete.rs) | Desenha o tema Cassete em 480 × 320. A fita segue a RAM, e cada medidor tem 14 segmentos. |
| [panel/planta.rs](../src/panel/planta.rs) | Desenha o tema Planta em 480 × 320. A hachura parte da base de cada peça, então encher mais não move as linhas já desenhadas. |
| [panel/estacao.rs](../src/panel/estacao.rs) | Desenha o tema Estação em 480 × 320 a partir de `Weather`. Os textos da direita diminuem para caber em 90 px. Também não mostra segundos. |
| [panel/linha.rs](../src/panel/linha.rs) | Desenha o tema Linha do dia em 480 × 320 a partir de `Weather`. A curva passa por todas as horas, e o primeiro ponto é a temperatura medida. Também não mostra segundos. |
| [panel/boletim.rs](../src/panel/boletim.rs) | Desenha o tema Boletim em 320 × 480 a partir de `Weather`. `headline` escolhe a manchete, e `story`, as duas frases. Também não mostra segundos. |
| [panel/focas.rs](../src/panel/focas.rs) | Desenha o tema Focas em 320 × 480 a partir de `Podman`: até seis focas, o resumo no topo e um aviso próprio para cada situação sem contêineres. Também não mostra segundos. |
| [panel/quadro.rs](../src/panel/quadro.rs) | Desenha o tema Quadro de luz em 320 × 480 a partir de `Podman` e de `Stats::memory_total`: dois ponteiros com a soma dos contêineres e seis disjuntores. Também não mostra segundos. |
| [panel/containers.rs](../src/panel/containers.rs) | O que os temas do Podman compartilham: o resumo, o corte de nomes longos e o formato da memória. |
| [panel/canvas.rs](../src/panel/canvas.rs) | Formas, figuras do tempo, textos que diminuem para caber, a placa "Escolha a cidade" e os formatos comuns aos temas de tempo. |
| [panel/cupom.rs](../src/panel/cupom.rs) | Desenha o tema Cupom em 320 × 480 a partir de `Usage`, com o carimbo pelo pior limite. Também não mostra segundos. |
| [picture.rs](../src/picture.rs) | Abre um PNG ou JPG com o crate `image`, gira pelo EXIF, cobre 320 × 480 com corte central, compõe a transparência sobre preto e devolve uma superfície Cairo RGB24. |
| [partial.rs](../src/partial.rs) | Guarda uma cópia do que o LCD mostra e escolhe os retângulos que mudaram: primeiro a faixa do personagem, depois até 6 KB do resto, em rodízio. Nos outros temas, `Painter::update` envia de uma vez tudo o que mudou. |
| [pace.rs](../src/pace.rs) | Marca a próxima atualização dos temas com relógio, 100 ms depois da virada do segundo. |
| [show.rs](../src/show.rs) | Conduz o tema Sprite no tempo: até 6 quadros por segundo, uma leitura de CPU por segundo, números atualizados a cada pausa e envio só do que mudou. |
| [scene.rs](../src/scene.rs) | Desenha o tema Sprite numa grade de células de 2 px: cenário, métricas e personagem na faixa `STAGE` (linhas 10 a 160). Não mostra relógio. |
| [scene/jungle.rs](../src/scene/jungle.rs) | Desenha a selva, o solo e as bananas. O cenário é calculado uma vez e não muda, então o LCD só o recebe no primeiro envio. |
| [scene/letters.rs](../src/scene/letters.rs) | Guarda os algarismos e as letras em pixel. Um caractere novo precisa ser desenhado ali. |
| [sprite.rs](../src/sprite.rs) | Lê as tiras do personagem em `~/.config/turing/sprites`, amplia 2× e escolhe o estado pela CPU, após duas leituras seguidas na mesma faixa. |
| [usage.rs](../src/usage.rs) | Soma os tokens de hoje e lê os limites do Claude e do Codex nos registros locais. `Reader` continua de onde parou em cada arquivo, e `Watcher` o chama a cada 10 s numa thread própria. Na CLI, `preview` e `once` usam o `Reader` uma vez. `run` e a janela usam o `Watcher`. Na janela, os testes não leem os registros do usuário. |
| [weather.rs](../src/weather.rs) | Busca cidades e consulta o tempo no Open-Meteo. `Watcher` pergunta a cada 15 min numa thread própria, só com uma cidade e enquanto estiver ativo, e tenta de novo em 1 min após uma falha. A última leitura fica em `~/.local/state/turing/weather.json`. Descartar o `Watcher` não espera a rede. Na CLI, `preview` e `once` usam `read` uma vez, e `run` usa o `Watcher`. Na janela, `Preview::watch` liga a consulta quando o tema de tempo está em exibição ou a janela está aberta, por causa das miniaturas. |
| [podman.rs](../src/podman.rs) | Lê os contêineres do usuário com o comando `podman`, sem alterá-los. `Reader` calcula a CPU pela diferença entre duas leituras, porque o `stats --no-stream` dá a média desde o início do contêiner, e usa `inspect` para separar queda de parada manual. `Watcher` lê a cada 5 s numa thread própria, só enquanto estiver ativo, e descartá-lo não espera o Podman. Cada comando é encerrado após 5 s, e uma leitura com mais de 30 s vira `Silent`. `read` faz duas leituras para a CLI. Na janela, `Preview::watch` o liga com um tema do Podman em exibição ou a janela aberta. |
| [preferences.rs](../src/preferences.rs) | Dá o caminho do `config.toml`, usado pela janela e pela CLI. |
| [claude.rs](../src/claude.rs) | Ativa e desativa a barra de status do Claude Code e salva os limites que ela recebe em `~/.local/state/turing/claude.json`, por arquivo temporário renomeado. Ignora uma janela mais antiga que a salva, porque uma sessão parada pode repetir números velhos. |
| [usb.rs](../src/usb.rs) | Identifica a tela no sysfs e consulta a existência do caminho em `/dev`. |
| [display.rs](../src/display.rs) | Reserva a porta, configura a serial, liga ou desliga a tela e envia o quadro. |

## Janela gráfica

O [script de compilação](../bin/build) coloca `turing` e `turing-gui` em `target/release`. Somente o comando `gui` substitui o processo pelo executável gráfico ao lado da CLI. A [janela](../gui/src/main.rs) usa egui via eframe 0.38 e inicia em modo de prévia. O manifesto separado permite compilar a CLI mesmo sem as dependências gráficas.

O [script de instalação](../bin/install) copia os dois executáveis para `$PREFIX/bin`, que por padrão é `~/.local/bin`. Ele também gera o `.desktop` com `Exec` absoluto, já que os launchers não leem o `PATH` do shell, e copia o [ícone SVG](../packaging/turing.svg). A janela usa `app_id` `turing`, igual ao `StartupWMClass` do atalho, para o compositor associar a janela ao ícone. O mesmo atalho vai para `${XDG_CONFIG_HOME:-~/.config}/autostart`, para a sessão abrir o app na bandeja ao entrar. Se essa cópia tiver `Hidden=true`, que é como o KDE registra a inicialização desligada pelo usuário, o script não a substitui. O `bin/uninstall` a remove. A [regra udev](../packaging/70-turing.rules) usa os mesmos identificadores de `usb::detect` e a tag `uaccess`. Ela só é instalada com `--udev`. Os scripts usam apenas `sh` POSIX. O [teste de instalação](../tests/install.rs) roda os dois scripts com `HOME` temporário e executáveis falsos em `TURING_BUILD_DIR`. O modelo [packaging/turing.desktop](../packaging/turing.desktop) é a fonte única do atalho. O `bin/install` troca a linha `Exec` pelo caminho absoluto e recusa caminhos com caracteres que exigiriam escape.

O [AppImage](../packaging/appimage/Dockerfile) é compilado num contêiner Ubuntu 22.04, que define a glibc mínima em 2.35. O [script interno](../packaging/appimage/build.sh) usa o cache do Cargo e o diretório de compilação em `target/appimage`. O `linuxdeploy` inclui os dois executáveis e o `libcairo` com suas dependências, e ajusta o rpath para `usr/lib`. Seguindo a lista de exclusão padrão do AppImage, ele deixa de fora glibc, fontconfig, freetype, X11, Wayland e OpenGL, que vêm do sistema. O AppRun abre `turing-gui`, e a CLI fica ao lado, em `usr/bin`. As ferramentas `linuxdeploy` vêm da versão `continuous`. O hash delas fica em `target/appimage/ferramentas.sha256`.

A [integração visual](../gui/src/theme.rs) usa o mesmo leitor de paleta da CLI. O observador de arquivos detecta mudanças em `colors.toml` e a substituição do diretório de tema. A janela escolhe uma cor de texto legível para o botão e corrige contrastes baixos sem modificar o tema do usuário nem as cores do LCD.

A [interface](../gui/src/ui.rs) recebe um `Screen` com o que mostrar, altera só `Settings` e `Tab` e devolve `Clicks`. `Places` reserva primeiro a área da prévia e a de Iniciar/Parar, e as opções ocupam o resto, com rolagem. Por isso a prévia e o botão não mudam de lugar ao trocar de aba. A aba aberta não é salva nem chega à thread de envio. Na aba Temas, os cartões têm miniaturas de 120 px (`MINIATURE`), menores só em janelas muito baixas, e o número de colunas depende da largura, nunca da quantidade de temas. `appeared` percebe quando a lista volta à tela, e então ela rola até o tema em uso. A busca de cidade fica em Ajustes, e `CitySearch::open` diz se o campo está aberto para trocar uma cidade já escolhida.

A [prévia ao vivo](../gui/src/preview.rs) solicita uma amostra por segundo enquanto a janela está visível. Uma thread de trabalho usa os mesmos módulos de métricas e desenho da CLI. A cada amostra, ela coleta as métricas uma vez e desenha o painel nos temas de `PANELS` (Sistema, Terminal, Batman, Ampulhetas, Cupom, Cassete, Planta, Estação, Linha do dia, Boletim, Focas e Quadro de luz), além da cena do Sprite, convertendo os pixels RGB24 do Cairo para o egui em memória. A janela mantém uma textura por tema na resolução do desenho, mostrada nas miniaturas na ordem de `Theme::ALL`. A prévia grande reutiliza a textura do tema escolhido e ajusta a escala mantendo a proporção da textura. Por isso, trocar de tema muda a prévia sem esperar uma nova amostra. A prévia dispensa arquivos temporários e conexão USB. A mesma thread consulta o estado USB a cada amostra e o envia à janela separadamente do resultado do desenho. Uma falha de detecção não interrompe o painel.

### Bandeja e ciclo da janela

O processo vive mais que a janela. Em `main`, a [sessão](../gui/src/session.rs) guarda a `Preview` (a thread de envio), as preferências, a aba e o seletor de arquivos. Sem argumentos, `Session::open(Mode::Tray)` aplica as preferências e chama `toggle`, então o envio começa sem janela. Com `--janela`, o envio espera **Iniciar**.

No Wayland, o winit não esconde janelas, então fechar destrói a janela. O `main` é dono do `EventLoop` do winit. `show` cria cada janela com `eframe::create_native` e roda o laço com `run_app_on_demand` até ela fechar. Depois, `run_app_on_demand(&mut OneTurn)` dá mais uma volta no laço, porque `Drop for Window` só marca a janela como fechada, e quem a destrói no compositor é essa volta. Sem ela, a janela ficava na tela, sem responder. Entre janelas, `main` espera pedidos com `recv_timeout` de 250 ms e chama `Preview::poll`, que lê os eventos da thread e guarda as imagens mais recentes em `Latest`, sem criar texturas. A janela seguinte chama `Preview::attach`, que refaz as texturas a partir de `Latest`. No fechamento, `on_exit` chama `detach` e salva as preferências.

O [ícone](../gui/src/tray.rs) usa `ksni` com `async-io`, sem tokio. Os itens do menu saem de `tray::menu(&Transmission)`, e `Session::sync_tray` só atualiza o ícone quando o estado muda. Pedidos (`Request::Open`, `Toggle` e `Quit`) chegam por um canal. Com a janela aberta, um `Repaint` acorda o laço, e `Turing::answer` os atende. `Quit` fecha a janela, e `main` sai, salva e descarta a sessão, o que termina o quadro em andamento. Se o `ksni` não achar bandeja, a janela abre, e fechá-la encerra o app.

A [instância única](../gui/src/instance.rs) reserva `io.github.turing.Gui` no D-Bus de sessão antes de abrir a porta, com `allow_name_replacements(false)` e `replace_existing_names(false)`, porque o zbus deixa um processo novo tomar o nome por padrão. Se o nome já tiver dono, o segundo processo chama `Abrir` em `/io/github/turing/Gui` e sai. Sem D-Bus, a instância única fica desligada e o app funciona normalmente.

### Envio pela janela

Ao receber **Iniciar**, a thread da prévia reserva a porta pelo driver compartilhado com a CLI. O quadro Cairo do tema escolhido alimenta a textura dele e a saída RGB565. Durante o envio, a thread atualiza o LCD independentemente das repinturas da janela. Com a interface minimizada ou fechada, a fila limitada evita acumular imagens. A thread pede repintura por `Repaint`, que não faz nada enquanto não houver janela.

A pausa entre atualizações fica na thread de trabalho e começa em 1 segundo. O campo **Pausa** envia o comando `Interval` mesmo com o envio parado. Assim, o próximo início já usa o valor escolhido. `pace::next_update` conta a pausa a partir do início da última atualização e a alinha ao segundo do relógio. Assim, o tempo de envio não se soma à pausa. Ela espera com `recv_timeout`, então **Parar**, brilho e fechamento interrompem a espera sem aguardar a pausa. Uma pausa nova vale mesmo que a próxima atualização já esteja vencida. Só o que é novo no LCD, como um tema ou uma imagem, passa na frente (`urgent`). O temporizador `next` da prévia local continua em 1 segundo e só atua com o envio parado.

Durante o envio, `Painter` guarda o que o LCD mostra e transmite só os retângulos que mudaram, cada um completo. Nos temas com relógio, uma simulação de 60 s deu em média de 18 a 24 KB por atualização e no máximo 37 KB, contra 300 KB da tela inteira. `Painter::reset` força a tela inteira ao iniciar, trocar de tema ou alternar com a imagem.

A escolha de tema chega à thread pelo comando `Theme`. Como os comandos só são lidos entre quadros, o quadro em andamento termina com o tema antigo. Com o envio ativo, a thread agenda o próximo quadro para logo depois, sem esperar a pausa. Tema, brilho, pausa e imagem ficam juntos em `Settings`, que a janela lê e devolve a cada repintura.

Com o tema Sprite em exibição, a thread acorda a cada `show::FRAME`, com ou sem porta, e entrega o desenho ao `Show`. Ele volta a enviar a tela inteira ao iniciar e depois de outro tema ou imagem. Nos outros temas, a miniatura do Sprite mostra o primeiro quadro parado. Se os arquivos não abrirem, a thread devolve o tema anterior por `ThemeRejection`, e o `config.toml` só muda quando o usuário escolher algo.

O comando `Image` leva o caminho à thread, que decodifica com `picture::load` para não congelar a janela. No modo imagem, ela só transmite quando `pending` está ativo: ao iniciar, ao trocar de imagem e ao voltar para a imagem. As miniaturas continuam com uma amostra por segundo, e o campo Pausa não tem efeito. Cada pedido tem um número, que também serve de versão da textura. Se a imagem for rejeitada, a thread mantém o que exibia e informa isso por um canal próprio. A janela só desfaz a escolha se o pedido rejeitado ainda for o mais recente. Com um painel escolhido, o comando ainda prepara a imagem para a miniatura, sem exibi-la no LCD.

A janela abre com `glow_options.vsync: false`. No Wayland, o compositor para de pedir quadros quando a janela sai da vista, por exemplo em outra área de trabalho. Com vsync, `swap_buffers` esperava esse pedido para sempre, a thread da interface travava e o Hyprland avisava que o aplicativo não respondia. O eframe 0.38 já evita essa espera no Wayland, e a opção mantém o X11 igual. A janela só redesenha sob demanda, então o consumo continua baixo.

O botão **Escolher imagem…** abre o portal com `rfd`, que carrega o `libdbus` em tempo de execução e tenta o `zenity` se o portal falhar. O `rfd` responde do mesmo jeito a um cancelamento e a uma falha, então `picker.rs` registra um logger e reconhece a falha pela mensagem de erro sobre o `zenity`. Um teste executa esse caso num processo filho e acusa se a mensagem mudar. A janela também aceita arquivos arrastados, mas só no X11, porque o winit 0.30 não implementa isso no Wayland.

O [módulo de preferências](../gui/src/config.rs) lê e grava `Settings` em TOML com `serde` e `toml`, somente na GUI. Os números são lidos como `i64` para que um valor fora da faixa volte ao padrão sem descartar o resto do arquivo. `Store` guarda o último valor gravado e só escreve quando algo muda, sem botão do mouse pressionado, ou no `on_exit`. A gravação passa por um arquivo `.toml.tmp` renomeado. Ao abrir, `Preview::apply` aplica as preferências. Só o modo bandeja chama `toggle` em seguida, em `Session::with_preview`. Avisos de leitura ou gravação usam `Preview::notice`, que aparece na linha de aviso quando não há erro de envio, e também vão para o stderr. No modo imagem, `theme` recebe `"imagem"` e o painel escolhido antes não é guardado. `load` só confere se o arquivo da imagem existe. Se a thread não conseguir decodificá-lo, a imagem some de `Settings`, e `Store::keep` reconhece esse caso para não regravar o arquivo enquanto o usuário não mudar nada.

**Parar** e **Sair** são tratados entre quadros, após `tcdrain`. Sair aguarda o fim da thread. Se a porta estiver ocupada ou a escrita falhar, a janela mostra um aviso e permite tentar novamente.

## Caminho de um quadro pela CLI

1. `preview`, `once` e `run` leem os contadores iniciais de CPU. Somente `once` e `run` abrem a serial.
2. Após 300 ms, uma nova amostra permite calcular o uso de CPU. `main.rs` passa `Stats` e o tema para `panel::draw_theme`. Os três comandos compartilham a seleção de tema. O Sistema (padrão) relê o arquivo de cores a cada quadro. O Terminal e o Batman usam paletas fixas. Ampulhetas, Cupom, Cassete e Planta têm as cores no próprio arquivo. O Sprite também tem cores próprias e passa por `scene::draw`, depois de carregar os desenhos. Nos temas de uso, `read_usage` lê os registros antes de abrir a porta. A validação do nome ocorre antes de abrir a porta.
3. `preview` cria um PNG e preserva arquivos existentes. `once` transmite um quadro. `run` repete a coleta e o desenho a cada `--interval S`, com `pace::next_update`, e envia só o que mudou depois do primeiro quadro. O padrão é 1 segundo. O tempo de coleta, desenho e transmissão não se soma à pausa. No tema Sprite, `run` segue o ritmo de `show::FRAME` e envia só o que mudou.

Com `--image ARQ`, `preview` e `once` usam `picture::load` no lugar da coleta e do desenho do painel. Não há leitura de CPU nem espera de 300 ms. `once` carrega a imagem antes de abrir a porta, então um arquivo ilegível nunca chega ao LCD. `parse_options` recusa `--image` com `--theme` e `run --image`, porque a imagem é estática. A superfície da imagem segue o mesmo caminho RGB565 de `display::send`. `send_frame` recebe a superfície pronta, venha ela do painel ou da imagem.

`picture::load` detecta o formato pelo conteúdo, não pela extensão. O decodificador de JPEG preenche um arquivo truncado com cinza, sem erro. Por isso `jpeg_is_complete` exige um marcador de fim (`FFD9`) depois da última varredura (`FFDA`). Bytes dentro de uma varredura nunca formam esse marcador, e a miniatura EXIF termina antes da imagem principal. Uma foto de 4000 × 3000 leva cerca de 64 ms no modo release.

Durante `once` e `run`, o programa trata SIGINT e SIGTERM entre quadros. Após o envio, `tcdrain` aguarda a transmissão da fila serial. Uma interrupção durante a pausa encerra a espera imediatamente.

Os comandos `detect` e `off` dispensam a coleta de métricas. O primeiro consulta o sysfs e verifica a existência da porta. O segundo abre a porta e envia o comando de desligamento.

## Uso do Claude e do Codex

| Dado | Origem |
| --- | --- |
| Tokens de hoje do Claude | `message.usage` em `~/.claude/projects/**/*.jsonl`. A mesma resposta ocupa várias linhas, então conta uma vez por `message.id`, com o maior valor. |
| Limites do Claude | `~/.local/state/turing/claude.json`, gravado por `turing claude barra`. O Claude Code chama esse comando como barra de status e envia `rate_limits` pela entrada padrão. |
| Tokens de hoje do Codex | Aumentos de `total_token_usage` nos eventos `token_count` de `~/.codex/sessions/**/*.jsonl`, sem `cached_input_tokens`. |
| Limites do Codex | `rate_limits` do evento mais recente com `limit_id` igual a `codex`. As janelas são reconhecidas pela duração: 300 e 10.080 minutos. |

`CLAUDE_CONFIG_DIR`, `CODEX_HOME` e `XDG_STATE_HOME` mudam essas pastas. "Hoje" começa à meia-noite local. A soma inclui entrada, saída e gravação de cache, mas não a releitura.

`Reader` guarda a posição em cada arquivo e deixa para depois uma linha ainda sem quebra. `Limit::used_at` devolve 0 depois do horário de volta, e `Account::is_stale` marca leituras com mais de uma hora. Os formatos dos registros pertencem aos dois programas e podem mudar numa atualização deles. Se os números sumirem, comece conferindo esses campos.

`turing claude ativar` grava o caminho do executável que está rodando. Por isso, ative pela versão instalada. Ele recusa um `settings.json` inválido ou com outra barra de status.

## Protocolo da tela atual

- **Modelo** — Turing Rev. A de 3,5″ em modo vertical. A detecção procura o serial `USB35INCHIPSV2` ou o ID USB `1a86:5722`. O programa assume esse tamanho e rejeita múltiplas correspondências.
- **Reserva da porta** — O aplicativo usa `File::try_lock` antes de configurar a serial. O bloqueio dura até o fechamento do arquivo. Se houver disputa ou o Linux retornar `EBUSY` ao abrir a porta, o aviso identifica o caminho e orienta como liberar a conexão.
- **Serial** — 115200 baud, modo raw e controle de fluxo RTS/CTS. O caminho observado foi `/dev/ttyACM0`, mas ele é detectado a cada abertura.
- **Inicialização** — Liga a tela (109), aplica brilho (110) e define orientação (121). O comando de desligamento é 108.
- **Brilho** — Para um valor interno `v` de 0 a 255, o pacote é `[v >> 2, (v & 3) << 6, 0, 0, 0, 110]`. O valor 204 corresponde ao padrão de 20%. Os comandos `once` e `run` validam `--brightness N` antes de abrir a porta. O valor inicial é enviado ao abrir a porta, antes do primeiro quadro. Na janela, o controle de brilho envia as mudanças para a mesma thread que escreve os pixels. Ela processa os ajustes entre quadros, sem reiniciar a contagem da pausa entre envios.
- **Imagem** — O cabeçalho de seis bytes termina em 197 e delimita o retângulo de (0, 0) a (319, 479), inclusive. Seguem 307.200 bytes RGB565 em ordem little-endian. O cabeçalho aceita retângulos menores: são quatro coordenadas de 10 bits, com o canto final incluído. `send_rect` usa isso no tema Sprite. Veja a [sincronia do LCD](#sincronia-do-lcd).

A referência local está em `../turing-smart-screen-python/library/lcd/`. Consulte `lcd_comm_rev_a.py` para os pacotes e `lcd_comm.py` para a configuração serial.

## Sincronia do LCD

O cabeçalho de seis bytes de cada imagem precisa de um pacote USB só para ele, por isso é escrito separado dos pixels. O LCD descarta os pixels que chegam junto do cabeçalho. A imagem sai cerca de 29 pixels para a esquerda e, conforme o tamanho do retângulo, o LCD perde o pacote seguinte e passa a ler pixels como comandos. Ele pode então ficar preso até religar o cabo. Em 18/12/2026, com tudo junto, seis tamanhos falharam em 120 de 120 envios. Com o cabeçalho separado, dez tamanhos passaram em 180 de 180.

Para saber se o LCD está ouvindo, envie o comando 102 (limpar) e depois alguns 109 (ligar). Em sincronia, um deles demora cerca de 0,7 s. O comando 101 (reset) também funciona: a tela reconecta no USB.

Em 18/12/2026, a leitura do app original do fabricante, sem executá-lo, mostrou o mesmo protocolo: comando 197 com o cabeçalho escrito separado, pixels sem compressão e envio só das áreas que mudam. O app espera 10 ms depois do cabeçalho e dos pixels, mas dispensa essa pausa nas telas cujo identificador contém `V2`, como a deste PC (`USB35INCHIPSV2`). Não foi encontrado um modo de envio mais rápido.

Voltar para [Tarefas](tarefas.md).
