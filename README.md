# Stremio Kai Cinema

Fork para Windows do [Stremio Kai de allecsc](https://github.com/allecsc/Stremio-Kai), baseado na distribuição portátil 4.8.0. Inclui uma tela inicial com navegação fixa, destaque de filmes e séries e a fileira **Continuar assistindo** logo abaixo. Sem histórico, o Kai mostra os catálogos disponíveis.

## DESGRAÇAFLIX

Este repositório também guarda o **DESGRAÇAFLIX**, um app próprio para Windows e Android escrito em Rust, com página em [desgraçaflix.com](https://xn--desgraaflix-r9a.com/). Ele é independente do Stremio Kai Cinema descrito abaixo.

- [`native/`](native/README.md): código do app, testes e instruções para compilar
- [`brand/`](brand/README.md): marca, mascotes e sons
- `site/`: página de lançamento, sem os instaladores

Cada versão publicada tem uma tag, como `desgracaflix-0.9.2`. O código do app usa a licença GPLv3, e os componentes de terceiros conservam as próprias licenças.

## Instalar em uma pasta separada

1. Baixe o [pacote portátil original 4.8.0](https://github.com/allecsc/Stremio-Kai/releases/download/v4.8.0/Stremio-Kai_v4.8.0.7z). Mantenha o arquivo compactado.
2. Baixe o código deste fork e extraia o ZIP. Instale o [7-Zip](https://www.7-zip.org/) se necessário.
3. No PowerShell aberto na pasta do código, execute o comando abaixo.

```powershell
.\Install-Cinema.ps1 -Archive "$HOME\Downloads\Stremio-Kai_v4.8.0.7z"
```

O instalador confere o SHA-256 do pacote, aplica as modificações e cria `Downloads\Stremio Kai Cinema`. Se a pasta existir, escolha outro caminho com `-Destination`. Para indicar outro local do 7-Zip, use `-SevenZip` com o caminho completo até `7z.exe`.

Abra **stremio.exe** na nova pasta. A instalação tem perfil próprio. Na primeira abertura, ative **Stremio em português do Brasil** se quiser mudar o idioma da interface. **Explorar agora** abre o catálogo. **Personalizar** dá acesso a imagem, reprodução e fontes de metadados. Os catálogos, o login e a reprodução por streaming dependem do Stremio e dos complementos configurados.

## Guardar um vídeo para assistir depois

1. Inicie no player interno um vídeo que você tenha permissão para baixar, usando um torrent do servidor local do Kai.
2. Clique em **Baixar** ou pressione **Ctrl+D**. Você pode pausar a reprodução e minimizar o Kai. Mantenha o aplicativo aberto até aparecer **Salvo**.
3. Para interromper o download, clique no percentual ou pressione **Ctrl+D**. Reabra o mesmo vídeo e escolha **Retomar** ou **Baixar** para aproveitar a parte já salva.
4. Para assistir, use o ícone **Assistir offline** ao lado da busca. Mesmo sem internet e com o Kai fechado, abra **Assistir offline.cmd** na pasta do aplicativo. Em **Downloads**, busque pelo título e pressione Enter ou clique duas vezes no vídeo para reproduzi-lo no MPV incluído. **Escolher outro vídeo** abre o seletor de arquivos. Se a janela de downloads não estiver disponível, o Kai tenta abrir o seletor do Windows diretamente.

Os arquivos ficam em `%USERPROFILE%\Videos\Stremio Kai`. Um arquivo com final `.part` está incompleto. Excluir o arquivo parcial descarta o progresso. Há um download ativo por vez. O arquivo salvo contém as faixas internas do vídeo. Legendas externas, histórico e progresso da sessão online não acompanham o arquivo.

O recurso depende do servidor de torrents local na porta 11470. Links diretos, servidores remotos e transmissões transcodificadas ficam de fora. O player offline abre diretamente o arquivo com o MPV e dispensa o servidor.

## Navegar

Use ← e → para passar entre ações e capas. A partir da aba inicial, ↓ leva ao destaque e outro ↓ leva à primeira capa. Digite para iniciar uma busca. Os controles do destaque permitem pausar a rotação. A preferência do sistema por movimento reduzido também desativa a rotação automática.

## Validar as alterações

Os [testes de interface](tests/ui/README.md) usam Edge, Python e Playwright. Os testes do download usam dados sintéticos, sem conta e sem pares externos.

```powershell
python -B -m unittest discover -s tests
python -B tests/ui/run.py --css-order both --size 390x844 800x600 1280x720 1440x900 2000x1200
python -B tests/ui/catalog.py
python -B tests/ui/popup.py
python -B tests/ui/welcome.py
python -B tests/ui/settings.py
python -B tests/ui/metadata.py
python -B tests/ui/gamepad.py
python -B tests/ui/resize.py
node --test tests/rate-limiter.cjs tests/catalog-art.cjs
powershell.exe -STA -NoProfile -NonInteractive -File tests/windows_library.ps1
```

O teste com MPV e o Python da distribuição requer a porta local 11470 livre. O teste cria um vídeo com o FFmpeg incluído, pausa o download, verifica o intervalo de retomada, compara todos os bytes e decodifica o arquivo após desligar o servidor temporário.

```powershell
python -B tests/windows_playback.py "$HOME\Downloads\Stremio Kai Cinema"
python -B tests/windows_playback.py "$HOME\Downloads\Stremio Kai Cinema" --private-peer
```

O primeiro comando simula o servidor HTTP e verifica a troca de episódio e de rastreadores. O segundo usa o motor BitTorrent do pacote 4.8.0 e um único par em `127.0.0.1`. Ele confere o hash de `server.js`, carrega os módulos de torrent em memória e desativa a descoberta de pares. Os dois testes usam perfis temporários. A integração visual com o WebView e a reprodução a partir de um complemento externo ficam fora desses testes.

## Créditos e licença

Consulte a [documentação original da base](https://github.com/allecsc/Stremio-Kai/blob/a5a2a37e818fb5e9406caf65af374fa7fe7700af/README.md) e a [licença GPLv3](LICENSE.md). Os lançamentos de allecsc são da distribuição original. Uma atualização feita diretamente com o pacote original pode substituir a interface e os recursos deste fork.
