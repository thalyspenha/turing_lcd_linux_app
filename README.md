# Turing para Linux

Painel em Rust para a Turing Smart Screen de 3,5″ Rev. A nos modos vertical (320 × 480) e horizontal (480 × 320). A janela em egui e a CLI compartilham a coleta de métricas e o desenho do painel.

## Retomar o projeto com outra IA

Abra o [ponto de retomada](docs/tarefas.md#retomada) para conferir onde paramos. O [AGENTS.md](AGENTS.md) orienta os assistentes que leem instruções do repositório. Para iniciar uma conversa em outra ferramenta, copie esta mensagem.

> Leia AGENTS.md e a seção Retomada de docs/tarefas.md. Resuma o que já foi entregue, o que falta validar e a próxima tarefa. Aguarde meu OK antes de começar.

## Documentação

- [Tarefas, ponto de retomada e próximos passos](docs/tarefas.md)
- [Fluxo de trabalho e verificação](docs/fluxo.md)
- [Arquitetura e protocolo USB](docs/arquitetura.md)
- [Imagem própria: design](docs/superpowers/specs/2026-12-17-imagem-propria-design.md) e [plano das tarefas T22–T26](docs/superpowers/plans/2026-12-17-imagem-propria.md)
- [Sprite reativo: design](docs/superpowers/specs/2026-12-18-sprite-reativo-design.md) e [plano das tarefas T27–T32](docs/superpowers/plans/2026-12-18-sprite-reativo.md)
- [Bandeja do sistema: design](docs/superpowers/specs/2026-12-21-bandeja-design.md) e [plano das tarefas T37–T39](docs/superpowers/plans/2026-12-21-bandeja.md)
- [Ampulhetas e Cupom: design](docs/superpowers/specs/2026-12-22-temas-tokens-design.md) e [plano das tarefas T40–T43](docs/superpowers/plans/2026-12-22-temas-tokens.md)
- [Cassete e Planta: design das tarefas T44 e T45](docs/superpowers/specs/2026-12-22-temas-horizontais-design.md)

## Instalar em qualquer distro

A instalação fica na pasta do usuário e funciona em qualquer desktop que siga o padrão freedesktop, como GNOME e KDE Plasma. O script compila na própria máquina, porque um executável compilado em outra distro pode exigir uma glibc mais nova que a disponível.

1. Instale o Rust estável com Cargo, por exemplo pelo [rustup](https://rustup.rs), e as dependências de compilação do Cairo:

   | Distro | Comando |
   | --- | --- |
   | Arch e derivadas | `sudo pacman -S --needed cairo pkgconf` |
   | Debian e Ubuntu | `sudo apt install libcairo2-dev pkg-config` |
   | Fedora | `sudo dnf install cairo-devel pkgconf-pkg-config` |

2. Na raiz do projeto, rode `./bin/install`. O script compila e copia `turing` e `turing-gui` para `~/.local/bin`, o atalho para `~/.local/share/applications/turing.desktop` e o ícone para a pasta `hicolor` do usuário. `PREFIX` e `XDG_DATA_HOME` mudam esses destinos.
3. Procure **Turing** no launcher. O app abre como um ícone na bandeja do sistema, sem janela, e já envia o painel salvo ao LCD. Veja [Bandeja do sistema](#bandeja-do-sistema).
4. Nas próximas sessões, o Turing abre sozinho ao entrar, porque o script também copia o atalho para `~/.config/autostart`. Para desligar, use **Configurações do sistema → Inicialização automática** no KDE. Reinstalar mantém essa escolha.

Se a tela aparecer como **Porta presente**, mas **Iniciar** falhar por falta de permissão, instale a regra udev com `./bin/install --no-build --udev`. Ela pede a senha de administrador e libera a porta para quem está logado, sem depender dos grupos `uucp` ou `dialout`. Reconecte a tela depois.

Se você ativou os limites do Claude, rode `~/.local/bin/turing claude desativar` antes de remover. Sem isso, o Claude Code continua chamando um programa que não existe mais.

Para remover, use `./bin/uninstall`. Ele também apaga o atalho de inicialização automática. Acrescente `--udev` para remover também a regra. As preferências em `~/.config/turing` e os limites salvos em `~/.local/state/turing` são mantidos.

### AppImage

O AppImage é um arquivo único que roda sem compilar e sem instalar o Cairo. Ele exige uma distro x86_64 com glibc 2.35 ou mais nova, como Ubuntu 22.04, Debian 12, Fedora 36 ou Arch, além das bibliotecas presentes em qualquer desktop: fontconfig, freetype, X11 ou Wayland e OpenGL. Distros com musl, como o Alpine, não são suportadas.

Para gerar o arquivo, rode `./bin/appimage`. O script precisa de Docker e, na primeira vez, de rede. Ele compila num contêiner Ubuntu 22.04 e cria `target/appimage/Turing-x86_64.AppImage`. Para usar, copie o arquivo para qualquer pasta e execute-o. Se o sistema não tiver FUSE 2, rode `./Turing-x86_64.AppImage --appimage-extract-and-run`. O AppImage não cria atalho no launcher nem instala a regra udev. Para isso, use a instalação acima.

## Janela gráfica

Para compilar a CLI e a janela egui na raiz do projeto, use Rust estável com Cargo e acesso ao crates.io na primeira compilação. No terminal, execute o comando abaixo.

```sh
./bin/build && ./target/release/turing gui
```

A janela foi projetada para funcionar sem USB. Redimensione a janela e use **Q** ou **Fechar** para escondê-la na bandeja. **Q** não fecha a janela enquanto você digita a pausa. O fundo, o texto, o ícone e o botão usam uma paleta escura padrão. Se o sistema tiver o arquivo de cores do Omarchy, a janela acompanha essas cores enquanto está aberta. A prévia ao vivo mostra o painel na orientação do tema com atualização a cada segundo e preserva a proporção ao redimensionar a janela. A janela começa em modo de prévia, sem reservar a porta USB.

### Bandeja do sistema

Aberto sem argumentos, como faz o launcher, o `turing-gui` fica só na bandeja do sistema e começa a enviar ao LCD com o tema, o brilho e a pausa salvos. A bandeja é a área de ícones do painel do KDE ou a bandeja da Waybar, por exemplo, que usam o mesmo padrão freedesktop (StatusNotifierItem). O GNOME não mostra esses ícones por conta própria: instale uma extensão como a [AppIndicator](https://extensions.gnome.org/extension/615/appindicator-support/) ou abra a janela com `turing-gui --janela`.

- Clique no ícone, ou em **Abrir** no menu dele, para mostrar a janela.
- O **X**, **Fechar** e **Q** escondem a janela e voltam para a bandeja. O envio ao LCD continua.
- **Iniciar** e **Parar** no menu controlam o envio sem abrir a janela. Se o envio falhar, por exemplo com a porta ocupada, o menu mostra o motivo.
- **Sair** termina o quadro em andamento, salva as preferências e encerra o app.
- Abrir o launcher com o app já na bandeja só mostra a janela dele. Nunca há dois processos disputando a porta.
- `turing-gui --janela` abre com a janela e espera o **Iniciar**, como antes. O ícone também aparece.

Sem bandeja disponível no desktop, a janela abre direto e fechar a janela encerra o app. Como no Wayland o app não pode esconder uma janela, fechar a destrói e o próximo **Abrir** cria outra, com a prévia e as miniaturas mais recentes.

### Abas da janela

As opções ficam em três abas. **Temas** traz um cartão para cada tema, **Imagem** cuida da sua foto, e **Ajustes** reúne o brilho, a pausa e o estado da conexão USB. A prévia, o nome do que está em exibição, os avisos e **Iniciar** ficam à vista em todas elas. Trocar de aba não muda o que vai ao LCD. A janela abre na aba do que está em exibição. Em janelas altas e estreitas, a prévia fica acima das abas.

### Enviar o painel para a tela

1. Se estiver usando `turing run`, pressione Ctrl+C no terminal dele e aguarde “Envio encerrado”. Feche também outros monitores que usam a tela.
2. Com a prévia pronta e a porta visível, clique em **Iniciar**, junto da prévia. A tela recebe o painel com o tema, o brilho e a pausa selecionados. O envio continua se você minimizar ou fechar a janela.
3. Clique em **Parar** para concluir o quadro atual e liberar a porta. A prévia continua na janela e a última imagem permanece no LCD. **Sair**, no menu da bandeja, também finaliza o envio.

Se a porta estiver ocupada, a prévia continua funcionando. Passe o mouse sobre o aviso para ler os detalhes, libere a porta e clique novamente em **Iniciar**.

### Tema do painel

A aba **Temas** mostra um cartão para cada tema: **Sistema**, **Terminal**, **Sprite**, **Batman**, **Ampulhetas**, **Cupom**, **Cassete**, **Planta**, **Estação**, **Linha do dia**, **Boletim**, **Focas** e **Quadro de luz**. As miniaturas usam a mesma leitura de métricas. Clique em um cartão para escolher o tema. O escolhido fica contornado pela cor de destaque. As miniaturas têm sempre o mesmo tamanho, e a lista rola quando não cabe na janela. Ela abre no tema em uso.

O tema **Sprite** mostra um personagem numa clareira da selva, que fica parado, anda ou se enfurece conforme a CPU. CPU, GPU e RAM ficam no solo, cada uma com dez bananas, e cada banana vale 10%. As cores são próprias do tema. A prévia também anima, mesmo sem USB. Nesse tema, **Pausa** vale só para os números. Se os desenhos faltarem, a janela avisa e mantém o tema anterior. Veja [como trocar o personagem](#trocar-o-personagem-do-sprite).

O tema **Batman** usa a tela na horizontal (480 × 320). Gire o LCD 90° no sentido anti-horário a partir da posição vertical, deixando o antigo topo à esquerda. O Bat-Sinal e Gotham são desenhados pelo programa. Para gerar uma prévia sem USB, use `./target/release/turing preview --theme batman gotham.png`. Para enviar ao LCD, use `./target/release/turing run --theme batman` ou selecione **Batman** e clique em **Iniciar**.

![Prévia do tema Batman](batman.png)

O tema **Cassete** também usa a tela na horizontal, girada como no Batman. A fita passa do carretel esquerdo para o direito conforme a RAM, e três medidores mostram CPU, GPU e RAM.

O tema **Planta** segue a mesma posição e mostra a placa-mãe como um desenho técnico. O processador e a placa de vídeo enchem com hachura conforme o uso, e os quatro pentes de memória enchem um por vez. A partir de 90%, a hachura e o número ficam vermelhos.

O tema **Estação** segue a mesma posição e mostra o tempo em instrumentos antigos: temperatura, umidade, vento e a maior chance de chuva das próximas 12 horas. O ponteiro vermelho aponta de onde o vento vem. Os dados vêm do [Open-Meteo](https://open-meteo.com) (CC BY 4.0, gratuito para uso não comercial), que recebe só as coordenadas da cidade. Sem uma cidade escolhida, nada é consultado. Se a leitura tiver mais de 30 minutos, o horário dela aparece no lugar da condição. Depois de 3 horas, os valores viram `--`.

O tema **Linha do dia** usa a mesma posição e a mesma cidade. A curva é a temperatura das próximas 24 horas, e cada barra é a maior chance de chuva em 3 horas, com cor viva a partir de 50%. O rodapé diz quando a chuva é mais provável nas próximas 24 horas, ou "Sem chuva à vista" abaixo de 30%.

O tema **Boletim** usa a tela em pé e a mesma cidade. É a primeira página de um jornal, com uma manchete escolhida pelo tempo, como "CHUVA À TARDE, LEVE GUARDA-CHUVA", os horários mais quente e mais frio e a previsão dos próximos três dias.

O tema **Focas** usa a tela em pé e mostra os contêineres do Podman. Cada um é uma foca: nada enquanto roda, dorme no gelo quando está parado, fica preocupada em água laranja quando o healthcheck falha e tem olhos em X no gelo vermelho quando o contêiner caiu. O tamanho segue a memória, e a água se agita com a CPU, em que 100% é o computador inteiro. Os que têm problema aparecem primeiro, e cabem seis. O app lê os dados a cada 5 segundos com o comando `podman`, sem alterar nada. Contêineres criados com `sudo podman` não aparecem.

O tema **Quadro de luz** mostra os mesmos contêineres como disjuntores: ligado, desligado quando está parado e desarmado quando caiu. A luz amarela avisa que o healthcheck falhou. Os dois ponteiros somam a CPU e a memória de todos os contêineres, inclusive os que não couberam nos seis lugares, e a escala vai até o total do computador.

Para escolher a cidade, abra a aba **Ajustes**, escreva o nome no campo **Cidade** e clique em **Buscar**. Depois da escolha, o campo dá lugar ao nome da cidade e ao botão **Trocar**. Sem cidade, a aba **Temas** mostra um aviso que leva até lá quando um tema de tempo está escolhido. A lista mostra o estado e o país, para separar cidades de mesmo nome. A escolha fica salva e vale também para `turing preview`, `once` e `run`. O tempo é consultado a cada 15 minutos, só com um tema de tempo em exibição ou com a janela aberta. A última leitura fica em `~/.local/state/turing/weather.json`.

O tema **Ampulhetas** mostra quanto resta dos limites do Claude e do Codex. A areia de cima é o que resta das 5 horas, e a lua, o que resta da semana. Com 10% ou menos, a cor muda para vermelho. Embaixo ficam os tokens de hoje: entrada, saída e gravação de cache, sem a releitura de cache. Os dados vêm dos registros que os dois programas guardam neste PC, sem internet nem senha, e são conferidos a cada 10 segundos. Os limites só mudam quando você usa o programa aqui. Se a última leitura tiver mais de uma hora, aparece o horário dela, como `lido 14:10`. Sem dados, aparece `--`.

O tema **Cupom** mostra os mesmos dados como uma nota de mercado, mas com o que já foi **usado**: tokens de hoje, percentuais de 5 horas e da semana, horários de volta e o total. A barra fica vermelha a partir de 90%. O carimbo segue o pior dos quatro limites: `TEM SALDO` abaixo de 70%, `ATENÇÃO` a partir de 70% e `NO FIM` a partir de 90%.

Os limites do Claude precisam ser ativados uma vez, com `~/.local/bin/turing claude ativar`. O comando acrescenta uma barra de status ao Claude Code, que mostra algo como `5 h 68% | semana 41%` e passa esses números ao Turing. Antes de mudar `~/.claude/settings.json`, ele guarda uma cópia em `settings.json.turing-backup`. Se você já usar outra barra de status, ele avisa e não muda nada. Para desfazer, use `turing claude desativar`.

A aba **Imagem** troca o painel por uma foto sua. Clique em **Escolher imagem…** e selecione um PNG ou JPG. Depois de voltar a um tema, a foto continua guardada, e **Exibir imagem** a mostra de novo. A foto ocupa a tela inteira, centralizada e cortada, sem métricas. Com o envio ativo, ela é enviada uma vez e só volta a ser enviada quando você troca de imagem, por isso a **Pausa** fica desativada. Se o arquivo não puder ser aberto, aparece um aviso e a escolha anterior continua. O seletor usa o portal do sistema (`xdg-desktop-portal`). No X11, também é possível arrastar o arquivo para a janela. No Wayland, o arraste não funciona. A imagem escolhida volta na próxima vez que a janela abrir.

A prévia grande muda na hora. Durante o envio, o quadro atual termina com as cores antigas e o próximo quadro completo vai ao LCD com o novo tema, sem esperar a pausa. A janela continua com as cores do desktop, independentemente do tema do painel. A opção `--theme` do terminal continua independente.

### Trocar o personagem do Sprite

Os desenhos ficam em `~/.config/turing/sprites`, ou em `$XDG_CONFIG_HOME/turing/sprites` quando essa variável estiver definida. São três PNGs com fundo transparente, `parado.png`, `andando.png` e `furioso.png`. Cada um traz os quadros da animação lado a lado, todos com a mesma largura. O `sprites.toml` diz quantos quadros há em cada arquivo, de 1 a 24.

```toml
parado = 8
andando = 6
furioso = 6
```

O programa amplia cada quadro em 2×, então ele pode ter até 160 × 70 pixels no arquivo. Os pés devem encostar na borda de baixo, que fica sobre o chão. A janela lê os arquivos de novo quando você troca de tema e volta ao Sprite. Os desenhos não fazem parte do projeto.

### Brilho da tela

Na aba **Ajustes**, arraste **Brilho** de 0% a 100%. A janela começa em 20%. Antes de iniciar, o controle define o valor que será enviado ao abrir a porta. Durante o envio, o ajuste é aplicado entre quadros. A prévia no computador mantém as cores originais.

Parar e iniciar novamente preserva o valor enquanto a janela estiver aberta. A opção `--brightness` do terminal continua independente.

### Pausa entre atualizações

O campo **Pausa**, abaixo do brilho na aba **Ajustes**, define de quantos em quantos segundos o LCD é atualizado. Ele começa em 1 s e aceita inteiros de 1 a 3600. Arraste o campo ou clique nele para digitar. Valores fora da faixa são ajustados ao limite mais próximo. Durante o envio, a nova pausa é contada a partir do início da última atualização. Com 1 s, o relógio e as métricas mudam de segundo em segundo, porque só vai ao LCD o que mudou. A CPU mostra a média desde a última atualização, então uma pausa maior deixa o número mais estável. GPU, RAM e temperaturas mostram o valor no momento da leitura. Ao iniciar e ao trocar de tema, a tela inteira é enviada, o que leva cerca de 2,4 s. **Parar** responde mesmo durante uma pausa longa. Com o envio parado, a prévia na janela continua sendo atualizada a cada segundo. A opção `--interval` do terminal continua independente.

### Preferências salvas

A janela lembra o tema, o brilho, a pausa, a cidade e a imagem escolhida entre sessões. O arquivo guarda só o caminho da imagem, então mantenha a foto no lugar. Com a imagem em exibição, `theme` vale `"imagem"` e `image` traz o caminho. Se a foto ou os desenhos do Sprite sumirem ou não puderem ser abertos, a janela avisa, volta ao tema Sistema e mantém o arquivo até você mudar alguma opção. As escolhas são gravadas em `~/.config/turing/config.toml`, ou em `$XDG_CONFIG_HOME/turing/config.toml` quando essa variável estiver definida. A gravação acontece ao soltar o controle, ao fechar a janela e ao sair. Aberto pela bandeja, o app começa a enviar com essas preferências; com `--janela`, elas só preenchem os controles e o envio espera **Iniciar**.

```toml
# Preferências da janela Turing, salvas automaticamente.
theme = "terminal"
brightness = 20
interval = 1
```

`theme` aceita `sistema`, `terminal`, `sprite`, `batman`, `ampulhetas`, `cupom`, `cassete`, `planta`, `estação`, `linha do dia`, `boletim`, `focas`, `quadro de luz` ou `imagem`, `brightness` aceita de 0 a 100 e `interval` aceita de 1 a 3600. Sem o arquivo, a janela usa o tema Sistema, 20% e 1 s. Se um valor estiver fora da faixa, só ele volta ao padrão. Se o arquivo não for um TOML válido, todos os valores voltam ao padrão. Nos dois casos, a janela mostra um aviso e mantém o arquivo como está até você mudar algum controle. A CLI só lê desse arquivo a cidade dos temas de tempo.

### Indicador USB

A janela atualiza o indicador junto com a prévia. O estado aparece no topo, e a aba **Ajustes** traz a porta e a explicação.

| Estado | Significado |
| --- | --- |
| Tela ausente | Nenhum dispositivo compatível foi identificado no sysfs. |
| Porta não visível | A tela foi detectada, mas o caminho indicado não aparece em `/dev` neste ambiente. |
| Porta presente | O caminho existe. A consulta não verifica permissões nem se a porta está ocupada. |

## Comandos de terminal

O painel usa o relógio local, as métricas do Linux e uma paleta escura padrão. O tema `sistema`, que é o inicial, funciona em qualquer distro. Se existir o arquivo de cores do Omarchy, `~/.local/state/omarchy/current/theme/colors.toml`, ele usa essas cores. O nome antigo do tema, `omarchy`, continua aceito. Os sensores AMD são opcionais. Se faltarem, a temperatura fica em branco e o uso da GPU aparece como `--`.

Feche o monitor Python antes de enviar dados. No terminal, dentro desta pasta, execute primeiro `./target/release/turing detect`, depois `./target/release/turing once`. Confira a orientação e as cores na tela antes de usar o modo contínuo.

| Comando | Função |
| --- | --- |
| `./target/release/turing gui` | Mostra a prévia ao vivo sem USB. Compile os dois executáveis com `./bin/build`. |
| `./target/release/turing detect` | Busca o serial USB35INCHIPSV2 ou o ID USB 1a86:5722 no sysfs. |
| `./target/release/turing preview [--theme T \| --image ARQ] teste.png` | Salva uma prévia sem abrir a serial. `T` pode ser `sistema`, `terminal`, `sprite`, `batman`, `ampulhetas`, `cupom`, `cassete`, `planta`, `estacao`, `linha`, `boletim`, `focas` ou `quadro`. Escolha um arquivo novo. |
| `./target/release/turing once [--theme T \| --image ARQ] [--brightness N]` | Liga a tela e envia um quadro. O brilho aceita inteiros de 0 a 100 e o padrão é 20%. |
| `./target/release/turing run [--theme T] [--brightness N] [--interval S]` | Aplica o brilho ao abrir a porta e atualiza a cada S segundos. No tema `sprite`, S vale só para os números. Ctrl+C encerra as atualizações. |
| `./target/release/turing off` | Desliga a tela. |
| `~/.local/bin/turing claude ativar` | Liga a coleta dos limites do Claude. Use a versão instalada, porque o Claude Code guarda o caminho dela. `claude desativar` desfaz. |

Para mostrar uma foto, use `./target/release/turing once --image foto.jpg`. A imagem, em PNG ou JPG, ocupa a tela inteira, centralizada e cortada, sem métricas, e fotos de celular são giradas conforme o EXIF. O LCD mantém a imagem depois que o comando termina. Para conferir antes, use `./target/release/turing preview --image foto.jpg prévia.png`. `--image` não pode ser combinada com `--theme`. `run --image` é recusado, porque a imagem não muda. Se o arquivo não puder ser lido, o comando para antes de abrir a porta.

Para enviar um quadro com 15% de brilho, execute `./target/release/turing once --brightness 15`. Para manter o painel atualizado com esse brilho, use `./target/release/turing run --brightness 15`. Os dois comandos aceitam inteiros de 0 a 100 e usam 20% quando a opção é omitida.

Para atualizar a cada 3 segundos com brilho de 15%, use `./target/release/turing run --interval 3 --brightness 15`. A opção `--interval` aceita segundos inteiros positivos e o padrão é 1 segundo. O primeiro quadro mantém o tempo de coleta inicial.

## Temas pelo terminal

Use `./target/release/turing preview --theme terminal teste.png` para gerar um PNG com a paleta de fósforo verde. Sem `--theme` ou com `--theme sistema`, a prévia usa o tema Sistema, com a paleta padrão ou as cores do sistema, quando disponíveis. Se omitir o arquivo, o programa tenta criar `preview.png`. Arquivos existentes são preservados.

Para exibir o tema Terminal na tela física, use `./target/release/turing once --theme terminal`. Para manter o painel atualizado, execute o comando abaixo.

```sh
./target/release/turing run --theme terminal --brightness 20 --interval 1
```

A escolha vale para a execução atual. Para voltar ao tema Sistema, encerre o monitoramento com Ctrl+C e execute `./target/release/turing run`. Os três comandos aceitam `sistema`, `terminal`, `sprite`, `batman`, `ampulhetas`, `cupom`, `cassete`, `planta`, `estacao`, `linha`, `boletim`, `focas` e `quadro` e usam `sistema` por padrão.

O tema `sprite` mostra um personagem que reage à CPU: `./target/release/turing run --theme sprite`. Ele fica parado abaixo de 30%, anda de 30% a 70% e se enfurece acima disso, sempre após duas leituras seguidas. Nesse tema, `--interval` vale só para os números. Ao encerrar, o comando mostra quantos quadros por segundo alcançou em cada estado. Com `once`, o personagem aparece parado.

Os temas `ampulhetas` e `cupom` mostram o uso do Claude e do Codex. Antes, [ative os limites do Claude](#tema-do-painel). Com `run`, os registros são conferidos a cada 10 segundos, seja qual for o `--interval`.

Os temas `batman`, `cassete`, `planta`, `estacao` e `linha` saem na horizontal. Veja em [Tema do painel](#tema-do-painel) como girar a tela.

## Diagnóstico

Para trocar de tema, pressione Ctrl+C uma vez e aguarde “Envio encerrado” antes de executar o próximo comando. O app termina o quadro em andamento. Uma segunda interrupção força a saída e pode deixar a imagem incompleta.

O terminal mostra o tema, o brilho, o primeiro envio e, ao encerrar, quantas atualizações foram feitas. Para registrar essas mensagens durante um teste, use `./target/release/turing run --theme terminal 2>>turing.log`. O envio completo indica que o Linux esvaziou a fila serial. A tela não confirma a imagem exibida.

Se sobrar um pedaço de imagem antiga na tela, clique em **Parar** e depois em **Iniciar**, ou troque de tema. Isso envia a tela inteira de novo. No terminal, encerre com Ctrl+C e repita o comando.

Se a tela travar, com faixas coloridas ou uma imagem que não muda mais, feche o programa, desconecte o cabo USB por alguns segundos e conecte de novo. Nesse estado, ela trata tudo o que recebe como desenho e não obedece a comandos.

Se aparecer “Porta ocupada”, pressione Ctrl+C no terminal em que o `turing run` está ativo ou feche o outro monitor antes de repetir o comando. A tentativa recusada deixa a primeira conexão ativa.

O aplicativo detecta o bloqueio de outra instância do Turing e o erro de porta ocupada informado pelo Linux. Programas que abrem a serial sem reservar a porta podem passar despercebidos. Mantenha apenas um monitor ativo.

Se a porta aparecer no sysfs mas estiver ausente em /dev, confira a conexão e execute o programa no terminal do sistema com acesso à USB. Em caso de erro de permissão, verifique as permissões da porta indicada por `detect`.

## Desenvolvimento

Use Rust estável recente, Cargo, pkg-config e Cairo com PNG. Se o Cargo instalado pelo rustup estiver fora do PATH neste PC, use `export PATH="$HOME/.rustup/toolchains/stable-x86_64-unknown-linux-gnu/bin:$PATH"` na sessão.

```sh
./bin/build
cargo test --locked
cargo test --locked --manifest-path gui/Cargo.toml --release --target-dir target
```

Veja o [fluxo de verificação](docs/fluxo.md) para formatação, Clippy e testes específicos.

- `src/metrics.rs` coleta dados de /proc e /sys.
- `src/palette.rs` define a paleta padrão e lê as cores do Omarchy, quando existem.
- `src/panel.rs` desenha a mesma imagem para PNG e LCD. O Batman, o Ampulhetas, o Cupom, o Cassete, o Planta, o Estação, o Linha do dia, o Boletim, o Focas e o Quadro de luz ficam em `src/panel/`.
- `src/usage.rs` lê o uso do Claude e do Codex. `src/claude.rs` cuida da barra de status que traz os limites do Claude.
- `src/scene.rs`, `src/scene/`, `src/show.rs`, `src/sprite.rs` e `src/partial.rs` cuidam do tema Sprite.
- `src/picture.rs` abre a imagem própria.
- `src/usb.rs` identifica a tela e consulta a presença da porta sem abri-la.
- `src/display.rs` configura a porta a 115200 com RTS/CTS e envia RGB565 little-endian.
- `gui/src/ui.rs` desenha a janela e as abas. `gui/src/preview.rs` cuida da prévia e do envio.
- `gui/src/session.rs` guarda o envio e as preferências entre janelas. `gui/src/tray.rs` é o ícone da bandeja, e `gui/src/instance.rs` garante uma instância só.

O protocolo segue os arquivos `library/lcd/lcd_comm_rev_a.py` e `library/lcd/lcd_comm.py` do projeto local turing-smart-screen-python. A versão inicial assume 3,5″ e não envia reset nem consulta o tamanho. Outros modelos podem compartilhar o ID USB. Os testes usam um pseudoterminal Linux e dispensam a tela.

## Licença

Este programa é software livre, distribuído sob a [GNU General Public License](LICENSE), versão 3 ou, a seu critério, qualquer versão posterior. Ele é oferecido sem nenhuma garantia.
