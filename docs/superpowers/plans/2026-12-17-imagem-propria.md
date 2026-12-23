# Imagem própria na tela — plano de implementação

> **Para agentes:** use superpowers:executing-plans. Uma tarefa por vez, com o OK do usuário entre elas, conforme o [AGENTS.md](../../../AGENTS.md). Os passos usam caixas `- [ ]`. O projeto não é um repositório git, então não há commits. Cada tarefa termina com a verificação completa do [fluxo](../../fluxo.md) e a atualização da [retomada](../../tarefas.md#retomada).

**Objetivo:** permitir escolher uma imagem PNG ou JPG que ocupa a tela inteira, sem métricas, pela janela e pelo terminal.

**Arquitetura:** um módulo compartilhado `src/picture.rs` transforma um arquivo numa superfície Cairo de 320 × 480, que segue pelo mesmo caminho RGB565 dos painéis. Na GUI, a thread de envio decodifica e guarda a imagem e só a transmite quando algo muda. A janela ganha um terceiro item na coluna de miniaturas, com seletor do portal e arrastar e soltar.

**Tecnologias:** Rust 2024, `image` 0.25 (`png`, `jpeg`), Cairo 0.18, egui/eframe 0.31, `rfd` 0.17 (`xdg-portal`), `toml` e `serde`.

**Design:** [2026-12-17-imagem-propria-design.md](../specs/2026-12-17-imagem-propria-design.md)

## Restrições gerais

- Com a imagem escolhida, a tela mostra **somente a imagem**. Nenhuma métrica aparece por cima.
- A imagem é enquadrada **centralizada, cobrindo 320 × 480, com corte do excedente e sem distorção**.
- Formatos: **PNG e JPG**. A orientação EXIF é respeitada e a transparência é composta sobre **preto**.
- Somente a thread de envio escreve na porta, e cada quadro termina inteiro, com 6 bytes de cabeçalho e 307.200 de pixels, antes de outro comando.
- A prévia funciona sem USB e abrir a janela não inicia o envio.
- No TOML, `theme = "imagem"` e `image = "/caminho"`.
- Na CLI, `--image` não pode ser combinado com `--theme`. `run --image` é recusado com a mensagem "Use once --image".
- Toda mensagem para o usuário é em português do Brasil.

## Pontos de atenção na revisão

1. **Foto grande, de 12 MP ou mais:** a janela não pode congelar durante a decodificação. A decodificação fica na thread de envio, e a T24 testa que `update` continua retornando.
2. **Arquivo que não é imagem ou JPG truncado:** a escolha anterior continua e aparece um aviso. Testado na T22 (`load`) e na T24 (rejeição).
3. **Imagem salva apagada entre sessões:** a janela abre no Omarchy, mostra o aviso e não regrava o arquivo. Testado na T26.
4. **Caminho com espaços ou acentos:** funciona do seletor ao TOML. Testado na T26 (ida e volta) e na T23 (CLI).
5. **Trocar de imagem durante um quadro:** o quadro atual termina e o próximo traz a imagem nova. Testado na T24 no pseudoterminal.

---

### T22: Carregar e enquadrar a imagem

**Arquivos:**
- Criar `src/picture.rs` com testes no próprio módulo.
- Modificar `src/lib.rs` (`pub mod picture;`) e `Cargo.toml`: `image = { version = "0.25", default-features = false, features = ["png", "jpeg"] }`.

**Interfaces:**
- Produz `pub fn load(path: &Path) -> Result<cairo::ImageSurface, String>`: uma superfície RGB24 de `panel::WIDTH` × `panel::HEIGHT`. As mensagens de erro citam o caminho e dizem "não foi possível abrir" ou "formato não suportado".

- [x] **Passo 1: escrever os testes que falham.** Gere as imagens nos testes com o crate `image` num diretório temporário.
  - `wide_image_is_cropped_in_the_center`: imagem de 960 × 480, com a faixa esquerda (0..320) vermelha, a central (320..640) verde e a direita azul. O resultado tem 320 × 480 e os pixels (5, 240) e (314, 240) são verdes.
  - `tall_image_is_cropped_in_the_center`: imagem de 320 × 960, com o terço de cima vermelho, o do meio verde e o de baixo azul. Os pixels (160, 5) e (160, 474) são verdes.
  - `small_image_is_enlarged_to_cover`: imagem de 32 × 48, toda de uma cor. O resultado tem 320 × 480 com essa cor nos quatro cantos.
  - `transparent_png_is_drawn_over_black`: PNG RGBA totalmente transparente. O pixel central é 0x000000.
  - `exif_orientation_is_applied`: JPEG de 48 × 32, com metade esquerda vermelha e direita azul, e um segmento APP1 `Exif\0\0` com a tag 0x0112 = 6, inserido logo após o SOI pelo helper `jpeg_with_orientation(bytes, 6)`. Depois da rotação de 90° no sentido horário, o topo da saída é vermelho e a base é azul.
  - `missing_or_invalid_file_is_reported`: um arquivo ausente e um arquivo `foto.jpg` com o texto "não é imagem" retornam `Err` contendo o nome do arquivo. Um JPEG truncado na metade também retorna `Err`.
- [x] **Passo 2:** `cargo test --locked picture` falha porque o `load` não existe.
- [x] **Passo 3: implementar `load`.** Use `ImageReader::open(path)?.with_guessed_format()`, depois `into_decoder()`, `orientation()`, `DynamicImage::from_decoder` e `apply_orientation`. Calcule a escala com `max(320/w, 480/h)` e redimensione com `imageops::resize` usando `FilterType::CatmullRom`. Corte no centro e componha o alfa sobre preto. Escreva na superfície Cairo RGB24 como palavras `0x00RRGGBB` no endianness nativo, o mesmo formato que `display::send` lê.
- [x] **Passo 4:** `cargo test --locked picture` passa, e o `cargo clippy` da raiz passa sem avisos.

### T23: `--image` na CLI

**Arquivos:**
- Modificar `src/main.rs`: `parse_options`, `preview`, `monitor`, o texto de ajuda e os testes internos.
- Modificar `tests/preview.rs`, com um teste de integração.

**Interfaces:**
- Consome `picture::load` (T22).
- `DisplayOptions` ganha `image: Option<PathBuf>`. `send_frame` passa a receber um `&mut cairo::ImageSurface` já desenhado.

- [x] **Passo 1: escrever os testes que falham.**
  - Nos testes internos, `image_option_rules`:
    - `parse_options("once", ["--image", "a b.jpg"])` dá `image == Some("a b.jpg")`;
    - `["--image", "x", "--theme", "terminal"]` dá erro contendo "--image" e "--theme";
    - `parse_options("run", ["--image", "x"])` dá erro contendo "Use once --image";
    - `--image` repetido dá erro.
  - Em `tests/preview.rs`, `preview_with_image_writes_the_cropped_picture`: crie `foto com espaço.png` de 640 × 480 toda azul e rode `turing preview --image "foto com espaço.png" saida.png`. A saída tem 320 × 480 e o pixel (10, 10) é 0x0000ff. Com um arquivo inválido, o código de saída é 1, o stderr cita o nome do arquivo e nenhuma saída é criada.
- [x] **Passo 2:** `cargo test --locked` falha nesses testes.
- [x] **Passo 3: implementar.**
  - `preview` aceita `--image ARQ` no lugar de `--theme NOME` e não coleta métricas quando há imagem.
  - Em `monitor`, a imagem é carregada **antes** de abrir a porta, para que um erro não toque no LCD. `once --image` envia a imagem uma vez.
  - A ajuda passa a listar `turing preview [--theme T | --image ARQ] [arquivo.png]` e `turing once [--theme T | --image ARQ] [--brightness N]`.
- [x] **Passo 4:** `cargo test --locked` e `cargo clippy --locked --all-targets -- -D warnings` passam.

### T24: Imagem na thread de envio da janela

**Arquivos:**
- Modificar `gui/src/preview.rs`.
- Ajustar `gui/src/main.rs` e `gui/src/config.rs` só no necessário para compilar, porque `Settings` deixa de ser `Copy`.

**Interfaces:**
- Consome `turing::picture::load` (T22).
- Produz:
  - `Settings` com os campos novos `pub image: Option<PathBuf>` e `pub show_image: bool`. Ele passa a derivar `Clone`, sem `Copy`. O padrão é `image: None` e `show_image: false`.
  - `Preview::settings(&self) -> Settings`, que clona, e `Preview::apply(&mut self, settings: &Settings)`.
  - O comando interno `Command::Image(Option<PathBuf>)`. `Some` exibe a imagem e `None` volta ao painel do `theme`.
  - `pub picture: Option<TextureHandle>` em `Preview`, a miniatura da imagem aceita.
  - `pub notice: Option<String>` em `Preview`, o aviso de imagem rejeitada. A T25 o mostra e a T26 o reaproveita para avisos de preferências.
  - A saída da thread passa a ser `struct Frame { panels: Vec<ColorImage>, picture: Option<(u64, Arc<ColorImage>)> }`. O `u64` é uma versão: a textura só é recriada quando ela muda.
- Regras da thread:
  - Ao receber `Image(Some(p))`, decodifica com `picture::load`. Se falhar, envia `(p, erro)` por um canal `rejections` e mantém o estado anterior.
  - Com `show_image` ativo e a porta aberta, transmite só quando há um quadro pendente, marcado ao iniciar, ao trocar de imagem e ao voltar para a imagem. A amostra das miniaturas continua a cada 1 s.
  - O brilho continua funcionando como antes.
  - Em `update`, uma rejeição restaura `image` e `show_image` aos últimos valores aceitos e preenche `notice`.

- [x] **Passo 1: escrever os testes que falham.** Use os helpers `simulated_port` e `rgb565` que já existem.
  - `image_mode_sends_one_frame_and_resends_only_on_change`, no pseudoterminal:
    - `apply` com uma imagem vermelha (PNG temporário) e `show_image` ativo, depois `toggle`;
    - lê 34 bytes e mais 307.200 bytes, todos `rgb565(0xff0000)`;
    - fica 1,5 s sem bytes, com `interval` em 1;
    - troca para uma imagem azul **antes** de ler os pixels de um quadro: esse quadro termina vermelho e o seguinte chega completo e azul;
    - volta ao painel Terminal: o próximo quadro chega e tem o fundo do Terminal.
  - `rejected_image_keeps_the_previous_choice`: `apply` com uma imagem válida e depois com `foto.jpg` contendo texto. Após `update` em laço, por no máximo 3 s, `settings().image` volta a ser o caminho válido, `notice` contém "foto.jpg" e a porta não foi aberta.
  - `large_image_does_not_block_update`: uma imagem de 4000 × 3000. `apply` e `update` retornam em menos de 50 ms cada. `picture` fica `Some` em até 5 s.
- [x] **Passo 2:** `cargo test --locked --manifest-path gui/Cargo.toml --release --target-dir target preview::` falha.
- [x] **Passo 3: implementar** conforme as interfaces e regras acima. Os testes atuais que usam `Settings` por cópia passam a usar `.clone()` ou `&`.
- [x] **Passo 4:** os 30 testes atuais da GUI e os novos passam, e o clippy da GUI passa.

### T25: Item Imagem, seletor e arrastar e soltar na janela

**Arquivos:**
- Modificar `gui/src/main.rs`: `theme_picker`, `controls`, `show_window` e `Turing::update`.
- Modificar `gui/Cargo.toml`: `rfd = { version = "0.17", default-features = false, features = ["xdg-portal", "wayland"] }`.

**Interfaces:**
- Consome `Settings.image`, `Settings.show_image`, `Preview::picture` e `Preview::notice` (T24).
- `show_window` passa a receber `picture: Option<&TextureHandle>` e `notice: Option<&str>` e passa a retornar `#[derive(Default)] struct Clicks { toggle: bool, choose_image: bool }`.

- [x] **Passo 1: escrever os testes que falham** no estilo dos testes atuais de egui.
  - `image_item_is_the_third_thumbnail`: nos três tamanhos de janela já testados, há três miniaturas sem sobreposição. Sem imagem, o terceiro item exibe "Escolher imagem…" ou tem esse texto como dica, e clicar nele retorna `choose_image == true` sem mudar `show_image`. Com `picture` e `image` presentes, clicar ativa `show_image` e clicar em Omarchy o desativa, preservando `image`.
  - `pause_is_disabled_in_image_mode`: com `show_image` ativo, arrastar o campo Pausa não altera `interval`.
  - `notice_is_shown_in_the_warning_row`: com `notice` igual a `Some("x.jpg inválida")`, o texto aparece. Com `notice` e `Transmission::Failed` ao mesmo tempo, aparece o erro de transmissão.
  - O botão **Escolher imagem…** fica abaixo da coluna quando há imagem, para permitir trocar de arquivo. Inclua-o na verificação de sobreposição.
- [x] **Passo 2:** os testes da GUI falham.
- [x] **Passo 3: implementar.**
  - Com `choose_image`, `Turing` abre `rfd::AsyncFileDialog` numa thread própria, com filtro "Imagens" para `png`, `jpg` e `jpeg`. O resultado volta por um canal lido em `update`, que define `image` e ativa `show_image`. Se o portal falhar, `notice` recebe "Seletor de arquivos indisponível. Arraste a imagem para a janela."
  - Ao soltar um arquivo na janela, lido por `ctx.input(|i| i.raw.dropped_files.clone())`, a janela faz o mesmo com o primeiro caminho.
- [x] **Passo 3a: verificação manual.** Abra a janela, use o seletor do portal no Omarchy e arraste um arquivo. Peça um print ao usuário.
- [x] **Passo 4:** todos os testes e o clippy da GUI passam.

**Desvios na implementação (18/12/2026):**
- O `rfd` ficou só com `xdg-portal`, sem `wayland` e sem janela mãe, para não guardar ponteiros da janela numa thread que pode durar mais que ela.
- O arraste só existe no X11. No Wayland, o aviso de seletor indisponível orienta a instalar o portal.
- **Escolher imagem…** aparece sempre, mesmo sem imagem. O item vazio mostra "+". Em janelas baixas, as miniaturas ficam lado a lado.
- `show_window` recebe um `Screen` com os dados de leitura, para não passar de sete argumentos.
- `Command::Image` ganhou `show`, para decodificar a imagem salva e mostrar a miniatura com um painel escolhido.

### T26: Salvar a imagem nas preferências e fechar o ciclo

**Arquivos:**
- Modificar `gui/src/config.rs`, `gui/src/main.rs` (avisos de preferências por `notice`), `README.md`, `docs/arquitetura.md` e `docs/tarefas.md`.

**Interfaces:**
- Consome `Settings` (T24) e `notice` (T25).
- No TOML, `theme = "imagem"` exige `image`. Ao gravar com `show_image` ativo, `theme` recebe `"imagem"` e `image` recebe o caminho. Sem ele, `theme` recebe o nome do painel e `image` recebe o último caminho, se houver.

- [x] **Passo 1: escrever os testes que falham** em `config.rs`.
  - `image_choice_round_trips`: um caminho com espaço e acento, `/tmp/minhas fotos/praia ção.jpg`, com `show_image` ativo, faz ida e volta idêntica.
  - `image_theme_without_path_falls_back`: `theme = "imagem"` sem `image` resulta em Omarchy, com aviso contendo "imagem".
  - `missing_saved_image_falls_back_without_rewriting`: o arquivo aponta para uma imagem inexistente. `Store::open` devolve `show_image == false` e um aviso com o caminho, e `keep` com essas mesmas configurações não regrava o arquivo.
- [x] **Passo 2:** os testes falham.
- [x] **Passo 3: implementar.** A existência do arquivo de imagem é checada no `load`. Os avisos de preferências passam a usar `notice`, em vez de `Transmission::Failed`.
- [x] **Passo 4: verificação completa.**
  - Rode o fluxo inteiro, com `./bin/build`, `./bin/install` e `./bin/appimage`.
  - Teste o seletor do portal dentro do AppImage, num contêiner com tela ou aqui. **Pendente: depende do usuário.**
  - Atualize o README (seção "Imagem própria"), a arquitetura e a retomada, e mova T22–T26 para Concluído.
