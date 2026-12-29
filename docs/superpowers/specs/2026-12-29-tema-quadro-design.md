# Tema Quadro de luz: design

**Aprovado pelo usuário em 29/12/2026.** Ele escolheu o tema pelo [desenho](2026-12-29-tema-podman-desenhos.html) em 29/12/2026 e, no mesmo dia, aprovou o Focas. A leitura, os estados e a ordem são os do [design dos temas do Podman](2026-12-29-tema-podman-design.md).

**Intenção:** ver o estado de cada contêiner de longe e o consumo total deles, em 320 × 480. Nome na linha de comando: `quadro`.

- **Topo:** relógio sem segundos e dois ponteiros, **CPU** e **Memória**, com a soma dos contêineres. As duas escalas vão até o total do computador, e a faixa final é vermelha. A CPU mostra a porcentagem, e a memória, o valor em MB ou GB.
- **Meio:** seis disjuntores, com luz, nome, CPU e memória. Os lugares sem contêiner ficam com a tampa lisa.
- **Rodapé:** quantos rodam, quantos têm problema e "(+N)" quando há mais de seis.

| Estado | Chave | Luz |
| --- | --- | --- |
| Rodando | Ligada, branca | Verde |
| Instável | Ligada, branca | Amarela, com a CPU em amarelo |
| Caiu | Desarmada no meio, laranja | Vermelha, com "Caiu (código)" |
| Parado | Desligada, cinza | Apagada, com "Parado" |

**Sem contêineres:** os seis lugares vazios e "Quadro livre". **Podman ausente ou sem resposta:** os lugares vazios, os ponteiros no zero com "--" e o aviso no rodapé.

**Abordagem:** um arquivo novo em `src/panel/`, com o corte de nomes, o resumo e o formato de memória do Focas movidos para um lugar comum. Copiar esses trechos seria mais rápido, mas os dois temas poderiam divergir.

**Decisão minha, para conferir:** a soma inclui os contêineres que ficaram fora da tela, para o ponteiro mostrar o consumo real.
