# Temas de tempo: design

Aprovado pelo usuário na conversa em 28/12/2026. Desenhos: [tema-tempo-desenhos.html](2026-12-28-tema-tempo-desenhos.html).

## Intenção

Ver no LCD a temperatura, a chance de chuva e o resto do tempo, sem abrir nada. Serão três temas, um por vez, cada um aprovado no LCD antes do próximo: **Estação**, **Linha do dia** e **Boletim**. Este documento detalha a base comum e a Estação. Os outros dois terão o próprio design curto, sobre a mesma base.

**Fora desta entrega:** alertas, várias cidades, °F e localização automática.

**Seria um fracasso se:** a internet lenta travasse o LCD ou o encerramento do app; um dado velho passasse por atual; o app usasse a internet sem o usuário ter escolhido uma cidade.

## Abordagens

| Opção | A favor | Contra |
| --- | --- | --- |
| **A. `ureq` dentro do app (escolhida)** | Funciona igual em qualquer distro e no AppImage | Executável um pouco maior |
| B. `curl` do sistema | Nenhuma biblioteca nova | Falha onde o `curl` não existe |

## Cidade

- Com um tema de tempo escolhido, a aba Temas mostra o campo **Cidade** e o botão **Buscar**. O resultado é uma lista com nome, estado e país.
- A escolha fica no `config.toml` da janela. A CLI lê a cidade do mesmo arquivo.
- Sem cidade, o tema mostra "Escolha a cidade" e não há consulta de previsão. A busca só acontece ao clicar em **Buscar** ou teclar Enter.

## Consulta

- Fonte: [Open-Meteo](https://open-meteo.com), sem cadastro, gratuita para uso não comercial. A licença CC BY 4.0 pede crédito, que fica junto do campo Cidade e no README.
- São enviados o texto da busca e as coordenadas da cidade. Nada identifica o usuário ou o projeto.
- A cada 15 minutos, enquanto um tema de tempo estiver escolhido ou a janela estiver aberta, por causa das miniaturas. Depois de uma falha, nova tentativa em 1 minuto.
- Uma thread própria consulta. O desenho e o envio só leem o último resultado. Encerrar o app não espera a rede.
- A última leitura fica em `~/.local/state/turing/weather.json` e só vale para a mesma cidade.

## Estação, 480 × 320

- **Agora:** temperatura (termômetro e número), sensação, umidade e vento em km/h. O ponteiro aponta de onde o vento vem.
- **Mín / máx:** as de hoje. **Chuva:** a maior chance nas próximas 12 horas.
- **Leitura com mais de 30 minutos:** o horário dela ("às 14:20") entra no lugar da condição. **Mais de 3 horas:** os valores viram "--" e os instrumentos ficam vazios.
- O relógio não mostra segundos. Nada é enviado ao LCD enquanto os dados e o minuto não mudam.

## Decisões minhas, para conferir

- O termômetro vai de −10 a 40 °C, e não de 0 a 40 como no desenho. Fora disso, a coluna para no limite, e o número continua certo.
- O aviso de leitura antiga começa em 30 minutos, o que equivale a duas consultas perdidas.
- O horário mostrado é o do computador, mesmo que a cidade fique em outro fuso.
