# BoardCraft — Plano

Escrito a 4 de dezembro de 2026, a partir do Blackboard 18.5.

O BoardCraft é o Blackboard refeito em Rust, para o ecossistema ArtCraft.
Grava em `.bcraft` e abre e grava também os `.blk` do Blackboard. É código novo, escrito a partir do
que o Blackboard faz (o documento de design), e não uma tradução do Python.

O trabalho vai por fases. Cada fase acaba com algo que o autor pode abrir e
usar, e com uma decisão: continuar, mudar de rumo, ou parar.

## Estado a 22 de dezembro de 2026

As fases 0 a 4 estão feitas, e da 5 está feita a parte do Windows. A
primeira versão pública é a **0.2.0**; as de experiência eram todas 0.1.0.
Como se usa: `docs/HOW-TO-USE.md` (em inglês).

| Num quadro real (918 elementos, 199 MB) | Blackboard | BoardCraft |
|---|---|---|
| Quadro no ecrã | 1,4 s | 0,8 s |
| Mover, quadro inteiro | 3,5–4 ms | 1,8 ms (pior 5,0) |
| Zoom, quadro inteiro | 6–7 ms (pior 55–70) | 1,2 ms (pior 5,5) |

**Falta:**

- Assinar o instalador do Windows e a app do Mac. A do Mac precisa de uma
  conta de programador da Apple.
- Experimentar as versões de Mac e Linux em computadores verdadeiros. São
  feitas à mão nas máquinas do GitHub (`.github/workflows/packages.yml`),
  que correm os testes e tiram fotografias da janela, sem publicar nada.
- No Mac, abrir um quadro com duplo clique: a biblioteca da janela ainda não
  recebe esse pedido. Abre-se pelo menu ou arrastando.
- Temas e acessibilidade com as peças do ArtCraft (`craft-libs`).
- Quem fala cada língua rever as traduções. Fica de fora o árabe, que se
  escreve da direita para a esquerda: o egui ainda não o sabe fazer.
- Exportar PNG ou PDF pela linha de comandos: só na janela, por agora.
- O leitor de música e o SpaceMouse no Mac e no Linux: dizem que não estão
  disponíveis.

**Por confirmar com o autor, à mão:**

- Abrir no Blackboard um quadro gravado pelo BoardCraft. O Windows pediu
  confirmação para correr o Blackboard e não foi contornado.
- Uma seta desenhada no BoardCraft, vista no Blackboard: o documento de
  design não diz como a seta é gravada.
- Copiar e colar entre duas janelas e com outros programas.
- O SpaceMouse com um aparelho verdadeiro: neste PC nunca houve nenhum, por
  isso só foi testado com movimentos inventados. Ver o sentido, a velocidade
  e se o programa da 3Dconnexion, quando instalado, também mexe no quadro.
- A caneta e o toque num aparelho verdadeiro: só foram testados com
  movimentos inventados.
- Colar uma ligação verdadeira do Outlook, e ver se o assunto vem com ela.
- Arrastar imagens de uma pasta: devem cair onde se largam.
- Perguntar a uma IA sobre um quadro real: por MCP, e com o texto colado.

A ortografia (3.2 do documento de design) está feita, com o leitor do
ArtCraft (`craft-proof`). O português abre em 40 ms e procurar erros na
maior nota do quadro real leva 0,6 ms. O dicionário de inglês vai no programa; os
outros descarregam-se uma vez, com um clique em Install, porque as licenças
de alguns não deixam incluí-los. Até as línguas escolhidas estarem
instaladas, não há sublinhados nem correções.

Os emails não se arrastam diretamente do Outlook. O Outlook não entrega um
ficheiro, e receber outra coisa no Windows só se faz com `unsafe`. Chegou a
estar feito (`crates/board-drop`), mas o autor preferiu tirá-lo a 22 de
dezembro de 2026. Em vez disso, uma ligação do Outlook colada no quadro
fica uma nota com um envelope que abre o email. Não há `unsafe` no nosso
código.

O leitor de música (`crates/board-music`, §"Leitor do Spotify" do documento
de design) chama-se "Music Player": a regra 22 do ArtCraft não deixa dar às
nossas funções o nome de um produto de outra empresa. Pergunta ao Windows o
que está a tocar, sem conta nem internet e sem `unsafe`, numa linha à parte
(0,15 ms por pergunta).

O SpaceMouse (`crates/board-puck`) é lido diretamente, pela parte segura do
Windows, sem o programa da 3Dconnexion e sem `unsafe`. Só mexe no quadro da
janela que está em uso. Os botões e a rotação do aparelho não fazem nada.
Não tem volume, ao contrário do Blackboard: o Windows só o deixa mudar com
`unsafe`, e o autor decidiu ficar sem ele (22 de dezembro de 2026).

A caneta e o toque (`apps/boardcraft/src/touch.rs`) chegam pela janela. Se
foi a caneta ou um dedo, pergunta-se à parte segura do Windows
(`crates/board-pen`); quando não se sabe, decide a força.

