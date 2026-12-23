# Temas Fita cassete e Planta técnica: design

**Estado:** o usuário escolheu os dois em 22/12/2026, nesta ordem, depois de ver os [desenhos](2026-12-22-temas-horizontais-desenhos.html). Entregues e aprovados no LCD no mesmo dia, com os nomes **Cassete** e **Planta**.

**Intenção:** ter temas horizontais variados para o LCD, com as métricas do PC. Outros desenhos, tokens e animação contínua ficam de fora.

## Regras comuns

- 480 × 320, com o LCD girado 90° no sentido anti-horário, como no Batman. O envio já gira o quadro.
- CPU, GPU e RAM em percentual, com temperatura ou memória. Sem sensor, aparece `--` e o desenho fica vazio.
- Relógio `HH:MM`, sem segundos. As métricas mudam a cada segundo, e só o que mudou vai ao LCD.
- O fundo não muda. Cores próprias, sem seguir o desktop.

## Fita cassete (`--theme cassete`)

A fita passa do carretel esquerdo para o direito conforme a RAM. Embaixo, três medidores com 14 segmentos: verde, laranja a partir do décimo e vermelho nos dois últimos.

## Planta técnica (`--theme planta`)

Placa-mãe em linhas brancas sobre azul. O processador e a placa de vídeo enchem com hachura conforme o uso, e os quatro pentes de RAM enchem um por vez. Setas amarelas levam a cada valor. A partir de 90%, a hachura e o número ficam vermelhos.

## Abordagens

1. **Desenhar com Cairo, um arquivo por tema (escolhida).** É como os outros temas funcionam. As fontes vêm do sistema.
2. **Usar imagens prontas de fundo.** Permitiria mais detalhe, mas aumentaria o programa e exigiria arte pronta.

## Entregas

Uma por vez, com aprovação do usuário no LCD entre elas: **T44**, Fita cassete, e **T45**, Planta técnica. Cada uma cria um arquivo em `src/panel/`, entra em `Theme`, `PANELS` e nas descrições da janela, e tem testes do desenho com dados fixos.
