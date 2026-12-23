# Sprite reativo — plano de implementação

> **Para agentes:** use superpowers:executing-plans, na própria sessão. Uma tarefa por vez, com o OK do usuário entre elas, conforme o [AGENTS.md](../../../AGENTS.md). O projeto não é um repositório git, então não há commits. Cada tarefa termina com a verificação completa do [fluxo](../../fluxo.md) e a atualização da [retomada](../../tarefas.md#retomada).

**Objetivo:** um tema **Sprite** com um personagem 16-bit que fica parado, anda ou se enfurece conforme a CPU, junto com o relógio e as métricas.

**Arquitetura:** a tela é desenhada inteira em memória e comparada com uma cópia do que o LCD mostra. Só os retângulos que mudaram são enviados, com o personagem em primeiro lugar e um limite de bytes para o resto. A CLI e a janela usam o mesmo código em `src/`.

**Tecnologias:** Rust 2024, Cairo 0.18, `image` 0.25, `toml` 1 (novo no crate raiz), egui/eframe 0.31.

**Design:** [2026-12-18-sprite-reativo-design.md](../specs/2026-12-18-sprite-reativo-design.md)

## Restrições gerais

- Uso somente neste PC. Os sprites ficam em `~/.config/turing/sprites/` e **não entram no projeto**. Os testes geram imagens próprias.
- Ampliação **2×**, sem suavizar. No máximo **6 quadros/s**.
- Estados: CPU **abaixo de 30** parado, **de 30 a 70** andando, **acima de 70** furioso. A troca exige **duas leituras seguidas**, com uma leitura por segundo.
- Faixas da tela, alteradas pelo usuário em 18/12/2026: sem relógio, personagem de 10 a 160 com os pés na linha **150**, métricas de 160 a 480. Isso substitui as medidas descritas na T29.
- Somente a thread de envio escreve na porta, e cada retângulo termina inteiro antes de qualquer outro comando.
- Omarchy, Terminal e Imagem continuam com o comportamento e os bytes atuais.
- Metas no LCD: ao menos **5 quadros/s** andando com métricas, nenhum intervalo acima de **300 ms** depois do primeiro quadro, e menos de **3%** da CPU total.
- Toda mensagem para o usuário é em português do Brasil.

## Pontos de atenção na revisão

1. **Voltar de outro tema ou da imagem:** o LCD tem outra coisa na tela, então a cópia não vale mais. O próximo envio precisa ser a tela inteira. Testado na T31.
2. **Muitos números mudando sem parar:** nenhum pedaço pode ficar esperando para sempre. Testado na T27.
3. **Pasta ausente, PNG com largura que não divide pela quantidade, quantidade zero ou quadro maior que a faixa:** aviso claro e tema anterior mantido. Testado na T28 e na T31.
4. **CPU oscilando perto do limite:** o personagem não pode alternar a cada segundo. Testado na T28.
5. **Janela oculta ou minimizada com o envio ativo:** o LCD continua animando. Testado na T31 e na verificação manual.

---

### T27: Envio por partes

**Arquivos:** criar `src/partial.rs`. Modificar `src/lib.rs` e `src/display.rs`.

**Interfaces que produz:**
- `pub struct Rect { pub x: usize, pub y: usize, pub w: usize, pub h: usize }`, com `Clone, Copy, Debug, PartialEq`.
- `display::send_rect(out: &mut impl Write, pixels: &[u16], rect: Rect) -> io::Result<()>`. `pixels` é a tela inteira em RGB565, linha a linha. O cabeçalho empacota x, y, x final e y final em 10 bits cada, mais 197. `display::send` continua existindo, com os mesmos bytes.
- `partial::pixels(surface: &mut ImageSurface) -> Result<Vec<u16>, String>`.
- `partial::Painter`, com `new()`, `reset(&mut self)`, `plan(&mut self, wanted: &[u16], stage: Range<usize>) -> Vec<Rect>` e `sent(&mut self, wanted: &[u16], rect: Rect)`.

**Regras de `plan`:**
- Sem cópia da tela, depois de `new` ou `reset`, devolve só a tela inteira.
- O primeiro retângulo é a menor área que cobre todas as diferenças dentro de `stage`, se houver.
- Fora de `stage`, divide a tela em blocos de 20 × 20, une blocos vizinhos da mesma linha e devolve pedaços até somar `BUDGET = 6 * 1024` bytes. A busca continua de onde a anterior parou e dá a volta.
- A cópia só muda em `sent`, depois que o retângulo foi escrito.

- [x] **Passo 1: testes que falham.**
  - `rect_header_matches_the_protocol`: a tela inteira dá `[0, 0, 4, 253, 223, 197]`, e seus bytes são iguais aos de `display::send` para a mesma superfície. `Rect { x: 112, y: 192, w: 96, h: 96 }` dá `[28, 12, 3, 61, 31, 197]` e 18.432 bytes de pixels.
  - `first_plan_is_the_whole_screen`, também depois de `reset`.
  - `stage_rect_covers_old_and_new_positions`: um quadrado de 40 × 40 vai de (100, 200) para (110, 200). O plano é exatamente `Rect { x: 100, y: 200, w: 50, h: 40 }`.
  - `unchanged_screen_sends_nothing`.
  - `metrics_respect_the_budget_and_all_arrive`: com tudo fora de `stage` alterado, cada plano soma no máximo 6.144 bytes, e aplicar planos em sequência termina com a cópia igual à tela pedida.
  - `busy_pieces_do_not_starve_the_others`: a linha 0 muda a cada plano e a linha 460 muda uma vez. A linha 460 é enviada em no máximo 60 planos.
- [x] **Passo 2:** `cargo test --locked partial` falha.
- [x] **Passo 3:** implementar.
- [x] **Passo 4:** todos os testes e o clippy da raiz passam.

### T28: Sprites e estados

**Arquivos:** criar `src/sprite.rs` e `examples/recortar_folha.rs`. Modificar `src/lib.rs` e `Cargo.toml` (`toml = "1"`), e atualizar o `gui/Cargo.lock` com `./bin/build`.

**Interfaces que produz:**
- `pub enum Mood { Calm, Walking, Furious }`, com `Clone, Copy, Debug, PartialEq`. Arquivos: `parado.png`, `andando.png` e `furioso.png`.
- `sprite::folder() -> Option<PathBuf>`, com `XDG_CONFIG_HOME` e reserva em `~/.config`, seguido de `turing/sprites`.
- `Sprites::load(dir: &Path) -> Result<Sprites, String>` e `frames(&self, mood: Mood) -> &[ImageSurface]`, em ARGB32 e já ampliados 2×.
- `MoodTracker::new()` e `update(&mut self, cpu: Option<u64>) -> Mood`. Começa em `Calm`. `None` mantém o estado e zera a contagem.

**Formato:** `sprites.toml` tem `parado = N`, `andando = N` e `furioso = N`, de 1 a 24. A largura do PNG precisa ser múltipla de N. O quadro ampliado cabe em 320 × 190.

- [x] **Passo 1: testes que falham.**
  - `frames_are_split_and_doubled`: uma tira de 3 quadros de 10 × 12, em vermelho, verde e azul, com o canto transparente. Resulta em 3 superfícies de 20 × 24, com a cor certa no centro e alfa 0 no canto.
  - `bad_folders_are_explained`: pasta ausente, `sprites.toml` ausente, quantidade 0, largura 31 para 3 quadros e quadro de 200 × 100. Cada erro cita o arquivo ou a pasta.
  - `mood_needs_two_readings_in_a_row`: a sequência 10, 50, 10, 50, 50 dá `Calm` quatro vezes e depois `Walking`. Depois, 71 e 71 dão `Walking` e `Furious`. Valores 29, 30, 70 e 71, cada um repetido a partir do zero, dão `Calm`, `Walking`, `Walking` e `Furious`.
- [x] **Passo 2:** `cargo test --locked sprite` falha.
- [x] **Passo 3:** implementar `src/sprite.rs`.
- [x] **Passo 4: recorte da folha.** `cargo run --release --example recortar_folha -- FOLHA.png PASTA` separa os quadros pelas colunas vazias, ignora ilhas com menos de 200 pixels, troca `#00FFFF` por transparente e alinha todos pela base e pelo centro. Recusa uma `PASTA` que já tenha os arquivos.

  | Saída | Área da folha (x, y) | Quadros usados, contando de 0 |
  | --- | --- | --- |
  | parado | 0 a 490, 20 a 72 | 0, 2, 4, 6, 8, 10 |
  | andando | 0 a 950, 195 a 248 | 0, 3, 6, 10, 13, 16 |
  | furioso | 0 a 640, 1275 a 1342 | 3, 4, 5, 6, 7, 8 |

- [x] **Passo 5:** gerar a pasta do usuário e conferir as três tiras por imagem. Ajustar os índices se o ciclo do andar não fechar. Mostrar o resultado ao usuário.
- [x] **Passo 6:** todos os testes e o clippy passam, e `./bin/build` atualiza o `gui/Cargo.lock`.

**Desvios na implementação:** o recorte segue o contorno de cada figura, porque linhas vizinhas invadem as áreas. O "parado" usa 0, 3, 5, 8, 10, 8, 5, 3, em ida e volta, e o "andando" usa 0, 3, 7, 10, 13, 17. "Parado" e "furioso" são alinhados pelos pés, e "andando" pelo centro de massa.

### T29: Desenho do tema e prévia em PNG

**Arquivos:** criar `src/scene.rs`. Modificar `src/lib.rs`, `src/palette.rs`, `src/main.rs`, `gui/src/config.rs` e `tests/preview.rs`.

**Interfaces:**
- Consome `Sprites` e `Mood` (T28).
- Produz `scene::STAGE: Range<usize> = 110..310` e `scene::draw(stats: &Stats, palette: &Palette, sprite: &ImageSurface) -> Result<ImageSurface, cairo::Error>`.
- `Theme::Sprite`, com nome `"Sprite"`, texto `sprite` e a paleta do Omarchy. `Theme::ALL` **continua com dois itens até a T32**. Até lá, `config.rs` trata `sprite` como tema desconhecido.

**Desenho:** segue o esboço aprovado. Relógio centralizado, com 54 px. Chão de 280 × 3 na linha 300. Três linhas a partir de 322, a cada 51 px, com nome, detalhe, porcentagem à direita e barra de 280 × 8.

- [x] **Passo 1: testes que falham.**
  - `sprite_stands_on_the_floor_and_stays_on_stage`: um sprite opaco de 104 × 128 fica centralizado, com a última linha em 299. Trocar de sprite não altera nenhum pixel fora de `STAGE`.
  - `changing_stats_does_not_touch_the_stage`: CPU de 5 para 100, GPU ausente e outro horário só alteram pixels fora de `STAGE`.
  - Em `tests/preview.rs`, `sprite_theme_preview`: com `XDG_CONFIG_HOME` temporário e sprites gerados, `preview --theme sprite saida.png` cria 320 × 480. Sem a pasta, sai com código 1, cita o caminho e não cria o arquivo.
- [x] **Passo 2:** os testes falham.
- [x] **Passo 3:** implementar. `once --theme sprite` envia a tela inteira com o primeiro quadro parado e carrega os sprites antes de abrir a porta. `run --theme sprite` é recusado com "A animação chega na próxima etapa. Use once --theme sprite.", removido na T30.
- [x] **Passo 4:** todos os testes passam. Gerar uma prévia com os sprites reais e mostrar ao usuário.

### T30: Animação pelo terminal

**Arquivos:** criar `src/show.rs`. Modificar `src/lib.rs` e `src/main.rs`.

**Interfaces:**
- Consome `Painter` (T27), `Sprites` e `MoodTracker` (T28) e `scene::draw` (T29).
- Produz `Show::new(sprites: Sprites, interval: Duration) -> Show`, `set_interval(&mut self, Duration)`, `reset(&mut self)`, `mood(&self) -> Mood` e:
  - `step(&mut self, now: Instant, sample: &mut dyn FnMut() -> Result<Stats, String>) -> Result<ImageSurface, String>`: lê a CPU a cada 1 s, atualiza os números mostrados a cada `interval` e avança um quadro da animação. Uma troca de estado recomeça no quadro 0.
  - `transmit(&mut self, out: &mut impl Write, frame: &mut ImageSurface) -> io::Result<usize>`: envia os retângulos do plano e devolve os bytes.
- `show::FRAME: Duration` de 1/6 s.

- [x] **Passo 1: testes que falham**, com horários e leituras simulados e um `Vec<u8>` como saída.
  - `mood_changes_the_animation`: com a CPU a 90, o estado vira `Furious` na segunda leitura, e o quadro mostra o sprite furioso.
  - `interval_holds_the_numbers_but_not_the_character`: com intervalo de 60 s, só pixels dentro de `STAGE` mudam.
  - `screen_rebuilt_from_the_bytes_matches_the_drawing`: um decodificador de teste aplica todos os retângulos de 60 passos numa tela simulada. Ao repetir o último quadro até o plano ficar vazio, a tela simulada é idêntica ao desenho.
- [x] **Passo 2:** os testes falham.
- [x] **Passo 3:** implementar. `run --theme sprite` chama `step`, `transmit` e `tcdrain`, e espera o que faltar para completar `FRAME`. SIGINT e SIGTERM são tratados entre passos. Ao encerrar, informa os quadros por segundo e o maior intervalo.
- [x] **Passo 4:** todos os testes e o clippy passam.
- [x] **Passo 5: LCD físico, com o usuário.** Rodar por 60 s, com carga de CPU no meio. Conferir as metas de velocidade, intervalo e CPU. O usuário confirma que não há listras, rastro nem números quebrados.

### T31: Animação na thread da janela

**Arquivos:** modificar `gui/src/preview.rs`.

**Interfaces:**
- Consome `Show` (T30) e `Sprites::load` (T28).
- `Preview::spawn` passa a receber também `sprites: Option<PathBuf>`, para os testes usarem outra pasta.
- `Frame` ganha `sprite: Option<ColorImage>`, e `Preview` ganha `pub sprite: Option<TextureHandle>`.
- Uma falha ao carregar os sprites volta ao tema anterior e preenche `notice`, com a mesma proteção contra respostas atrasadas usada na imagem.

**Regras:** com Sprite escolhido e sem imagem em exibição, a thread acorda a cada `FRAME`, com ou sem porta. As miniaturas dos painéis continuam a cada 1 s. Trocar de tema, entrar ou sair da imagem e iniciar o envio chamam `reset`. Parar, brilho e fechar são atendidos entre passos.

- [x] **Passo 1: testes que falham**, no pseudoterminal.
  - `sprite_theme_sends_a_full_frame_then_small_ones`: o primeiro retângulo é a tela inteira e os três seguintes são menores.
  - `coming_back_to_the_sprite_redraws_the_whole_screen`, a partir de Terminal e da imagem.
  - `sprite_preview_animates_without_usb`: em 2 s, a textura recebe ao menos 8 imagens e a porta não é aberta.
  - `missing_sprites_keep_the_previous_theme`: `settings().theme` volta a Terminal e `notice` cita a pasta.
  - `stop_during_the_animation_finishes_the_rectangle`.
- [x] **Passo 2:** os testes falham.
- [x] **Passo 3:** implementar.
- [x] **Passo 4:** os testes atuais e os novos passam, e o clippy da GUI passa.

### T32: Miniatura, preferências e fechamento

**Arquivos:** modificar `src/palette.rs`, `gui/src/main.rs`, `gui/src/config.rs`, `README.md`, `docs/arquitetura.md` e `docs/tarefas.md`.

- [x] **Passo 1: testes que falham.**
  - `sprite_item_is_the_third_thumbnail`: quatro miniaturas sem sobreposição em 300 × 260, 520 × 600 e 960 × 528, com ao menos 40 px de altura. Lado a lado, cada uma tem no máximo 30 px de largura. Clicar em Sprite escolhe o tema.
  - `pause_stays_enabled_with_the_sprite`, com a dica "Segundos entre as atualizações dos números. O personagem não para.".
  - `sprite_theme_round_trips` em `config.rs`, com `theme = "sprite"`.
- [x] **Passo 2:** os testes falham.
- [x] **Passo 3:** implementar. `Theme::ALL` passa a ter três itens, e `config.rs` aceita `sprite`.
- [x] **Passo 4:** verificação completa, janela no compositor invisível e `./bin/install`. O AppImage não precisa ser refeito.
- [x] **Passo 5: com o usuário**, na janela e no LCD: animar, trocar entre os quatro itens, mudar o brilho, ocultar a janela por 30 s, parar e fechar.
- [x] **Passo 6:** atualizar as docs e mover T27 a T32 para Concluído.