As 30 línguas (`locales/`) usam o `craft-i18n` do ArtCraft, com o inglês como
chave. Um teste confirma que todas têm as mesmas frases.

Qualquer IA pode ler os quadros (Help → Connect to AI, e na barra). As apps
com MCP que estão no computador têm um botão **Add**, que escreve a ligação
nas definições delas; nas restantes cola-se, e às outras IAs copia-se o texto
do quadro. O autor aprovou a 26 de dezembro de 2026 que o painel diga o nome
das apps encontradas; os nomes estão só em `connect/apps.rs`. A ligação
faz-se em `board_core::connect`, igual na linha de comandos. O autor pediu a
22 de dezembro de 2026 que o servidor soubesse tudo sobre o projeto: além
das quatro perguntas do Blackboard, tem o mapa do quadro (`board_overview`)
e mostra as imagens (`see_pictures`). No quadro real o mapa leva 0,5 s, ler tudo
0,3 s e 8 imagens 0,4 s. Só 10 elementos e os 110 grupos têm data nesse
quadro; aos outros 784 não se inventa uma. O servidor continua a não mudar
nada: escrever nos quadros as descrições que a IA faz seria outro passo,
a decidir com o autor.

O caminho do texto escolhido foi o (c): as letras são desenhadas pelo egui,
mas as linhas, listas e tabelas são arrumadas por nós (`board-core`), para
quebrarem onde o Blackboard as quebra. Comparado com o Qt nas 147 notas do
quadro real.

## O que já se sabe à partida

| | Blackboard hoje | Objetivo do BoardCraft |
|---|---|---|
| Tamanho instalado | 123 MB | 15–30 MB |
| Arranque | alguns segundos | menos de 1 s |
| Abrir o quadro real | 1,4 s | igual ou melhor |
| Mover o quadro inteiro à vista | 3,5–4 ms por frame | igual ou melhor, com a placa gráfica |
| Zoom, quadro inteiro | 6–7 ms (pior 55–70 ms) | sem picos |
| Memória com o quadro real | 400–700 MB | parecida: são as imagens |

**Os dois maiores riscos:**

- **Notas com texto rico:** tamanhos, destaques, listas, tarefas, tabelas e
  ortografia. O Qt dava isto quase de graça; em Rust é quase tudo de raiz.
- **Coordenadas enormes:** o quadro real tem posições até 4 mil milhões e
  escalas de 0,0001 a 2,7 milhões. Tem de ser tudo em `f64`, com o desenho
  feito a partir da câmara.

A Fase 1 testa já o segundo risco. A Fase 3 trata do primeiro.

## Fase 0 — Preparar (1 a 2 dias)

- Instalar o Rust (rustup), as Build Tools do Visual Studio (C++), o git e
  o gh. Só com o ok do autor.
- Criar o repositório (sugestão: `pedromf1999/BoardCraft`, privado) e a
  área de trabalho:
  - `board-core`
  - `board-render`
  - `boardcraft`
  - `boardcraft-cli`
- Licença MIT OR Apache-2.0, e o `docs/PROVENIENCIA.md` criado.
- Ler o `AGENTS.md` dos repositórios do ArtCraft e os `standards/` que não
  foram lidos (ver `ARTCRAFT.md`). Atualizar o `ARTCRAFT.md` com o que
  mudou.
- **O autor:** perguntar ao ArtCraft (Discord ou GitHub) como se propõe
  uma app da comunidade e se aceitam esta. Isto pode correr em paralelo.

Bibliotecas a aprovar: `eframe`/`egui` 0.37, para a janela (aprovada pelo
autor a 21 de dezembro de 2026; estava prevista para a Fase 1).

**O autor vê:** uma janela vazia chamada BoardCraft.

## Fase 1 — Ver o quadro real (protótipo, 1 a 2 semanas)

O protótipo só mostra o quadro, não edita nada:

- Abre um `.blk` só para ver: imagens, grupos (com caixa e título) e linhas.
- As notas aparecem só como texto simples, por agora.
- Elementos de tipos que ainda não conhece aparecem como caixa vermelha.
- Zoom e deslocação com o rato e o teclado, como no Blackboard
  (documento de design, §4).
- Desenho pela placa gráfica (wgpu), com as coordenadas a partir da câmara
  em `f64`.
- Imagens guardadas comprimidas e abertas ao tamanho visto, em segundo
  plano. Imagens fora de vista são largadas.
- Páginas: mostrar a primeira e trocar de página.
- Quadro de exemplo: `amostra/sample.blk` tem de ficar igual a
  `amostra/sample-reference.png`.
- Medir no quadro real: tempo de abrir, ms por frame a mover e no zoom, memória.
  Comparar com a tabela acima.

Bibliotecas a aprovar (confirmar a licença na lista do ArtCraft):
`rusqlite` (bundled), `serde`,
`serde_json`, `image` (ou `zune-jpeg` para JPEG mais rápido), `base64`.

