# Imagem própria na tela — design

17/12/2026 · Pedido do usuário antes do ciclo 3 · Aprovação pendente

## Intenção

O usuário quer exibir na tela Turing uma imagem escolhida por ele, como alternativa aos temas de painel Omarchy e Terminal. **Quando a imagem está escolhida, a tela mostra somente a imagem.** O relógio, a CPU, a GPU e a RAM não aparecem. Essa decisão é do usuário.

## Objetivos

- Na janela, um terceiro item na coluna de miniaturas: **Imagem**.
- O botão **Escolher imagem…** abre o seletor de arquivos do sistema. Também é possível arrastar uma imagem para a janela.
- A imagem preenche os 320 × 480, centralizada. O excedente é cortado e a imagem não é distorcida.
- Formatos PNG e JPG. A rotação EXIF de fotos de celular é respeitada. A transparência é composta sobre preto.
- A escolha e o caminho da imagem ficam salvos no `config.toml` da T19.
- Pelo terminal: `turing preview --image foto.jpg [saida.png]` e `turing once --image foto.jpg [--brightness N]`.

## Fora do escopo agora

- GIF animado e troca automática entre várias imagens, que ficam como ideias futuras.
- Texto ou métricas por cima da imagem, por decisão do usuário.
- Editor de corte ou zoom. O enquadramento é sempre centralizado.

## O que seria um fracasso

- Travar a janela enquanto decodifica uma foto grande.
- Mandar ao LCD um quadro cortado ao trocar de imagem, ou reintroduzir as listras.
- Perder as preferências ou iniciar o envio sozinho ao abrir a janela.
- Fotos de celular aparecerem de lado.

## Restrições do projeto

- Somente a thread de envio escreve na porta, e trocas acontecem entre quadros completos. As regras estão na [arquitetura](../../arquitetura.md).
- A prévia funciona sem USB.
- O LCD recebe RGB565. A perda de cores é aceita.
- A CLI e a GUI compartilham o código de desenho em `src/`.
- O AppImage precisa continuar gerando com `./bin/appimage`.

## Abordagens consideradas

**Seletor de arquivos**

1. **Portal do desktop, com `rfd` e a feature `xdg-portal` (escolhida).** É o seletor nativo do GNOME, do KDE e do Hyprland. Funciona dentro do AppImage pelo D-Bus. Se o portal não existir, a janela mostra um aviso e sugere arrastar o arquivo.
2. Seletor desenhado no egui, como o `egui-file-dialog`. Funciona sempre, mas destoa do sistema e dá mais trabalho de interface.
3. Só arrastar e soltar. É simples, mas menos descobrível. Fica como reserva da opção 1.

**Decodificação**

1. **Crate `image` com as features `png` e `jpeg` (escolhida),** no crate raiz, porque a CLI também usa. Ela lê a orientação EXIF e redimensiona com filtro de qualidade.
2. Só PNG pelo Cairo. Não traz dependência nova, mas exigiria converter as fotos e não trata o EXIF.

## Como fica

- **Modelo.** `Settings` ganha `image: Option<PathBuf>`. A escolha visível passa a ser Omarchy, Terminal ou Imagem. No TOML, `theme = "imagem"` mais `image = "/caminho/foto.jpg"`. O `Theme` de `src/palette.rs` continua sendo só paleta. O modo imagem é um terceiro caso na GUI e na CLI, não uma paleta.
- **Desenho.** Um módulo novo em `src/`, por exemplo `picture.rs`, carrega o arquivo, aplica a orientação, redimensiona para cobrir 320 × 480, corta no centro e devolve um `ImageSurface` RGB24. A conversão RGB565 e o envio usam o mesmo caminho dos painéis.
- **Thread de envio.** Ela decodifica a imagem quando recebe o caminho, fora da thread da interface, e guarda a superfície pronta. No modo imagem, envia um quadro completo ao iniciar, ao trocar de imagem ou ao voltar para esse modo, e depois para de enviar até o próximo comando. O brilho continua funcionando entre quadros. O campo **Pausa** fica desativado, com uma dica explicando o motivo.
- **Miniatura.** O item **Imagem** mostra a própria imagem. Sem imagem escolhida, mostra um espaço vazio com "Escolher imagem…". Um clique no item sem imagem abre o seletor.
- **Erros.** Arquivo ausente, formato não suportado ou imagem corrompida geram um aviso na linha de aviso, e a escolha anterior é mantida. Se, ao abrir a janela, a imagem salva não existir mais, a janela avisa e usa o Omarchy, sem sobrescrever o arquivo de configuração até alguma mudança. Esse comportamento segue a T19.
- **CLI.** `--image` não pode ser combinado com `--theme`. `run --image` é recusado com a mensagem "Use once --image", porque a imagem é estática.

## Decisões deixadas para quem implementar

- O filtro de redimensionamento: Lanczos3 ou CatmullRom, conforme a velocidade.
- O texto exato das dicas e dos avisos, em português e no tom do restante da janela.
- A divisão em tarefas: modelo e desenho, CLI, GUI e envio, preferências.
