# Temas do Podman: design

**Aprovado pelo usuário em 29/12/2026.** Em 29/12/2026, ele escolheu os temas 2 e 3 pelos [desenhos](2026-12-29-tema-podman-desenhos.html), um por vez: primeiro **Focas**, depois **Quadro de luz**. Este documento detalha a coleta comum e o Focas. O Quadro de luz terá o próprio design curto, sobre a mesma coleta.

## Intenção

Ver no LCD se os contêineres estão bem e quanto consomem, sem abrir um terminal. A saúde vem primeiro, e o consumo aparece em cada foca.

**Fora desta entrega:** iniciar ou parar contêineres, Docker, contêineres de `sudo podman`, máquinas remotas, rede e disco.

**Seria um fracasso se:** um Podman lento travasse o LCD ou o encerramento do app; um contêiner parado de propósito aparecesse como queda; um dado velho passasse por atual.

## Abordagens

| Opção | A favor | Contra |
| --- | --- | --- |
| **A. Comando `podman` (recomendada)** | Nenhuma biblioteca nova e nada para ativar | Abre alguns processos por leitura |
| B. Socket de API | Uma conexão, sem processos | Só funciona com `podman.socket` ativo e exige HTTP sobre socket Unix |

## Coleta

- A cada 5 segundos, numa thread própria, só com um tema do Podman no LCD ou a janela aberta. O desenho e o envio leem o último resultado.
- `podman ps -a` dá a lista e os estados. `podman stats --no-stream` dá a memória e o tempo de CPU acumulado.
- A CPU é a diferença entre duas leituras. A porcentagem pronta do `--no-stream` é a média desde o início do contêiner: num teste, mostrou 39% a 47% com um núcleo a 100%. A diferença deu 100%. A primeira leitura mostra "--".
- 100% de CPU é o computador inteiro, como no tema Sistema.
- Os contêineres internos dos pods ("infra") não aparecem.
- Cada comando tem limite de 5 segundos e é encerrado se passar disso.

## Estados

| Estado | Quando | Foca |
| --- | --- | --- |
| Caiu | Terminou com código diferente de 0 sem o usuário parar, ou por falta de memória | Olhos em X no gelo vermelho, com o código |
| Instável | Rodando, com o healthcheck em `unhealthy` | Preocupada, em água laranja |
| Rodando | Rodando, com ou sem healthcheck | Nadando |
| Parado | Terminou com 0, foi parado pelo usuário, está pausado ou só foi criado | Dormindo no gelo |

O código sozinho não basta: `podman stop` também pode terminar em 137. Por isso, `podman inspect` confere `StoppedByUser` e `OOMKilled` nos que terminaram com erro.

## Focas, 320 × 480

- Até seis focas, nesta ordem: caiu, instável, rodando, parado. Os que rodam vão por uso de memória, que oscila menos que a CPU, para as focas não trocarem de lugar a toda hora. Se houver mais de seis, "e mais N".
- Topo: relógio sem segundos, quantos rodam e quantos têm problema.
- O tamanho da foca segue a memória, e a água se agita com a CPU. Nomes longos diminuem e, no limite, são cortados com "…".
- Sem contêineres: a foca grande dormindo e "Nenhum contêiner". Sem o Podman: "Podman não encontrado".
- Sem leitura boa por 30 segundos: "Podman não responde" no lugar das focas.
- O tema entra em `preview`, `once`, `run` (`--theme focas`) e na janela, com miniatura.

## Entregas

1. Coleta, com testes sobre respostas gravadas do Podman.
2. Tema Focas na CLI e na janela, com teste no LCD pelo usuário.
3. Quadro de luz, depois da aprovação do Focas.
