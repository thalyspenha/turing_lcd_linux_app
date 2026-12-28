# Tema Linha do dia: design

O usuário escolheu o tema pelo [desenho](2026-12-28-tema-tempo-desenhos.html) em 28/12/2026 e pediu para seguir com ele depois de instalar a Estação. A cidade, a consulta e as regras de leitura antiga são as do [design dos temas de tempo](2026-12-28-tema-tempo-design.md).

**Intenção:** responder rápido "vai chover quando?" e "vai esfriar?", em 480 × 320.

- **Topo:** temperatura, figura e nome da condição, sensação, relógio sem segundos, mínima e máxima de hoje.
- **Curva:** temperatura das próximas 24 horas, hora a hora, com o número a cada 6 horas. A escala se ajusta ao dia, com pelo menos 6 graus de altura, para um dia estável não parecer uma montanha.
- **Barras:** uma a cada 3 horas, com a maior chance de chuva dentro delas. A partir de 50%, a cor fica viva.
- **Rodapé:** a maior chance das próximas 24 horas e a hora em que ela começa ("Chuva: 80% às 17h"). Abaixo de 30%, "Sem chuva à vista (10%)". À direita, umidade e vento.
- **Leitura com mais de 3 horas ou ausente:** sem curva nem barras, valores em "--" e "Sem dados recentes" no rodapé.

## Abordagens

| Opção | A favor | Contra |
| --- | --- | --- |
| **Curva hora a hora e barras com o pico de 3 horas (minha escolha)** | Nenhum pico de chuva se perde entre dois horários | Mais pontos para desenhar |
| Só os valores a cada 3 horas, como no desenho | Mais simples | Uma chuva às 16h sumiria entre 14h e 17h |

## Decisões minhas, para conferir

- O nome na linha de comando é `linha`.
- A Estação mostra a maior chance das próximas 12 horas, e a Linha do dia, a das próximas 24. Os números podem ser diferentes.
- A consulta passa a pedir 30 horas em vez de 25, para as 24 horas continuarem completas quando a leitura envelhece.
- O desenho comum aos temas de tempo fica em `src/panel/canvas.rs`.
