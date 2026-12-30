# Proveniência

Registo do que o BoardCraft aprendeu a partir de fontes que não são suas.
Serve para mostrar, a quem perguntar (o ArtCraft, por exemplo), que o código
é novo.

## Regras

- O código Python do Blackboard e os testes dele (GPL-3) nunca se leem.
  O autor decidiu-o a 21 de dezembro de 2026. O registo de
  leituras que havia aqui estava vazio nessa data.
- As dúvidas sobre comportamento resolvem-se com o documento de design, a
  ver o Blackboard a funcionar, ou a perguntar ao autor.
- Cada imagem, ícone, letra ou ficheiro de teste novo fica também aqui:
  quem o fez, ou de onde vem, e com que licença.

## Fontes de partida

| Data | Fonte | O que é | Notas |
|---|---|---|---|
| 2026-12-04 | Documento de design do Blackboard 18.5 (`docs/DOCUMENTO-DE-DESIGN.md` no repositório dele) | Escrito pelo autor com a ajuda de IA: o que o programa faz e porquê, sem código | Especificação do comportamento. Não vai neste repositório |
| 2026-12-04 | `docs/FILE-FORMAT.md` | Formato `.blk`, descrito a partir de ficheiros reais e de experiências com o programa | Interoperabilidade |
| 2026-12-04 | `amostra/sample.blk`, `sample-rows.json` | Quadro de exemplo gravado pelo Blackboard 18.5. As imagens são gradientes gerados para o efeito. | Ficheiros de teste |

## Recursos (imagens, ícones, letras)

| Recurso | Origem | Licença |
|---|---|---|
| Letras da interface (Ubuntu Light, Hack, Noto Emoji, emoji-icon-font, egui-icons) | Vêm dentro da biblioteca `epaint_default_fonts` 0.37.0, sem alterações | (MIT OR Apache-2.0) AND OFL-1.1 AND Ubuntu-font-1.0 |
| Letras de substituição para PDF que só dizem o nome delas | Vêm dentro da biblioteca `hayro` 0.10, sem alterações | Ver `THIRD-PARTY.txt`, que vai com cada pacote |
| Ícone do programa (`assets/app-icon/`) | Desenhado pelo autor do BoardCraft para o Blackboard (agosto de 2026); não é o ícone do BeeRef. Confirmou-o e autorizou o uso aqui a 22 de dezembro de 2026. `boardcraft.svg` é o original; os outros tamanhos são feitos a partir dele por `write_the_icon_files`, em `apps/boardcraft/src/icons.rs`. | MIT OR Apache-2.0 no BoardCraft, por decisão do autor |
| Cores da paleta (`apps/boardcraft/src/widgets.rs`) | Jehkoba64, de Jehkoba: 64 cores, tiradas de `lospec.com/palette-list/jehkoba64` a 26 de dezembro de 2026. O autor do BoardCraft pediu as cores que tinha no Blackboard, que usa esta paleta. Só os valores das cores, sem copiar ficheiros. A ordem é nossa: saíram quatro tons e entraram um vermelho-escuro e onze cinzentos. | O Lospec oferece-a para descarregar de graça, mas não diz a licença |
| Quadro de exemplo do tutorial (`assets/example/desk-lamp.bcraft`) | Inventado para o BoardCraft. As imagens, o PDF, o email e o sketch foram calculados ou escritos por código nosso, com a ajuda de IA, sem fotografias nem ficheiros de outros. O PDF só diz o nome da letra Helvetica, não a traz. As pessoas e os preços não existem. | MIT OR Apache-2.0 |
| Imagem do programa na página do projeto (`docs/images/boardcraft.png`) | Fotografia da janela do BoardCraft com o quadro de exemplo do tutorial. As letras das notas são a Selawik. | MIT OR Apache-2.0 |
| Ícones dos botões, stamps e envelope | Desenhados por nós em código (`apps/boardcraft/src/icons.rs`, `crates/board-core/src/stamps.rs`) | MIT OR Apache-2.0 |
| Dicionários de inglês (`assets/spelling/en-gb`, `en-us`) | SCOWL 2026.02.25, de Kevin Atkinson, copiados sem alterações de `storytold/craft-i18n` (commit `78acd5c5`, `language-data/`), que os inclui nas apps do ArtCraft | Licença própria do SCOWL, permissiva, e BSD: ver `LICENCE-SCOWL.txt` ao lado. O ArtCraft ainda não a tem na lista geral |
| Dicionários das outras línguas | Não vão com o programa. O utilizador descarrega-os da coleção do LibreOffice, no commit e com as somas de verificação que o ArtCraft usa (`crates/board-core/src/spelling/languages.rs`). As licenças vêm com eles. | GPL, LGPL ou MPL, conforme a língua |
| Som do alarme (`crates/board-bell`) | Calculado por código nosso, sem gravações nem sons de outros | MIT OR Apache-2.0 |
| Pincéis e modos de mesclagem dos sketches (`crates/board-sketch`) | Escritos por nós. As fórmulas de mesclagem são as da especificação pública do W3C, *Compositing and Blending Level 1*, e as fórmulas comuns de "linear burn" e "add". Nenhum código nem pincel de outro programa foi usado. | MIT OR Apache-2.0 |
| Listas de erros comuns (`crates/board-core/src/spelling/slips/`) | Escritas por nós, de conhecimento geral. As do LibreOffice e do Blackboard não foram consultadas. | MIT OR Apache-2.0 |
| Traduções (`locales/`) | Escritas com a ajuda de IA a partir do sentido simples do inglês, sem consultar as de outros programas, e ainda não revistas por falantes. As palavras comuns (Save, Undo, …) vêm dos catálogos de `storytold/craft-i18n` (commit `78acd5c5`), algumas corrigidas. O sérvio em letra latina é o cirílico passado letra a letra. | MIT OR Apache-2.0 |
| Letras das notas no Windows (Segoe UI) | São as do Windows, lidas do computador, tal como as do chinês, japonês, coreano e hindi, em todos os sistemas. Não vão com o programa. | — |
| Letras das notas no Mac e no Linux (`assets/fonts/selawk.ttf`, `selawkb.ttf`) | Selawik 1.01, da Microsoft: `Selawik_Release.zip` de `github.com/microsoft/Selawik`, copiadas sem alterações a 26 de dezembro de 2026, com o OK do autor. Não vieram do Blackboard. O itálico é a mesma letra, inclinada ao desenhar. | OFL-1.1: ver `LICENSE-Selawik.txt` ao lado |
