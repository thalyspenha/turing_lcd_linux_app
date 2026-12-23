# Temas Ampulhetas e Cupom: design

**Estado:** aprovado pelo usuário em 22/12/2026. Entregue e aprovado no LCD no mesmo dia.

## Intenção

Mostrar no LCD quanto resta dos limites do Claude e do Codex, para o usuário perceber de relance quando está perto de ficar sem uso. O usuário escolheu dois temas entre cinco desenhos: primeiro **Ampulhetas**, depois **Cupom**. O foco nos limites, e não no custo em dinheiro, é a nossa leitura do pedido. Ela foi apresentada ao usuário, que não a corrigiu.

Os desenhos de referência estão em [2026-12-22-temas-tokens-desenhos.html](2026-12-22-temas-tokens-desenhos.html). Abra no navegador e use os botões para ver os três níveis de uso.

## O que entra e o que fica de fora

- **Entra:** os dois temas na janela e na CLI (`--theme ampulhetas` e `--theme cupom`), a leitura local do uso e a coleta opcional dos percentuais do Claude.
- **Fica de fora:** custo em dinheiro, histórico, avisos sonoros, uso feito em outros computadores e os outros três desenhos.
- **Não pode acontecer:** mostrar um número inventado, ler credenciais, acessar a internet ou atrasar o envio ao LCD por causa da leitura dos registros.

## De onde vêm os dados

| Dado | Claude | Codex |
| --- | --- | --- |
| Limites de 5 horas e da semana | O Claude Code envia `rate_limits` (`used_percentage` e `resets_at`) ao comando da barra de status. É preciso ativar a coleta. | `rate_limits` do evento `token_count` mais recente em `~/.codex/sessions`, com `limit_id` igual a `codex`. |
| Tokens de hoje | `message.usage` em `~/.claude/projects/**/*.jsonl` | `total_token_usage` nos mesmos eventos |

- **Tokens de hoje:** entrada, saída e gravação de cache, desde a meia-noite local. A releitura de cache fica de fora.
- **Claude:** a mesma resposta aparece em várias linhas. Conta uma vez por `message.id`, com o maior valor, que é o da resposta completa. Numa amostra dos últimos dias, 1.177 linhas eram 491 respostas.
- **Codex:** os totais são acumulados por sessão. O valor do dia soma os aumentos desse total registrados desde a meia-noite. Desconta `cached_input_tokens` da entrada.
- **Leitura:** uma thread própria confere os arquivos a cada 10 segundos e lê só o que foi acrescentado. O desenho usa sempre o último resultado pronto. Linhas incompletas ou inválidas são ignoradas.

### Coleta dos percentuais do Claude

`turing claude ativar` acrescenta `statusLine` a `~/.claude/settings.json`, e `turing claude desativar` a remove. O comando guarda uma cópia do arquivo, preserva as outras opções e se recusa a trocar uma barra de status que não seja a do Turing. Ele nunca roda sozinho: o `bin/install` só informa que ele existe.

A barra chama `turing claude barra`, que salva os limites em `~/.local/state/turing/claude.json` e mostra uma linha como `5 h 68% | semana 41%`. Se `rate_limits` não vier, o que já estava salvo permanece. Isso ocorre antes da primeira resposta de cada sessão.

## Regras comuns

- **Os dois temas usam o mesmo dado, com sentidos diferentes.** Ampulhetas mostra quanto **resta**. Cupom mostra quanto foi **usado**.
- **Limite renovado:** passado o horário de volta, o limite conta como 0% usado e a linha "volta" some até chegar um dado novo.
- **Sem dados:** aparece `--` no lugar do percentual, com a ampulheta ou a barra vazia. Tokens sem registro no dia aparecem como 0.
- **Dado antigo:** se a última leitura dos limites tiver mais de uma hora, aparece `lido 14:10`. Em Ampulhetas, isso ocupa a linha dos tokens de hoje. No Cupom, fica à direita de "volta".
- **Alerta:** com 10% ou menos restantes, a cor muda para vermelho.

## Ampulhetas (320 × 480)

Céu ao entardecer com dunas, relógio `HH:MM` e data no topo. Há uma ampulheta por programa: areia laranja para o Claude e turquesa para o Codex. A areia de cima é o que resta das 5 horas. Abaixo vêm o percentual restante, o horário de volta, a lua com o que resta da semana e os tokens de hoje. O fundo não muda, então o LCD só o recebe no primeiro envio. A areia não é animada.

## Cupom (320 × 480)

Nota branca sobre fundo azul listrado. Para cada programa: tokens de hoje, percentuais usados em 5 horas e na semana, com barras e horários de volta. No fim, o total de tokens e um carimbo que segue o pior dos quatro limites: `TEM SALDO` abaixo de 70% usado, `ATENÇÃO` a partir de 70% e `NO FIM` a partir de 90%. Sem nenhum limite conhecido, não há carimbo.

## Abordagens

1. **Ler os registros locais e usar a barra de status do Claude (recomendada).** Não usa senha nem internet, e a barra é um recurso documentado. Os percentuais só mudam quando cada programa é usado neste PC.
2. **Consultar os serviços com o login salvo.** Ficaria atualizado mesmo com uso em outros lugares, mas exigiria ler credenciais e depender de endereços não documentados, que podem mudar.
3. **Só registros locais, sem a barra.** Não mexe no Claude Code, mas o Claude ficaria sem percentuais, que são o centro dos dois temas.

O usuário recebeu a abordagem 1 na proposta e deixou a parte técnica conosco. A aprovação deste documento confirma a escolha.

## Decisões nossas

- A leitura fica num módulo novo do crate raiz, `usage`, usado pela CLI e pela janela. Cada tema tem seu arquivo em `src/panel/`, como o Batman.
- `serde_json` entra como dependência da raiz.
- As letras usam as fontes do sistema (Cantarell e Noto Sans Mono), com a alternativa padrão do fontconfig. Podem ficar um pouco diferentes do desenho.
- As capturas de teste usam dados fixos, nunca o uso real do usuário.

## Ordem de entrega

Uma tarefa por vez, com aprovação do usuário entre elas:

1. **T40** — leitura do uso do Claude e do Codex, com testes sobre arquivos de exemplo.
2. **T41** — tema Ampulhetas na CLI e na janela, conferido no LCD.
3. **T42** — `turing claude ativar`, `desativar` e `barra`.
4. **T43** — tema Cupom na CLI e na janela, conferido no LCD.

## Como saber se ficou pronto

- Os totais do dia batem com uma soma independente dos mesmos registros.
- Os percentuais batem com o `/usage` do Claude Code e com o `/status` do Codex logo após o uso.
- Os casos sem dados, limite renovado, dado antigo e alerta têm teste em memória.
- No LCD, o degradê do céu não mostra faixas incômodas, e o texto menor é legível.
