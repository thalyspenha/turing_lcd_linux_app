# Sprite reativo — design

18/12/2026 · Pedido do usuário · **Aprovado em 18/12/2026**, com ampliação de 2× · Concluído na T32

> **Alterado em 18/12/2026, a pedido do usuário após ver no LCD:** o relógio saiu. O personagem ocupa as linhas 10 a 160, com os pés na linha 150 e quadros de até 320 × 140. As métricas ocupam o resto, com letras maiores. Onde o texto abaixo divergir, vale esta nota.
>
> **Alterado de novo em 18/12/2026 (T35):** o tema ganhou uma selva em pixel, com cores próprias e dez bananas por métrica no lugar das barras. Ele não acompanha mais as cores do Omarchy.

## Intenção

Um tema novo, **Sprite**, mostra um personagem 16-bit cuja animação muda com o uso da CPU. O relógio e as métricas continuam na tela. O projeto é de uso pessoal, somente neste PC, por decisão do usuário.

## Decisões do usuário

- Personagem: Donkey Kong, a partir da folha de sprites em `~/Downloads`, lido de uma pasta do usuário e fora do projeto.
- CPU baixa: parado. CPU média: **andando**. CPU alta: furioso, com os braços erguidos.
- O personagem fica no meio da tela, entre o relógio e as métricas.

## O que foi medido no LCD

O [teste_parcial.rs](../../../examples/teste_parcial.rs) mostrou cerca de 128 KB/s, constantes. Retângulos de 96 × 96 chegaram a 6,9 quadros/s, e a tela inteira leva 2,4 s. O usuário não viu listras, rastro nem o redesenho, e aprovou o movimento.

## Como fica

**Tela de 320 × 480**

| Faixa | Altura | Conteúdo |
| --- | --- | --- |
| Topo | 0 a 110 | Relógio com horas, minutos e segundos |
| Meio | 110 a 310 | Personagem sobre um chão simples, com os pés sempre na mesma linha |
| Base | 310 a 480 | CPU, GPU e RAM em três linhas compactas, com barra, porcentagem e temperatura |

As cores vêm da paleta do Omarchy. O fundo é parado.

**Estados**

| Estado | CPU | Tamanho na tela, ampliado 2× | Velocidade estimada sem métricas |
| --- | --- | --- | --- |
| Parado | abaixo de 30% | cerca de 80 × 80 | 10 quadros/s, limitada a 6 |
| Andando | de 30% a 70% | cerca de 92 × 94 | 7 quadros/s, limitada a 6 |
| Furioso | acima de 70% | cerca de 104 × 128 | 5 quadros/s |

A CPU é lida uma vez por segundo. O estado só muda depois de duas leituras seguidas na nova faixa. A troca espera o fim do quadro atual, não o da animação.

**Envio por partes.** A thread de envio guarda uma cópia do que o LCD está mostrando. A cada passo, ela desenha a tela em memória e compara com a cópia. O personagem vai em um retângulo que cobre a posição anterior e a nova, para não deixar rastro. As diferenças do relógio e das métricas entram numa fila, e só um pedaço pequeno vai entre dois quadros do personagem. O primeiro quadro, depois de iniciar ou trocar de tema, é a tela inteira.

**Arquivos.** A pasta `~/.config/turing/sprites/` tem `parado.png`, `andando.png` e `furioso.png`, com quadros do mesmo tamanho lado a lado, e um `sprites.toml` com a quantidade de quadros de cada arquivo. Um script de uso único recorta a folha, troca o ciano por transparência, alinha os pés e escolhe de 4 a 8 quadros por estado.

**Janela.** O item **Sprite** entra na coluna de miniaturas. A prévia também anima, mesmo sem USB. O campo **Pausa** passa a valer só para as métricas, sem afetar o personagem. Sem a pasta ou com arquivo inválido, aparece um aviso e o tema anterior continua.

**Terminal.** `run --theme sprite` anima. `once` e `preview` mostram um quadro parado.

## Fora do escopo

- Cenário rolando, que exigiria reenviar uma área grande demais.
- Outros gatilhos, como temperatura e GPU, e outros personagens.
- Envio por partes em Omarchy e Terminal. Eles continuam como estão, mas podem aproveitar o mesmo código depois.

## O que seria um fracasso

- Listras, rastro ou restos de números antigos no LCD.
- O personagem congelar por mais de 300 ms enquanto as métricas atualizam.
- Menos de 5 quadros/s ao andar, com as métricas ativas.
- O próprio Turing gastar CPU a ponto de mudar o estado do personagem. Meta: menos de 3% do total.

## Restrições mantidas

- Somente a thread de envio escreve na porta.
- Cada retângulo termina inteiro antes de parar, fechar, trocar de tema ou mudar o brilho.
- A prévia funciona sem USB.

## Ordem sugerida

| ID | Entrega |
| --- | --- |
| T27 | Envio de retângulos e comparação com a cópia da tela |
| T28 | Recorte da folha e leitura dos sprites |
| T29 | Desenho do tema e escolha do estado, com prévia em PNG |
| T30 | Animação pelo terminal, com validação no LCD |
| T31 | Animação na janela: prévia, envio e Pausa |
| T32 | Miniatura, preferências e fechamento |

O [plano](../plans/2026-12-18-sprite-reativo.md) detalha cada tarefa.
