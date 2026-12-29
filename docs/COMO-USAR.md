# BoardCraft — Como usar

## Instalar no Windows

Há dois ficheiros, feitos por `packaging\windows\build.ps1` e deixados em
`target\package\`:

- **O instalador** (`boardcraft-0.3.6-windows-x64.msi`): instala só para o
  teu utilizador, sem pedir administrador, e põe o BoardCraft no menu
  Iniciar. Um duplo clique abre os `.bcraft` no BoardCraft. Os `.blk`
  **continuam a abrir no Blackboard**; o BoardCraft
  aparece em "Abrir com".
- **O zip** (`…-portable.zip`): descompacta e corre, sem instalar.

Nenhum dos dois está assinado. Por isso, o Windows pode avisar que não
conhece o programa.

## Atualizar

O BoardCraft pergunta, na primeira vez, se pode procurar versões novas uma
vez por dia. Pergunta só ao GitHub e não envia nada sobre ti nem sobre os teus
quadros. Muda-se em **File → Settings → General**, e **Help → Look for a New
Version** procura logo.

Quando há uma, aparece um aviso em baixo. Carrega em **Update**:

1. O instalador é descarregado, e só fica se tiver chegado intacto.
2. Se o quadro tiver alterações, o programa pergunta se as queres gravar.
3. A janela fecha, a versão nova instala-se e o mesmo quadro volta a abrir.

Fecha antes as outras janelas do BoardCraft; o programa avisa se houver
alguma. A app de IA pode ficar aberta: passa a usar a versão nova quando a
voltares a abrir.

No Mac, no Linux e na versão portátil, o aviso abre a página para
descarregares.

## Instalar no Mac

Precisa do macOS 11 ou mais recente; serve para processadores Apple e Intel.

1. Abre o `.dmg` e arrasta o BoardCraft para a pasta **Applications**.
2. Abre-o. A app não está assinada, por isso o Mac recusa da primeira vez.
3. Vai a **Definições do Sistema → Privacidade e segurança**, desce até ao
   aviso sobre o BoardCraft e carrega em **Abrir mesmo assim**.

Para abrir um quadro, usa **File → Open** ou arrasta-o para a janela. O
duplo clique no ficheiro ainda não funciona. Onde aqui se diz **Ctrl**, no
Mac é **Cmd**.

## Instalar no Linux

- **Ubuntu 22.04, Debian 12 ou mais recentes:** `sudo apt install ./boardcraft-…-linux-x64.deb`.
- **Outros:** descompacta o `.tar.gz` e corre `boardcraft`, lá dentro.

No Mac e no Linux, o leitor de música e o SpaceMouse não estão disponíveis.

## Antes de usar nos teus quadros

O BoardCraft abre e grava também os `.blk`. Nesta primeira versão, trabalha
numa **cópia** até confirmares que o Blackboard a abre como esperas.

Se o mesmo ficheiro estiver aberto nos dois programas, quem o tiver aberto
é avisado quando o outro grava.

**Se faltar a luz a meio de uma gravação**, abre o quadro como sempre: volta a
ficar como estava antes dessa gravação, e o programa avisa. Se ao lado dele
houver um ficheiro que acaba em `-journal`, não o apagues: é o que permite
recuperá-lo.

## Gravação automática

Um quadro que já tenha ficheiro grava-se sozinho a cada 5 minutos, se houver
alterações. O programa espera por uma pausa, para não te interromper. Em
**Ficheiro → Definições → Geral** mudas os minutos ou desligas.

- Um quadro novo tem de ser gravado por ti a primeira vez.
- Se o ficheiro mudou noutro computador, ou já não está no sítio, não grava
  por cima.
- Fechar sem gravar já não volta ao que tinhas ao abrir. Para experimentar
  coisas num quadro, faz antes uma cópia, ou desliga a gravação automática.

## Os últimos quadros

Ao abrir o programa aparecem os últimos 12 quadros, cada um com uma imagem do
que estava à vista quando foi gravado. A imagem vai dentro do próprio
ficheiro, também nos `.blk`; a lista fica só no teu computador. Um quadro que
esteja só no OneDrive aparece sem imagem, para não ter de ser descarregado.

## `.bcraft` e `.blk`

Os quadros novos gravam-se em **`.bcraft`**. Por dentro são iguais aos `.blk`
do Blackboard, por isso passar de um para o outro não perde nada.

- Um `.blk` aberto no BoardCraft **continua `.blk`** quando gravas, para o
  poderes abrir no Blackboard.
- **Para converter:** File → Save As, e escolhe "BoardCraft" ou
  "Blackboard". Fica um ficheiro novo, e é nesse que continuas; o
  antigo fica como estava.
- O Blackboard não conhece os `.bcraft`: converte-os primeiro.

Depois de converter ficas com dois quadros separados. O que mudares num não
aparece no outro.

## Descobrir os comandos

- **F1** mostra os atalhos principais. Mudam-se em **File → Settings**.
- A barra de ferramentas arrasta-se pela pega; a barra do elemento aparece
  ao escolhê-lo; o botão direito tem o resto.
- O **íman** da barra (ou **Shift+G**) encaixa na grelha o que moves ou
  redimensionas. O botão à esquerda mostra a grelha.
- **Fast Reading**, o botão à direita do íman (ou **Ctrl+Shift+B**), põe a
  negrito o início de cada palavra das notas, para as leres mais depressa.
  Só muda o que vês: o quadro fica igual.
- **Ctrl+=** e **Ctrl+-** (ou **Ctrl** com **+** e **−**) aproximam e afastam
  o quadro. Com texto ou notas escolhidas, mudam o tamanho das letras.
- **Espaço** volta a pegar na última ferramenta que usaste: um stamp, uma
  linha, uma forma ou o texto. Outra vez, larga-a.
- Os botões e menus crescem e encolhem com a janela. Em **File → Settings →
  General** podes escolher um tamanho fixo.
- **File → Settings** tem tudo o resto, em separadores: geral, quadro,
  elementos, línguas, rato, caneta e toque, rato 3D e atalhos.

As definições ficam guardadas em `%APPDATA%\BoardCraft`, fora da pasta do
programa. Instalar uma versão nova por cima não lhes mexe.

Para voltar ao início: **File → Settings → Reset…**, e escolhe só aquela
página ou tudo. Os quadros, a lista dos recentes e as palavras que juntaste
ao dicionário ficam.

## Tema claro, escuro ou teu

Em **File → Settings → General**, escolhe **Dark**, **Light** ou **Custom**.
Muda logo, sem fechar o programa.

- **Custom** começa igual ao tema que estavas a usar. Mudas a cor dos painéis,
  do texto, dos destaques, do fundo do quadro e da grelha.
- **Cada tema guarda o seu fundo e a sua grelha.** Se mudares para o claro e
  voltares, o teu fundo escuro está como o deixaste.
- **Os quadros não mudam.** O tema é deste computador e não vai no ficheiro. As
  letras das notas sem fundo passam a preto ou branco, para se lerem.
- Se as cores do texto e dos painéis forem quase iguais, o programa usa preto
  ou branco no texto.

## Camadas e legenda

As duas estão no mesmo painel, à direita: as camadas em cima e a legenda em
baixo. Arrasta a linha entre elas, ou a margem do painel, para mudar o
tamanho; o programa lembra-se. Cada uma tem o seu botão na barra de
ferramentas, e a que ficar sozinha ocupa o painel todo. A biblioteca de PDFs
fica por baixo das duas.

## Biblioteca de PDFs

**Ver → Biblioteca de PDFs**, ou o botão das folhas na barra, mostra todos os
PDFs do quadro, de todas as páginas, com a primeira folha de cada um. Um PDF
que esteja em vários sítios aparece uma vez, com os nomes das páginas.

- **Um clique** abre-o numa janela. Muda de folha com as setas ou com a roda
  do rato, e aumenta a janela por um canto para ver melhor.
- **O olho** mostra-o no quadro, mesmo noutra página. Se estiver em vários
  sítios, outro clique vai ao seguinte.
- **O botão direito** também deixa guardar o ficheiro original.

Nas páginas de sketch a biblioteca não aparece.

## Cores

Todos os botões de cor abrem a mesma paleta. As cores da legenda da página
aparecem primeiro: ao passar o rato, vês o que cada uma quer dizer. Depois vêm
os cinzentos, do branco ao preto, e uma família de cor em cada coluna, da mais
clara à mais escura.
Quando já há uma cor, em baixo escolhes a opacidade.

## Fazer um grupo

Escolhe dois ou mais elementos, com **Shift** e um clique em cada um ou
arrastando uma caixa à volta. Na barra que aparece por cima, o primeiro botão,
**Group**, junta-os num grupo. Também dá com **Ctrl+G**.

## Escrever

- **T** transforma o cursor na ferramenta de texto. Um clique numa nota, num
  título, numa imagem ou na descrição dela põe o cursor nesse sítio. Num
  sítio vazio cria uma nota nova. **T** outra vez, ou **Esc**, larga a
  ferramenta.
- **Ctrl+T** cria uma nota onde está o rato, sem clicar.
- O duplo clique continua a abrir o texto sem ferramenta nenhuma.
- **Ctrl+V** cola palavras no sítio do cursor. O **botão direito** no texto
  tem cortar, copiar, colar e escolher tudo.
- **Ctrl+A** e **Ctrl+C** copiam a nota toda, com o título por cima. Cortar
  leva só o texto: o título fica na nota.
- Uma imagem copiada não entra no texto: fica no quadro, por baixo da nota.

## Tabelas

O botão da tabela, na barra de ferramentas, pergunta o tamanho. **Alt+T** faz
logo uma de 3 × 3. Com o cursor numa célula, a barra da nota ganha botões para
juntar uma linha ou uma coluna. O resto está no botão da tabela dessa barra,
ou no **botão direito** dentro da célula.

- **Cor de uma célula:** clica nela até ter o contorno azul e usa o quadrado
  de cor da barra. Ou, sem abrir a nota, **botão direito** na célula → **Cell
  colour**.
- **Cor da nota:** é o mesmo quadrado, quando nenhuma célula está escolhida.
  **Esc** sai da tabela.
- **Escolher várias células:** arrasta de uma para outra. Fica escolhido o retângulo
  entre as duas, como numa folha de cálculo. O menu também escolhe a linha, a
  coluna ou a tabela.
- Cores, negrito, alinhamento, apagar e copiar aplicam-se a todas as células
  escolhidas.
- **Border colour** muda a cor das linhas da tabela, ou esconde-as.
- **Heading Row** e **Striped Rows** dão um cabeçalho e riscas.
- **Move** troca a linha ou a coluna com a do lado. Não atravessa o cabeçalho
  nem células unidas.

## Línguas

A língua dos menus e as da ortografia são escolhas separadas, ambas em **File
→ Settings → Language**. Podes ter o programa em inglês e escrever em
português, com o inglês como segunda língua.

O BoardCraft começa na língua do computador. Há 30, e a mudança é imediata.
Este guia usa os nomes em inglês.

As traduções foram feitas com a ajuda de IA e ainda não foram revistas por
quem fala cada língua. Se vires um erro, diz: cada uma é um ficheiro de texto
em `locales/`.

## Ligar com setas e linhas

Com uma seta ou uma linha na mão, passa por cima de uma nota ou de uma imagem.
Aparecem **nove pontos**, e o que vai ser usado fica azul:

- **Nos quatro cantos e a meio dos quatro lados:** a ponta fica presa a esse
  ponto.
- **No centro:** a ponta aponta para o meio e para na borda. Muda de sítio
  sozinha quando afastas ou aproximas os elementos.

Para mudar uma ponta depois, escolhe a linha e arrasta a ponta para outro
ponto. As setas param no título da nota e na descrição da imagem, sem lhes
passar por cima.

**A curva e a seta curva** desenham-se de uma ponta à outra: carrega, arrasta e
larga. Saem e entram a direito no lado do elemento, e a curva refaz-se sozinha
quando os elementos mudam de sítio.

**Para lhe mudar a forma,** escolhe a curva e arrasta as **pegas azuis**, uma em
cada ponta. A pega que arrastares fica como a puseste. Para voltar a ser
automática, leva-a até à ponta da linha.

## Formas com cor de fundo

O círculo, o quadrado, o triângulo, o pentágono e o hexágono podem ter duas
cores: uma de **fundo** e outra de **contorno**. Os dois botões estão na barra do
desenho, para as formas novas, e na barra que aparece ao escolheres uma forma.
**Sem fundo** volta a deixá-la vazia. Uma forma com fundo também se agarra por
dentro.

## Imagens e PDFs: onde ficam e como os enviar

Ao largares uma imagem ou um PDF no quadro, o **ficheiro inteiro** fica guardado
dentro do quadro, com todas as páginas. Podes mudar o original de sítio ou
apagá-lo: o quadro não precisa dele. Se depois alterares o original, o que está
no quadro não muda.

**Para enviares um a alguém:** escolhe-o e carrega em **Guardar o ficheiro
original**, na barra que aparece por cima ou com o botão direito. Sai igual ao que
entrou, sem o corte nem as alterações que lhe fizeste no quadro.

**Para tirares todos os da página:** **Ficheiro → Exportar imagens para uma
pasta**.

## Páginas

- **Ctrl+→** e **Ctrl+←** passam para a página seguinte e para a anterior,
  também nas de sketch. **Ctrl+PgDn** e **Ctrl+PgUp** fazem o mesmo. Enquanto
  escreves, as setas mexem o cursor.
- **Duplicar:** botão direito no separador → **Duplicar página**, ou
  **Inserir → Duplicar página**. A cópia fica ao lado, com tudo o que a página
  tem: grupos, setas, notas afixadas, legenda e, num sketch, as camadas. Mudar
  uma não muda a outra.

## Página de sketch

É uma folha para desenhar à mão, com camadas, dentro do mesmo quadro. Carrega
no **+** ao lado dos separadores e escolhe o tamanho da folha. As páginas de
sketch têm um lápis no separador.

**Para passar o desenho a uma IA ou a outro programa:** carrega em **Copiar o
sketch**, em cima à direita, ou em **Ctrl+C**, e cola lá. Vai a folha inteira,
como a vês, com o tamanho verdadeiro. Se houver uma parte selecionada, vai só
essa. **Ctrl+Shift+C** copia só a camada em que estás, sem fundo.

**Ferramentas**, à esquerda:

| Tecla | Ferramenta | Tecla | Ferramenta |
|---|---|---|---|
| **P** | Lápis | **G** | Encher |
| **N** | Caneta | **I** | Apanhar uma cor |
| **K** | Marcador | **L** | Linha reta |
| **B** | Pincel | **U** | Retângulo |
| **A** | Aerógrafo | **O** | Elipse |
| **S** | Esbater | **M** | Selecionar um retângulo |
| **E** | Borracha | **Q** | Laço |
| **V** | Mover e redimensionar | **Y** | Pintar dos dois lados |

- **Em cima** mudas a cor, o tamanho, a opacidade, a dureza e a mão firme, que
  alisa a linha. **[** e **]** mudam o tamanho do pincel. Cada pincel lembra-se
  do que escolheste.
- **Pressão da caneta:** os dois últimos botões dizem se carregar mais torna a
  linha mais grossa e a cor mais forte. A ponta de trás da caneta apaga.
- **Shift** faz linhas direitas, quadrados e círculos. **Alt** e um clique
  apanham uma cor da folha.
- **Espaço** e arrastar movem a folha; um toque no **Espaço** volta à
  ferramenta anterior. **vírgula** e **ponto** rodam a folha, **F** mostra-a ao
  espelho e **0** endireita-a. O desenho não muda.

**Camadas**, à direita:

- Clica numa para a usares, arrasta para mudar a ordem, dois cliques mudam o
  nome. O olho esconde-a.
- Por cima da lista escolhes o **modo de mesclagem** (Multiplicar, Ecrã,
  Sobrepor, Luz suave e outros) e a **opacidade**.
- Os três botões trancam a camada, deixam pintar só onde já há alguma coisa, e
  mostram a camada só onde a de baixo tem alguma coisa.
- Em baixo mudas a cor do papel, ou tornas o fundo transparente.

**Imagens de referência:** cola-as, arrasta-as para a folha ou usa o botão da
imagem nas camadas. Cada uma fica numa camada nova. Com **V**, arrasta para
mover; os cantos redimensionam e, logo fora deles, roda. Com **Shift**, um
canto estica à vontade. Enquanto não pintares nela, podes mudar-lhe o tamanho
as vezes que quiseres sem perder qualidade.

**Ficheiro → Exportar o quadro como imagem** guarda a folha como PNG. Cada página de sketch tem o
seu próprio **Ctrl+Z**, que só dura enquanto o quadro está aberto. No
Blackboard, cada camada aparece como uma imagem solta.

## Listas de tarefas

Ao passar com o rato por uma tarefa, aparecem **seis pontos** antes do
círculo. Arrasta-os para mudar a tarefa de lugar na lista.

**Tarefas com números:** os botões da numeração e das tarefas, na barra do
texto, podem estar ligados ao mesmo tempo. Cada tarefa fica com o círculo e o
número, e cada botão tira só o que é seu. As tarefas acabadas não contam.

## Títulos e descrições

Ao escrever o título de uma nota ou de um grupo, ou a descrição de uma
imagem, aparece a barra do texto:

- **Negrito, itálico, sublinhado, riscado, cor e realce** mudam as letras
  escolhidas. Ao abrir, está tudo escolhido.
- **O tamanho e o lado** mudam o título ou a descrição por inteiro.
- As últimas cores são as da faixa e, num título, as da nota ou do grupo.

As letras ficam pretas ou brancas sozinhas, conforme a cor que têm atrás, a
não ser que lhes escolhas uma cor.

Uma nota nova pode começar pelo título: carrega no botão do título, escreve-o
e carrega em **Enter** para passar ao texto. Se não escreveres nem título nem
texto, a nota desaparece.

Guarda-se com **Enter**. **Esc** deixa tudo como estava, cores incluídas.
No Blackboard, as palavras, o tamanho e as cores da faixa são iguais, mas o
negrito, o realce e os outros estilos das letras não aparecem.

## Um só tamanho de texto

Normalmente uma nota nova fica com letras do tamanho em que estás a ver o
quadro. Se preferires tudo com um tamanho certo: **Texto → Um só tamanho de
texto…**, marca a primeira opção e escreve o tamanho.

- **Vale para** as notas e as descrições das imagens. Os títulos das notas e
  dos grupos têm sempre o dobro. É assim em todas as páginas do quadro, e também
  no que colares e no que uma IA juntar.
- **Uma nota** só muda de largura, pelos lados. Esticar um grupo ou uma imagem
  não estica as letras. O **A+** e o **A−** desaparecem.
- **Fica guardado no quadro.** Com **Os quadros novos também**, os próximos
  quadros já começam assim.
- **Ao desligar**, cada nota, título e descrição volta ao tamanho que tinha. O
  **Ctrl+Z** não desfaz esta escolha.
- As notas ficam no mesmo sítio, por isso um tamanho maior pode pô-las umas por
  cima das outras. As notas afixadas têm o tamanho próprio do painel.

## Caneta e toque

- **Um dedo** move o quadro; se um elemento estiver escolhido, move-o. Um
  toque escolhe, e ficar com o dedo parado abre o menu do botão direito.
- **Dois dedos** aproximam, afastam e movem.
- **A caneta** faz o que o rato faz. Ao desenhar, mais força dá uma linha
  mais grossa. A borracha da caneta tira desenhos.

Em **File → Settings → Pen and Touch** vês se o computador tem ecrã tátil e
caneta, e mudas o que faz um dedo, o botão da caneta e a borracha. **Larger,
easier to touch** faz botões maiores.

## Música

**Ctrl+Shift+M**, o botão da nota musical ou **View → Music Player** mostram
um pequeno leitor por cima do quadro, com o que está a tocar no computador:
o Spotify, ou um vídeo no navegador. Se houver vários, o Spotify ganha.

- Tem os botões para a música anterior, pausa e seguinte. A linha arrasta-se
  para andar na música, quando o programa que toca o permite.
- Arrasta-se para qualquer sítio do quadro, e fica lá da próxima vez.
- Não precisa de conta nem de internet: pergunta ao Windows.
- O volume muda-se no computador ou no próprio Spotify.

## Calculadora

Abre-se no botão da calculadora, na barra de cima, ou em **Ver → Calculadora**.
Arrasta-a para onde quiseres. Tem três separadores:

- **Clássica:** faz uma conta de cada vez, pela ordem em que carregas: 2 + 3 × 4
  dá 20. Também podes escrever no teclado; clica primeiro no mostrador. 200 + 10 %
  dá 220.
- **Percentagens:** preenches os dois números e o resultado aparece logo.
- **Regra de 3:** 3 está para 12, como 5 está para… 20. Escolhe **Inversa**
  quando mais de um é menos do outro, como pessoas e dias de trabalho.

Podes escrever os decimais com vírgula ou com ponto. Um clique no resultado
copia-o; na clássica, usa o botão de copiar ou **Ctrl+C**.

**Conversões:** escolhe comprimento, volume ou peso e massa, escreve o número e
diz em que unidade está. A lista mostra-o logo em todas as outras; um clique
numa linha copia o resultado. Newtons e quilonewtons (N e kN) são o peso na
Terra.

**Tamanho:** muda-se em **Ficheiro → Definições → Geral**, de 70 a 200 %. Numa
janela baixa, encolhe até caber.

## Relógio

**Ver → Relógio**, ou o botão do relógio na barra, abre um painel com três
separadores. Arrasta-se para qualquer sítio, como a calculadora, e tudo
continua a contar com o painel fechado ou a janela minimizada.

- **Temporizador:** escreve as horas, os minutos e os segundos, ou escolhe um
  dos tempos prontos, e carrega em **Iniciar**. Podes pôr em pausa.
- **Cronómetro:** **Volta** aponta o tempo de cada volta sem parar a contagem.
- **Alarme:** escreve a hora e carrega em **Adicionar**. Podes ter vários, e
  desligar cada um sem o apagar. Tocam uma vez.

**Modo compacto:** o botão **−**, ao lado do de fechar, deixa só o tempo e o
botão de pausa. Se o temporizador e o cronómetro estiverem os dois a contar,
aparecem um por baixo do outro. O **+** volta a mostrar tudo.

**Tamanho:** muda-se em **Ficheiro → Definições → Geral**, de 70 a 200 %, e
também vale para o modo compacto.

Quando o tempo acaba, aparece um aviso a meio do quadro e ouve-se um toque,
até carregares em **Parar** ou durante um minuto. Com o rato em cima do botão
da barra, vês quanto falta.

Só tocam com o BoardCraft aberto e o computador acordado. O temporizador e o
cronómetro perdem-se ao fechar o programa; os alarmes ficam guardados, e se um
passar com o programa fechado, ele avisa-te quando voltares a abrir.

## SpaceMouse

Liga o SpaceMouse ao computador; o BoardCraft encontra-o sozinho, mesmo já
aberto.

- **Para os lados, para cima e para baixo:** o quadro acompanha a mão.
- **Puxar para ti ou empurrar:** aproxima ou afasta, a partir do meio da
  janela.
- **Quanto mais força, mais depressa.** Um toque leve é lento e preciso.

Em **File → Settings → 3D mouse** vês se está ligado e mudas as duas
velocidades, o sentido de cada movimento, e se o zoom se faz a puxar e
empurrar ou a levantar e carregar. Por agora, só no Windows.

## Emails do Outlook

- **Ligação ao email original:** no Outlook, copia a ligação do email e
  cola-a no quadro com **Ctrl+V**. Fica uma nota com um envelope, que abre o
  email no navegador ou no Outlook, conforme o que o Windows tiver escolhido
  para essas ligações. Na versão web, a ligação é o endereço da página com o
  email aberto. Se a ligação não trouxer o assunto, a nota chama-se "Email";
  duplo clique no título muda-o.
- **Email guardado:** guarda-o como `.eml` e arrasta o ficheiro para o
  quadro. A nota fica com quem enviou, o texto e os anexos, e o envelope abre
  essa cópia no programa de email.

Arrastar um email diretamente do Outlook não funciona: o Outlook não entrega
um ficheiro. Os `.msg` do Outlook clássico não são lidos.

## Ortografia

Na primeira nota que escreveres aparece um aviso com o botão **Install**, que
descarrega o dicionário de português (1,6 MB, uma vez por computador). O
inglês já vem incluído. Se carregares em **Not Now**, não há sublinhados nem
correções, e o aviso volta quando abrires o programa outra vez.

- As palavras desconhecidas ficam sublinhadas só enquanto escreves na nota.
- **Botão direito** numa palavra sublinhada: sugestões e **Add to
  Dictionary**. As tuas palavras ficam em
  `%APPDATA%\BoardCraft\words.txt`.
- Os erros comuns ("nao", "teh") corrigem-se ao acabar a palavra. **Ctrl+Z**
  logo a seguir devolve o que escreveste.
- As duas línguas e os dois interruptores estão em **File → Settings →
  Language**.

## Linha de comandos

`boardcraft-cli.exe`, que vem com o instalador e no zip, trabalha com
quadros sem abrir a janela. Escreve só `boardcraft-cli` para ver tudo.

```powershell
boardcraft-cli read quadro.bcraft
```

```powershell
boardcraft-cli find quadro.bcraft parafusos
```

```powershell
boardcraft-cli export quadro.bcraft quadro.svg
```

```powershell
boardcraft-cli convert quadro.blk
```

O último faz um `quadro.bcraft` ao lado, ou o contrário se lhe deres um
`.bcraft`. Nunca escreve por cima de um ficheiro que já exista.

Os comandos que mudam um quadro (`add-note`, `add-picture`, `change`, `compact`)
pedem que ele esteja fechado em todas as janelas.

## Perguntar a uma IA

O **balão com a estrela**, no fim da barra de ferramentas, ou **Help →
Connect to AI**. Serve qualquer IA, de uma de três maneiras.

**Apps de IA com MCP.** O MCP é a forma comum de ligar um programa a uma IA,
e muitas apps já a têm. Assim, a IA lê os quadros sozinha e vê as imagens.

1. Escolhe a pasta dos quadros.
2. Em **On this computer** estão as apps de IA que o BoardCraft encontrou.
   Carrega em **Add** ao lado da tua.
3. Fecha essa app por completo e volta a abri-la.

O **Add** só junta a ligação às definições da app: o resto fica igual, e a
versão original fica guardada ao lado, num ficheiro que acaba em
`.before-boardcraft`. As mudanças seguintes guardam a versão anterior noutro,
que acaba em `.before-boardcraft-2`. **Remove** tira a ligação. **Update**
aparece quando a app está a ler outra pasta, ou quando mudaste a autorização
para alterar os quadros, e passa-a para o que escolheste.

**Outras apps com MCP.** Se a tua não estiver na lista, carrega em **Copy
Settings** e cola nas definições dela, onde diz MCP. Se a app pedir antes um
comando, usa **Copy Command**.

**Qualquer outra IA.** Carrega em **Copy Board Text** e cola na conversa. Vai
tudo o que está escrito no quadro aberto, sem as imagens.

Depois pergunta o que quiseres. O painel tem exemplos: um clique copia-os.

O que uma app ligada por MCP consegue ver:

- **O mapa do quadro:** páginas, grupos, quanto há em cada um, o que querem
  dizer as cores da legenda e em que meses se trabalhou.
- **Tudo o que está escrito:** notas, títulos, descrições, tarefas, tabelas.
- **O registo de datas:** o que foi feito e editado, dia a dia, com a hora.
  Os elementos antigos não têm data própria, mas os grupos têm.
- **As ligações:** o que cada seta e cada linha une. Só são certas as que estão
  presas aos elementos. Numa seta solta, a IA recebe um palpite, pelo que está
  mais perto, e sabe que é um palpite.
- **As imagens**, para as descrever ou ler o que está nelas. Vê até 8 de cada
  vez, recortadas como no quadro, sem o que foi desenhado por cima. Também se
  pode aproximar de uma zona, com a resolução original. Mesmo assim pode
  enganar-se em cotas e letra pequena.

**Apresentações.** Pede à app uma apresentação sobre o quadro. O BoardCraft
dá-lhe os textos, as ligações e as imagens, que ficam numa pasta ao lado do
quadro. Quem faz a apresentação é a app, se souber criar ficheiros.

**Deixar a IA alterar os quadros.** Vem desligado. Marca **Let the AI change
the boards too**, carrega em **Add** ou **Update** ao lado da app, e volta a
abri-la. O quadro tem de estar aberto no BoardCraft. A IA passa a poder:

- juntar notas, tarefas, grupos e setas;
- juntar imagens da internet, ou ficheiros que estejam na pasta dos quadros;
- mudar títulos e palavras, juntar texto e concluir tarefas;
- mover e arrumar elementos, sem os pôr por cima de outros;
- arrumar tudo num mapa de ideias: a ideia ao centro e os temas à volta, ligados
  por setas.

Não pode apagar elementos, nem mexer no que está num grupo trancado.

**Imagens.** Pede-as com o resto: "faz um quadro sobre esta ideia, com imagens
de referência". A IA procura-as com a pesquisa dela, dá os endereços ao
BoardCraft, vê cada uma antes de a escolher e põe-nas no quadro, com o site de
onde vêm escrito por baixo. Um clique no site abre a página. Se um site recusar,
ela procura outra. Quase todas têm direitos de autor: servem de referência.
O BoardCraft só vai aos endereços que a IA pede, e nunca a outros computadores
da tua rede.

As alterações aparecem logo no quadro, com um aviso que diz em que páginas a
IA mexeu, e **nada fica gravado até tu gravares**. Se não gostares, **Desfazer**
no aviso tira o último pedido dela em todas as páginas, estejas em qual
estiveres. Se já mexeste numa dessas páginas depois da IA, o programa pede-te
para desfazeres isso primeiro. **Ctrl+Z** só desfaz na página que está aberta.
Também podes fechar o quadro sem gravar. Fechar sem gravar perde também o que tu fizeste
desde a última gravação, por isso grava antes de pedires.

Enquanto houver alterações da IA por gravar, a gravação automática espera.
Volta a trabalhar quando gravares ou as desfizeres. Se estiveres a escrever ou
a arrastar, a IA espera uns segundos e depois pede-te para acabares.

A IA vê o quadro aberto como está na janela, mesmo por gravar. Só as imagens
acabadas de juntar é que precisam de ser gravadas primeiro.

Tudo isto só dentro da pasta escolhida. O que a IA lê vai para a empresa dela,
como o que lá escreves.

Se colaste a ligação à mão numa app que não está na lista, apaga lá
"boardcraft" para a desfazer. Pela linha de comandos, `boardcraft-cli ai-apps`
mostra as apps encontradas, `connect PASTA --app NOME` liga uma,
`disconnect NOME` desliga-a, e `connect PASTA` mostra o que colar nas outras.
Com `--allow-editing` no fim, a app também pode alterar os quadros.

No Windows, a app usa uma cópia do `boardcraft-cli.exe`, em
`%LOCALAPPDATA%\BoardCraft`. Assim não precisa de estar fechada para o
BoardCraft se atualizar. As ligações feitas até à 0.3.1 ainda usam o original:
carrega uma vez em **Update** ao lado da app para as mudar.
