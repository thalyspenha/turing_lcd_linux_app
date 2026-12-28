# Tema Estação: plano de implementação

> **Para agentes:** use superpowers:executing-plans. Uma tarefa por vez, com o OK do usuário entre elas, conforme o [AGENTS.md](../../../AGENTS.md). Só faça commit se o usuário pedir. Cada tarefa termina com a verificação completa do [fluxo](../../fluxo.md) e a atualização da [retomada](../../tarefas.md#retomada).

**Objetivo:** mostrar no LCD o tempo da cidade escolhida, no tema Estação, com a base que a Linha do dia e o Boletim vão reaproveitar.

**Arquitetura:** `src/weather.rs` consulta o Open-Meteo numa thread própria e entrega um `Weather` pronto. O tema é um arquivo em `src/panel/` que só desenha. A janela escolhe a cidade e diz à thread quando consultar.

**Tecnologias:** Rust 2024, Cairo, egui, `serde_json` 1, `ureq` 3 (`default-features = false`, `features = ["rustls"]`).

**Design:** [2026-12-28-tema-tempo-design.md](../specs/2026-12-28-tema-tempo-design.md)

## Restrições gerais

- Nenhuma mudança em `src/display.rs` e `src/partial.rs`. O desenho e o envio nunca esperam a rede.
- Consulta a cada 15 min, nova tentativa em 1 min após falha, limite de 10 s por pedido.
- Sem cidade escolhida, nenhuma consulta de previsão. `User-Agent` genérico, sem dados do usuário.
- Os testes nunca usam a internet nem os arquivos do usuário: a função de consulta e os caminhos são parâmetros.
- Textos em português do Brasil.

## Pontos de atenção na revisão

1. **Resposta incompleta ou que não é JSON** (portal de Wi-Fi): vira falha e mantém a leitura anterior. T47, `bad_answers_keep_the_last_reading`.
2. **Troca de cidade durante uma consulta:** a resposta da cidade antiga é descartada. T47, `late_answer_for_another_city_is_dropped`.
3. **Fechar o app sem rede:** não espera os 10 s. T47, `dropping_the_watcher_does_not_wait_for_the_network`.
4. **Temperatura negativa ou fora da escala:** o número fica certo, `-0` vira `0`, e a coluna para no limite. T48, `cold_and_heat_stay_inside_the_thermometer`.
5. **Virada do dia sem internet:** mín e máx passam a ser as do dia novo. T47, `today_follows_midnight`.

---

### T47: Leitura do tempo

**Arquivos:** criar `src/weather.rs` e `src/preferences.rs`. Modificar `src/lib.rs`, `Cargo.toml`, os dois lockfiles e `gui/src/config.rs`, que passa a usar o caminho de `preferences`.

**Interfaces que produz:**
- `preferences::path() -> Option<PathBuf>`: `path` e `path_from`, com seus testes, saem de `gui/src/config.rs`.
- `City { name: String, region: String, latitude: f64, longitude: f64 }`, com `Clone`, `Debug`, `PartialEq`, `Serialize` e `Deserialize`. `region` é "estado, país". `City::saved(config: &Path) -> Option<City>` lê a tabela `[city]`.
- `Hour { at: i64, temperature: f64, rain: Option<u8> }` e `Day { at: i64, low: f64, high: f64, rain: Option<u8>, code: u8 }`.
- `Report { read_at: i64, temperature: f64, feels: f64, humidity: u8, wind: f64, wind_from: f64, code: u8, daylight: bool, hours: Vec<Hour>, days: Vec<Day> }`, com:
  - `parse(body: &str, read_at: i64) -> Option<Report>`;
  - `rain(&self, now: i64) -> Option<u8>`: maior chance entre a hora atual e `now + 12 h`;
  - `today(&self, now: i64) -> Option<&Day>`;
  - `is_old(&self, now: i64) -> bool` (mais de 1800 s) e `is_expired(&self, now: i64) -> bool` (mais de 10800 s).
- `condition(code: u8, daylight: bool) -> &'static str`: 0 e 1 "Ensolarado" ou "Céu limpo"; 2 "Nuvens"; 3 "Nublado"; 45 e 48 "Neblina"; 51 a 57 "Garoa"; 61 a 67 e 80 a 82 "Chuva"; 71 a 77, 85 e 86 "Neve"; 95 a 99 "Temporal"; outros "".
- `Weather { city: Option<City>, report: Option<Report> }`, com `Default`.
- `fetch(city: &City) -> Result<String, String>` e `search(name: &str) -> Result<Vec<City>, String>` (até 8 resultados, `language=pt`).
- `read(city: Option<City>, cache: &Path, now: i64) -> Weather`: uma leitura para a CLI. Usa a salva se tiver menos de 15 min ou se a consulta falhar.
- `Watcher::start(cache: PathBuf, fetch: impl Fn(&City) -> Result<String, String> + Send + 'static) -> Watcher`, `set(&self, city: Option<City>, active: bool)` e `latest(&self) -> Weather`. Descartar o `Watcher` fecha o canal e não espera a thread.

**Pedido de previsão:** `https://api.open-meteo.com/v1/forecast` com `current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,is_day,wind_speed_10m,wind_direction_10m`, `hourly=temperature_2m,precipitation_probability`, `daily=weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max`, `timeformat=unixtime`, `timezone=auto`, `forecast_days=4` e `forecast_hours=25`. **Busca:** `https://geocoding-api.open-meteo.com/v1/search`. Formato conferido em 28/12/2026.

**Passos:**
- [x] Testes com respostas fixas no código: `answer_becomes_a_report`, `rain_is_the_highest_of_the_next_twelve_hours` (um pico na 13ª hora não conta), `search_lists_state_and_country` (inclusive sem `admin1` e sem `results`), `saved_reading_comes_back_only_for_the_same_city`, `inactive_watcher_does_not_ask`, `failure_is_tried_again_sooner` e os quatro citados acima para a T47.
- [x] Confirme que falham, implemente e confirme que passam. O cache é gravado por arquivo temporário renomeado, como em `claude.rs`.
- [x] Rode `./bin/build` para atualizar o `gui/Cargo.lock`. Confira se o contêiner do AppImage tem o compilador C que o `rustls` exige.
- [x] Uma consulta real, com uma cidade de exemplo, comparada com o site do Open-Meteo.

**Mudanças durante a execução:** `rain` é opcional, porque o serviço pode deixar lacunas. O valor de cada hora vale para a hora que termina nela, então as 12 horas contam a partir da próxima. `weather::cache() -> Option<PathBuf>` dá o caminho da última leitura. O teste `real_service_answers` usa a internet e só roda com `--ignored`.

### T48: Desenho da Estação e CLI

**Arquivos:** criar `src/panel/estacao.rs`. Modificar `src/panel.rs`, `src/palette.rs`, `src/main.rs`, `gui/src/preview.rs`, `gui/src/ui.rs`, `tests/preview.rs` e o README.

**Interfaces:**
- Consome `Weather`, `read` e `Watcher` (T47).
- `Theme::Estacao`, nome `Estação`, aceito na CLI e no `config.toml` como `estacao` e `estação`. Fica ao fim de `Theme::ALL` e de `PANELS`, e é horizontal. `Theme::shows_weather(self) -> bool`.
- `panel::draw_theme(stats: &Stats, usage: &Usage, weather: &Weather, now: i64, theme: Theme)`.
- `estacao::draw(clock: &str, weather: &Weather, now: i64)`. Usa os cinco primeiros caracteres do relógio.

**Passos:**
- [x] Testes do desenho: `instruments_follow_their_values` (coluna, pluviômetro e ponteiros), `wind_needle_points_to_where_it_comes_from`, `old_reading_shows_its_time_and_expired_one_empties_the_instruments`, `without_a_city_it_asks_for_one`, `seconds_do_not_change_the_drawing_and_the_widest_texts_fit` (`-10° / 40°`, `120 km/h`, `Ensolarado`) e `cold_and_heat_stay_inside_the_thermometer`.
- [x] Traduza a função `estacao` dos desenhos para o Cairo, com a escala de −10 a 40. Compare a prévia com o desenho.
- [x] CLI: `preview` e `once` usam `read`; `run` usa `Watcher` com `set(cidade, true)`. Só nos temas de tempo.
- [x] Janela: miniatura com `Weather::default()` por enquanto e descrição "O tempo na sua cidade.". Confira se nove cartões cabem nos tamanhos de `themes_need_no_scrolling_at_common_sizes`.

**Mudança durante a execução:** com `run`, o primeiro quadro pode sair sem números, porque nada espera a rede. Sem cidade, a condição fica vazia, já que a placa explica o que falta.

### T49: Cidade na janela

**Arquivos:** modificar `gui/src/config.rs`, `gui/src/preview.rs`, `gui/src/ui.rs`, `gui/src/session.rs`, `gui/src/main.rs`, o README e a [arquitetura](../../arquitetura.md).

**Interfaces:**
- Consome `City`, `search` e `Watcher` (T47) e `shows_weather` (T48).
- `Settings` ganha `city: Option<City>` e perde `Eq`, por causa das coordenadas. `Stored` e `Written` ganham `city`, gravada por último, como tabela. Uma `[city]` inválida gera aviso e mantém o resto do arquivo.
- `Command::Weather { city: Option<City>, active: bool }`. `Preview` o envia em `apply`, `attach` e `detach`, só quando algo muda. `active` é `theme.shows_weather() && !show_image || janela aberta`.
- `ui::CitySearch { text: String, results: Option<Result<Vec<City>, String>>, waiting: bool }`, guardada na `Session`. `Clicks` ganha `search_city: Option<String>`.
- A busca roda numa thread, como o seletor de arquivos.

**Passos:**
- [x] Testes: `city_round_trips` e `invalid_city_keeps_the_rest` (config); `weather_is_asked_only_for_its_themes_or_an_open_window` e `weather_theme_sends_nothing_while_nothing_changes` (prévia); `city_field_appears_only_for_weather_themes`, `picking_a_result_changes_the_city`, `search_problems_are_explained` (sem internet e sem resultados) e `q_does_not_close_the_window_while_the_city_is_typed` (interface).
- [x] Implemente. Sob o campo, "Dados: Open-Meteo.com".
- [x] Confira na janela real: buscar, escolher, fechar e reabrir. A janela real já foi vista com a cidade salva. A busca nela fica para o usuário.
- [x] Roteiro no LCD com o usuário: leitura dos números, a rede desligada por alguns minutos, a troca de temas e o relógio por um minuto. Depois da aprovação, `./bin/install`.

**Mudanças durante a execução:** em vez de `Command::Weather`, a `Preview` guarda o `Watcher` e chama `set` direto, e a thread de envio só lê `latest`. A busca ficou em `gui/src/cities.rs` (`CitySearch`), e `Clicks::search_city` é um `bool`. Em colunas com menos de 210 px, o botão **Buscar** fica abaixo do campo.