**O autor vê:** o quadro real a abrir no BoardCraft, e uma tabela com os números
lado a lado com o Blackboard.

**Decisão:** se não for claramente mais fluido do que o Blackboard, parar
e repensar antes de investir mais.

## Fase 2 — Editar o essencial (3 a 5 semanas)

- Escolher, mover, redimensionar, rodar, espelhar, esticar (§5).
- Recortar, opacidade, cinzento, contorno e descrição nas imagens (§3.1).
- Grupos: agrupar, desagrupar, grupos dentro de grupos, bloquear, títulos
  (§3.4).
- Ordem (à frente / atrás), apagar, desfazer e refazer exatos.
- Colar e largar imagens e ficheiros; copiar e colar elementos (§8).
- Grelha, cor do quadro, encaixe (Shift).
- **Gravar** com as regras do `FILE-FORMAT.md` §2.
  - Provar com o `sample.blk`: gravar, abrir no Blackboard, comparar.
  - Provar com uma cópia do quadro real.
- Atalhos do §13.

Bibliotecas a aprovar: `arboard` (área de transferência), diálogos de
ficheiros (`craft-dialogs` ou `rfd`), `rand` (marca de gravação).

**O autor vê:** consegue arrumar imagens num quadro, gravar, e abrir o mesmo
ficheiro no Blackboard sem perder nada.

## Fase 3 — Notas (4 a 8 semanas; o maior risco)

- **O modelo de texto próprio:** parágrafos, pedaços com estilo, listas,
  tarefas e tabelas.
- **Ler e escrever o HTML do Qt** (`FILE-FORMAT.md` §4.2.1). Tem de dar ida
  e volta sem perdas com o Blackboard.
- **Paginação e desenho do texto** com as mesmas métricas do Blackboard,
  para quebrar as linhas nos mesmos sítios (Segoe UI 9 pt a 96 dpi;
  Selawik onde não houver Segoe UI).
- **Escrever:** cursor, seleção, rato, teclado, IME e acentos, copiar e
  colar com formatação.
- **Formatação:** tamanhos (Ctrl+= / Ctrl+-), negrito, itálico, sublinhado,
  riscado, cores, destaque.
- **Estrutura:** listas com níveis, listas numeradas, tarefas (marcar,
  numerar, as feitas no fim), tabelas (linhas, colunas, juntar células,
  colar células).
- **Aspeto da nota:** caixa colorida, título, largura de quebra.
- **Ortografia:** feita a 22 de dezembro de 2026.

Antes de escolher, fazer um protótipo de dois ou três dias com cada um
destes caminhos, e decidir com o autor:

- (a) `parley` (paginação de texto rico, Apache/MIT);
- (b) `cosmic-text`;
- (c) o texto do próprio egui.

Bibliotecas a aprovar: a escolhida acima, e um leitor de HTML tolerante
(`html5ever` ou `tl`).

**O autor vê:** notas como no Blackboard. O teste é abrir as notas do
quadro real e vê-las iguais.

## Fase 4 — O resto do Blackboard (4 a 8 semanas)

- Desenhos e linhas presas a elementos (§3.3).
- Legenda de cores e páginas completas, com nomes, cores e reordenar (§3.5).
- Notas e imagens afixadas: o separador Pins (§6). Ler antes o §4.5 do
  `FILE-FORMAT.md`.
- Pesquisar (§7).
- Ligações da web com pré-visualização e cartões; páginas de PDF.
- Camadas, exportar (PNG/PDF), compactar o ficheiro.
- O leitor do Spotify (§6) só se o autor ainda o quiser: é muito ligado ao
  Windows.

Bibliotecas a aprovar: um leitor de PDF em Rust puro (`hayro`, que o
ArtCraft já usa) e um cliente HTTP (`ureq`).

**O autor vê:** o BoardCraft substitui o Blackboard no dia a dia, ou fica a
lista curta do que ainda falta.

## Fase 5 — Entrar no ArtCraft (2 a 4 semanas)

- `boardcraft-cli`: listar, acrescentar, exportar e procurar, e `mcp` com
  `--automation-read-root` e `--automation-write-root`.
- Registo de comandos, temas (`craft-ui`), traduções (`craft-i18n`,
  inglês como base) e acessibilidade (regra 21).
- Instaladores: MSI e zip portátil no Windows, DMG no Mac, AppImage, deb e
  rpm no Linux. `SHA256SUMS.txt` em cada versão.
- Ícone próprio, e assinatura no Mac (precisa de uma conta Apple Developer
  do autor).
- Propor a app ao ArtCraft.

Bibliotecas a aprovar: `clap`, `rmcp` (MCP oficial em Rust), crates do
`craft-libs`.

## Notas

- As durações são estimativas grosseiras. Dependem de quantas sessões há
  por semana e do que a Fase 3 revelar.
- O Blackboard continua a ser usado e mantido até o BoardCraft o
  substituir. Os dois abrem os mesmos ficheiros.
- Cada fase pode ser publicada como versão de teste (0.1, 0.2, …), só
  quando o autor disser "publica".
