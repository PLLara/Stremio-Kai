# DESGRAÇAFLIX para Windows e Android

O app é uma locadora de VHS amaldiçoada: o menu é uma estante de fitas, os filmes ficam em caixas na prateleira e o canto inferior é um videocassete que funciona. A marca está descrita em `brand/README.md`. O executável, a pasta de instalação, o perfil e a pasta de vídeos mantêm os nomes anteriores para preservar seus dados e atalhos. O app usa Rust, [Stremio Core](https://github.com/Stremio/stremio-core/tree/d105b90402a1e1896dc8e028a2ec38e9fe2ad023) e Slint com aceleração por GPU via FemtoVG e opção de renderização por software. A interface funciona sem Chromium ou WebView2. O vídeo aparece dentro da janela do app. No Windows o MPV renderiza o vídeo na janela e o motor de torrent usa o runtime Node e módulos do app 4.8.0 sob demanda. Mantenha juntos os arquivos da distribuição. No Android o APK já inclui o motor de torrent em Rust e o player usa os decodificadores do aparelho.

## Janela e atalhos

- Arraste a parte livre da barra para mover a janela. Um duplo clique maximiza ou restaura. O botão direito na área livre abre o menu do Windows. As bordas redimensionam a janela. O botão de maximizar informa ao Windows sua área de encaixe.
- Use **Ctrl+K** para pesquisar e **Esc** para fechar um painel. Clique na capa para abrir episódios ou fontes. O botão direito na capa abre a ficha do título, onde **Minha lista** salva ou remove.
- No videocassete, **PLAY** continua o último vídeo no Início e, nas outras telas, abre o destaque ou o primeiro título. **⏪** e **⏩** trocam o destaque ou correm a prateleira. **⏸** pausa ou retoma o download. O visor mostra a hora e, durante um download, a porcentagem.
- A estante de fitas continua disponível em episódios, fontes, catálogos e addons. Em janelas baixas, o adesivo dá lugar às teclas.
- A barra e a navegação lateral continuam disponíveis ao rolar o catálogo. Em **Minha lista** e nos resultados, as capas aparecem diretamente.
- **Minha lista** reúne o que você baixou e o que salvou para ver depois. Com os dois, **Tudo**, **Salvos** e **Baixados** escolhem o que aparece. Durante um download, o andamento fica no alto.

- O **X** guarda o app na bandeja, perto do relógio, e os downloads continuam. O botão direito no ícone mostra o menu, e **Sair** encerra. Para o X encerrar de vez, mude em **Ajustes**.
- Abrir o app de novo traz a janela que já existe. Arraste um vídeo, uma legenda ou um link para a janela para abrir.
- As setas andam por toda a tela, e **Enter** abre. Controles de Xbox, PlayStation e genéricos usam o mesmo caminho: **A** escolhe, **B** volta, **X** mostra mais opções, **Y** busca, **LB** e **RB** trocam de seção. **F1** mostra todos os atalhos.
- **Ajustes**, a última fita da estante, reúne bandeja, início com o Windows, links `magnet:` e `stremio:`, notificações, idioma, legendas, pasta de downloads, privacidade e cópia da biblioteca. A lista completa do que existe está em `MELHORIAS.md`.

## Explorar e escolher uma versão

- Use o botão de informação no destaque ou clique com o botão direito em uma capa. A ficha mostra a sinopse, a nota, os gêneros e o elenco, conforme o catálogo. Clique na capa para ir direto aos episódios ou às fontes.
- Selecione uma temporada ou busque pelo título ou código do episódio, como `S02E04`. Na lista de fontes, digite partes do nome da versão, por exemplo `S02E04 WEB-DL 1080p`. Maiúsculas e separadores não importam. A busca também considera o nome do addon, a descrição e o nome do arquivo fornecido.
- Filtre as fontes pela barra acima da lista: tipo, menus por grupo, o interruptor **Em português** e atalhos com a contagem de versões. **Todos os filtros** abre o painel com qualidade, idioma, tamanho, seeds, fonte, imagem, codec, som, canais, versão, conteúdo, plataforma, addon, site e grupo de lançamento. Só aparece o que existe naquela lista.
- Um clique mostra só aquela opção, e opções do mesmo grupo se somam. O botão direito ou **Delete** esconde a opção. O seletor à direita da busca ordena por seeds, tamanho, qualidade ou português. Filtros e ordem ficam guardados em `filtros.json` para o próximo episódio. Se um filtro guardado não existir na nova lista, o app avisa e o ignora.
- Os dados são inferidos do texto do addon e do nome do arquivo, e podem faltar ou estar errados. Confira as faixas no player.
- A interface tem sons de tecla, menu, sucesso e erro. O alto-falante no visor do videocassete alterna entre volume normal, baixo e mudo, e a escolha fica em `som.json`. Nada toca por cima de um filme em andamento.
- A rolagem usa a animação do Slint. O app mantém as capas próximas à área visível, anima as trocas de destaque e respeita a preferência do Windows para reduzir animações. Se houver problema com o driver gráfico, inicie com a variável de ambiente `SLINT_BACKEND=winit-software`. Esse modo desenha na CPU. Em medições de 30/12/2026 na tela inicial, usou cerca de 35 MiB de memória privada, contra cerca de 330 MiB com a GPU, por causa do driver de vídeo.

## Player integrado

- A seta no canto superior esquerdo encerra a reprodução e volta à tela anterior. **Esc** sai da tela cheia ou volta ao catálogo.
- Use **Espaço** para pausar, **←** e **→** para voltar ou avançar, **↑** e **↓** para ajustar o volume e **M** para silenciar. Clique na linha do tempo para ir a outro ponto do vídeo.
- **A**, **J** e **O** abrem ao lado do filme as faixas de áudio, as legendas e os ajustes do vídeo: velocidade, atraso, tamanho, imagem e timer para dormir. **F** ou **F11** alterna a tela cheia. Mova o ponteiro até a borda inferior para exibir os controles.
- **I** solta o filme no player suspenso, uma janelinha por cima de tudo. Arraste para mover, use as bordas para mudar o tamanho e dê dois cliques para voltar.
- A faixa cinza na linha do tempo mostra o que já está carregado: pular para dentro dela não espera a rede. Ao lado do tempo aparecem a velocidade, os pares do torrent e quanto há guardado à frente. Um arquivo do computador aparece todo em cinza e sem velocidade.
- No fim de um episódio o próximo começa em oito segundos, com a fonte mais parecida. **N** e **B** trocam de episódio na hora. **Enter** pula a abertura quando o vídeo tem capítulos.
- Durante a reprodução de um torrent ou de um link direto, **Baixar** ou **Ctrl+D** inicia o pré-download. Use o mesmo controle para pausar e retomar. Voltar ao catálogo permite continuar baixando. Mantenha o aplicativo aberto.
- O player usa o MPV da própria instalação, o script `player.lua` e um canal local privado. Não exige configurar um player externo.

## Primeiros passos

1. Abra `kai-native.exe`. Explore Filmes, Séries e Animes ou pesquise um título e pressione Enter. Os catálogos públicos Cinemeta (filmes e séries) e Anime Kitsu (animes) fornecem capas e descrições, muitas vezes em inglês. Em **Popular no país**, escolha entre 59 países: a ordem vem do ranking público do JustWatch, com títulos em português. O app envia ao JustWatch só o país e o gênero escolhidos. Use **Minha lista** para guardar um título.
2. Abra **Addons** na barra superior. Escolha um complemento de vídeo nos diretórios oficiais ou da comunidade, importe da sua conta ou cole o endereço completo de um manifesto de confiança. Depois, selecione um filme ou episódio e escolha uma fonte.
3. Para usar um magnet diretamente, cole o link na busca e pressione Enter. O identificador BitTorrent v1 deve ter 40 dígitos hexadecimais. Também é possível abrir uma URL HTTPS direta de vídeo.
4. Para torrents, selecione **Baixar para assistir depois** ou pressione **Ctrl+D** no app durante a reprodução. Mantenha o DESGRAÇAFLIX aberto. Ele baixa um arquivo por vez, e os outros esperam na fila. Você pode pausar e retomar pela barra de progresso. Links diretos também podem ser baixados quando o servidor aceita.
5. Em **Minha lista**, abra um vídeo pronto para assistir offline. Para continuar um arquivo parcial, selecione-o. O endereço de um link direto não fica guardado: escolha a mesma fonte, e o arquivo segue de onde parou. O botão ao lado mostra na pasta, cancela ou apaga. Em torrents que dependem de rastreadores privados, pode ser preciso reabrir o link original.

## Addons do Stremio

- **Instalação local** — Cole um endereço como `https://exemplo.org/manifest.json` ou `stremio://exemplo.org/manifest.json` e confirme em **Adicionar**. O app também aceita manifestos locais por HTTP em loopback e o transporte antigo em `/stremio/v1`. Links do perfil 0.3 são verificados na abertura. Se um addon exigir configuração, abra o site indicado e cole no app o novo link gerado. Para atualizar ou remover, selecione o addon instalado.
- **Conta** — Abra **Addons → Importar da conta Stremio**, autorize pelo navegador e selecione **Já autorizei · Ler meus addons**. A importação única copia os links para a lista local e descarta a chave. A sincronização atualiza a lista da conta ao abrir o app ou quando você pedir. Para interrompê-la, escolha **Desconectar conta**. As cópias instaladas localmente permanecem. O app não envia alterações ao Stremio nem sincroniza o histórico.
- **Catálogos** — Abra **Addons → Explorar catálogos** para escolher uma coleção e seus filtros. Use **Filtros e páginas** para avançar quando o addon permitir. A busca geral consulta o Cinemeta e os catálogos instalados que aceitam busca. A abertura de um título consulta detalhes, episódios e fontes compatíveis com seu tipo e identificador.
- **Reprodução** — O player integrado aceita vídeos HTTP e HTTPS, cabeçalhos de requisição, torrents e legendas externas de texto SRT, VTT e ASS. O app mostra uma opção identificada para abrir páginas externas ou players de sites no navegador. A busca de legendas usa o identificador do vídeo e, quando informados pela fonte, o nome do arquivo, o tamanho e o hash.
- **Stremio Service local** — Ative somente se tiver um serviço compatível em `127.0.0.1:11470`. O Core encaminha fontes como arquivos compactados, NZB, YouTube e proxies para esse serviço, instalado separadamente. Sem ele, YouTube oferece um link para o navegador. DRM, aplicativos exclusivos de celular e formatos que exigem outros serviços podem não funcionar.
- **Atalhos** — O executável aceita um endereço de manifesto como primeiro argumento e pede confirmação antes de instalá-lo. As associações de links do Windows só mudam se você ligar a opção em Ajustes. Com `--sair` ele encerra a cópia aberta, e com `--bandeja` abre direto na bandeja.

## Dados e compatibilidade

- A pasta de vídeos é `%USERPROFILE%\Videos\Stremio Kai`, compartilhada com o Cinema. Arquivos incompletos usam a extensão `.part`.
- O perfil próprio fica em `%LOCALAPPDATA%\Kai Native`. O arquivo `library.json` guarda lista, histórico, referências de downloads e endereços de complementos em texto simples. Um endereço pode conter credenciais. Não compartilhe o arquivo. Os endereços dos rastreadores do torrent ficam apenas na memória do cliente.
- Catálogos e imagens consultados ficam em cache. A busca pode usar os títulos salvos quando o serviço estiver indisponível. Dados novos e fontes remotas dependem de conexão. Redes P2P expõem seu IP a outros participantes.
- A sincronização opcional grava a chave e os addons da conta em `addons.dpapi` com a proteção de dados do usuário do Windows. Os links instalados localmente ou importados uma única vez ficam em `library.json`. Não envie esses arquivos a terceiros. Instale apenas addons de confiança. Eles podem receber suas buscas e os identificadores dos títulos consultados.

## Desempenho

O desenho usa OpenGL. Em notebooks com duas placas, o driver NVIDIA pode ter um limite global de quadros, e ele também vale para este aplicativo. Para rodar na taxa do monitor sem mexer nos jogos, abra o Painel de Controle da NVIDIA, entre em "Gerenciar as configurações em 3D", depois "Configurações do programa", adicione `kai-native.exe` e desligue "Taxa de quadros máxima". O modo de energia "Preferir o desempenho máximo", no mesmo lugar, evita a pausa curta que acontece quando a placa troca a frequência da memória, e em troca gasta mais bateria.

`vendor/femtovg` é uma cópia do femtovg 0.28.0 (MIT ou Apache-2.0) com duas correções no OpenGL, marcadas com "Local change" no código: não consultar o estado de cada buffer novo e não enviar uma imagem em branco antes da imagem real. As duas faziam a interface esperar pela placa.

Para medir, execute `py -3 native/test_perf.py <exe> <perfil> 1.5`. O perfil é uma pasta com `Kai Native/movie.json` e a biblioteca de teste. A variável `KAI_PERF=<arquivo>` faz o aplicativo gravar o início e o fim de cada quadro.

## Outras plataformas

O núcleo, os addons, os filtros e as telas são os mesmos para qualquer sistema. O que depende do Windows fica em `src/frame.rs`, `src/player.rs`, `src/som_win.rs` e no cofre de `src/account.rs`. Fora dele valem os arquivos de `src/portatil`. O `build.rs` liga `cfg(mesa)` em qualquer computador e `cfg(win)` só no Windows. `src/lugar.rs` escolhe as pastas de cada sistema.

- **Android** — Android 8 ou mais novo. O menu fica embaixo e o toque longo faz o papel do botão direito. O player próprio (`java/app/desgracaflix/Tela.java`) aceita legendas dos addons e abre em uma janela flutuante. Para links diretos, também permite escolher outro player. A TV usa o controle remoto. Veja a seção de torrents no Android abaixo.
- **Linux** — Tem os mesmos recursos do Windows. O vídeo passa dentro da janela com a `libmpv` (`src/portatil/mpv.rs`), e o player suspenso é uma segunda janela por cima das outras. Bandeja, notificações, teclas de mídia, seletor de arquivos e bloqueio do sono usam o D-Bus (`src/portatil/linux.rs`). O GNOME só mostra a bandeja com a extensão AppIndicator. Sem bandeja, fechar no X encerra o aplicativo. Controles são lidos em `/dev/input/js*`. `empacotar_linux.sh` monta um AppImage com a `libmpv`, o Node e o motor de torrent dentro. No Wayland o AppImage usa o XWayland, porque o player suspenso precisa ficar por cima e escolher o lugar. `KAI_WAYLAND=1` desliga isso. **Ainda não foi montado nem aberto num Linux:** o código passa no `cargo check` para `x86_64-unknown-linux-gnu`, e o player foi conferido pelo caminho `portatil` no Windows.
- **iOS, web e macOS** — Ainda não existe pacote.

### Sensores e recursos do celular

Tudo usa as APIs do próprio Android, sem biblioteca nova. O Rust faz os pedidos por `src/nativo.rs`, e o Java em `java/app/desgracaflix` responde. Cada item só aparece em Ajustes quando o aparelho tem o recurso.

| Recurso | O que faz |
|---|---|
| Acelerômetro | Sacudir sorteia um título. Inclinar mexe a capa do destaque. No filme, sacudir soma 15 minutos ao temporizador, e **Dormir: Ao largar** pausa depois de 20 minutos com o aparelho parado |
| Proximidade | Virar a tela para a mesa pausa o filme. Desvirar continua |
| Vibração | Cada som da interface tem uma batida própria. Há também toques ao arrastar a barra, o volume e o brilho |
| Rede | Com **Baixar só no Wi-Fi**, o download espera nos dados móveis e continua sozinho. **Usar dados** libera até trocar de rede |
| Biometria | **Trancar com a digital ou senha** pede o desbloqueio ao abrir e depois de 30 segundos fora. Quem confere é o Android |
| Voz | Microfone na busca. No filme, o leitor do aparelho fala as legendas |
| Tela inicial | Widget e atalhos do ícone para continuar o último filme, abrir a lista e buscar por voz |
| Painel rápido | Bloco que pausa e retoma o download |
| Som | Volume extra, realce de vozes e a tela do sistema para trocar de caixa ou fone |
| Imagem | Salvar um quadro nas fotos, copiar um vídeo baixado para a galeria, espelhar na TV e ajustar a taxa da tela ao filme |
| Arquivos | Salvar e restaurar a biblioteca pelo seletor do sistema |
| Bateria | Em economia de energia, ou com as animações do aparelho desligadas, a interface fica parada |

Os sensores só ligam com o app à vista. As permissões novas são de vibração, rede, biometria e manter o aparelho acordado no download, e nenhuma abre pergunta. O app não pede localização, contatos, câmera nem microfone: a busca por voz abre a tela de voz do sistema.

### Torrents no Android

1. Cole um link `magnet:` na busca, compartilhe-o com o DESGRAÇAFLIX ou escolha uma fonte de torrent de um complemento. O app aceita hashes BitTorrent v1 de 40 dígitos hexadecimais. Se aparecer uma lista, escolha o vídeo desejado.
2. Use **Assistir agora** para reproduzir enquanto chegam as peças. Toque em **Baixar** no player para guardar o vídeo durante a reprodução. Para baixar sem abrir o player, escolha **Baixar para assistir depois**.
3. Em **Minha lista**, use **Pausar** ou **Retomar**. Ao concluir, o vídeo fica na pasta `Movies` do aplicativo. Toque no vídeo para assistir sem depender da fonte. Desinstalar o app apaga os arquivos dessa pasta.

O motor [librqbit](https://github.com/ikatson/rqbit) funciona dentro do APK. O player e a fila leem intervalos pelo endereço local temporário da sessão. O app busca os metadados antes da escolha e só solicita os blocos do vídeo escolhido, incluindo os que cruzam a fronteira com o arquivo vizinho. O cache temporário é liberado ao encerrar a sessão. Para o pré-download, reserve até duas vezes o tamanho que falta baixar e 200 MB de margem.

A reprodução depende da disponibilidade de pares e dos formatos de vídeo e áudio aceitos pelo aparelho. O envio de peças fica desativado. O endereço do rastreador permanece em memória. Depois de reiniciar o app, cole o magnet original para continuar um torrent privado ou selecione a mesma fonte do complemento. O arquivo parcial é preservado.

### Compilação

A opção `portatil` compila esse caminho no próprio Windows:

```powershell
cargo test --manifest-path native/Cargo.toml --lib --features portatil
cargo build --manifest-path native/Cargo.toml --release --features portatil
py -3 native/test_mesa.py native/target/release/kai-native.exe
```

O último comando toca um vídeo no MPV embutido e no player suspenso. `KAI_LIBMPV` aponta para uma `libmpv-2.dll`.

## Pacotes

O instalador do Windows é um arquivo só. Ele instala para o usuário atual em `%LOCALAPPDATA%\Programs\DESGRACAFLIX`, e a desinstalação mantém biblioteca, preferências e vídeos. Precisa do NSIS 3.

```powershell
py -3 native/empacotar_windows.py native/target/release/kai-native.exe "$HOME\Downloads\Kai Native" DESGRACAFLIX-Setup.exe
```

O APK usa o JDK 17, o Android SDK 36 com Build Tools 36.0.0, o NDK, CMake, Ninja e Python com Pillow. No primeiro empacotamento, o script obtém o verificador de certificados do Android e a biblioteca Kotlin, confere o SHA-256 de ambos e os armazena em `$CARGO_HOME/desgracaflix-android`. Para cada arquitetura desejada, configure as ferramentas do NDK e compile em `native` com `cargo build --lib --release --locked --target <alvo>`. Use `aarch64-linux-android` para o Samsung S24 FE. O exemplo abaixo inclui também `x86_64-linux-android` para emuladores. Para gerar só ARM64, omita o argumento `x86_64=...`.

```powershell
py -3 native/empacotar_android.py DESGRACAFLIX.apk arm64-v8a=native/target/aarch64-linux-android/release/libkai_native.so x86_64=native/target/x86_64-linux-android/release/libkai_native.so
```

Para uma atualização, use a mesma chave da versão já instalada. Indique o caminho do cofre PKCS#12 em `DESGRACAFLIX_KEYSTORE` e o caminho do arquivo de senha em `DESGRACAFLIX_PASSWORD_FILE`. Mantenha ambos fora do projeto. Sem essas duas variáveis o script usa a chave de desenvolvimento do Android.

`vendor/i-slint-backend-android-activity` é uma cópia do pacote do Slint com o FemtoVG no lugar do Skia, marcada com "Local change" no código.

## Compilação e testes

No Windows com Rust MSVC e as ferramentas de compilação C++ e o Windows SDK instalados, execute na raiz deste repositório. Use uma pasta de destino nova. O instalador confere as somas SHA-256 dos componentes de mídia da instalação app 4.8.0 antes de copiá-los.

```powershell
$env:KAI_RUNTIME = "$HOME\Downloads\Stremio app Cinema"
cargo test --release --locked --manifest-path native/Cargo.toml -- --include-ignored
.\native\Install-Native.ps1 -Kai $env:KAI_RUNTIME -Destination "$HOME\Downloads\Kai Native"
```

O teste de integração gera um vídeo com o FFmpeg da pasta indicada, usa um par BitTorrent local isolado, pausa, retoma, compara os bytes e testa a decodificação no MPV. A opção de compilação `diagnostics` é reservada aos testes de interface.

Para testar no Android, instale o APK e informe o serial exato mostrado por `adb devices`. Com o ADB e o FFmpeg no PATH, execute na raiz do projeto.

```powershell
py -3 native/test_torrent_android.py SERIAL
```

O teste envia um magnet privado para o DESGRAÇAFLIX no aparelho indicado. Escolha **Baixar para assistir depois**. O teste compara o SHA-256 do resultado com o do vídeo sintético e remove os dois redirecionamentos temporários do ADB. Abra o vídeo em **Baixados** com a fonte já encerrada. Depois, use o botão ao lado do arquivo de teste para apagá-lo.

Para testar a barra Win32 a 100% e 150%, use o Python 3 no Windows após compilar. Os testes abrem o próprio processo e usam uma biblioteca temporária.

```powershell
py -3 native/test_frame.py native/target/release/kai-native.exe 1
py -3 native/test_frame.py native/target/release/kai-native.exe 1.5
```

Para testar o player, use o executável instalado com os arquivos auxiliares ao lado. A segunda execução usa uma cópia isolada com um par BitTorrent local e compara o vídeo baixado com o original. A variável `KAI_RUNTIME` deve apontar para a distribuição com FFmpeg.

```powershell
py -3 native/test_player.py "$HOME\Downloads\Kai Native\kai-native.exe" 1.5
py -3 native/test_player.py "$HOME\Downloads\Kai Native\kai-native.exe" 1 --torrent
```

Para testar a bandeja, a cópia única, a gaveta do player, o player suspenso e o lugar da janela:

```powershell
py -3 native/test_extras.py "$HOME\Downloads\Kai Native\kai-native.exe" 1
```

Para testar o aviso de falta de internet e a volta automática, com um proxy local no lugar da rede:

```powershell
py -3 native/test_offline.py "$HOME\Downloads\Kai Native\kai-native.exe"
```

Para medir a rolagem em 1440 × 900, execute `py -3 -B native/test_motion.py "$HOME\Downloads\Kai Native\kai-native.exe"`. O teste usa um perfil temporário, consulta o Cinemeta e mede intervalos entre quadros que mudaram a posição de rolagem, incluindo o tempo parado entre eles. Defina `KAI_HIGH_REFRESH=1` em monitores de alta frequência para verificar a média acima de 60 fps e o percentil 95 abaixo de 33,34 ms. A medida é da renderização do aplicativo e não da apresentação física no monitor.

Para testar a migração de addons e a instalação manual, use o mesmo executável com os arquivos auxiliares. O teste gera uma mídia e serve um addon temporário em loopback com um catálogo, um vídeo que exige cabeçalho e uma legenda.

```powershell
py -3 -B native/test_addons.py "$HOME\Downloads\Kai Native\kai-native.exe"
$env:KAI_MANIFEST_TEST = "1"
py -3 -B native/test_addons.py "$HOME\Downloads\Kai Native\kai-native.exe"
Remove-Item Env:KAI_MANIFEST_TEST
```

O teste Rust com `--include-ignored` também acessa os catálogos públicos e o diretório de addons. As verificações de armazenamento da conta usam dados sintéticos.

A fonte Barlow, a Etiqueta, versão estreita derivada dela, e a New Rocker, base do logotipo, usam a licença OFL incluída em `FONTS-LICENSE.txt`. O Stremio Core usa a licença MIT incluída em `STREMIO-CORE-LICENSE.md`. O código do cliente está sob GPLv3. Consulte `LICENSE.md`. Os componentes copiados da distribuição existente conservam as respectivas licenças.

Os mascotes do menu e do título são desenhados em 3D por `src/mascote.rs`, que escreve um SVG por quadro, sem imagens prontas. Uma linha separada (`src/quadros.rs`) pinta os quadros antes da hora, e a tela só os exibe. Eles se mexem ao passar o mouse, ao escolher a seção e de tempos em tempos na seção aberta e no título. O mesmo arquivo gera os SVGs animados de `brand/mascote`.

Os sons de `assets/sons` são as deixas do tema plastic da [ruido](https://github.com/AnaArsonist/ruido) 0.2.8, licença MIT incluída em `RUIDO-LICENSE.txt`, renderizadas em WAV por `brand/src/sons.mjs`. O misturador fica em `src/som.rs`. Com `KAI_SOUND_LOG` apontando para um arquivo, o app anota as deixas em vez de tocar.

As peças de `assets/locadora` foram geradas por imagem com fundo transparente e recortadas por `brand/src/pecas.py`. A fonte `Etiqueta-700.ttf` sai de `brand/src/etiqueta.py`. Os títulos usam a serifa Cambria do Windows e os números das fitas usam a Segoe Print. O arquivo `layout_locadora.py` repete as contas de `src/ui.rs` para os testes clicarem no lugar certo.
