# Marca do DESGRAÇAFLIX

O mascote é um balde de pipoca possuído: papelão listrado de vermelho e osso, aba preta, chifres, e o rosto recortado no papelão e aceso por dentro. A marca vive no escuro. A luz vem só do fogo, dos olhos e do filme.

## Peças

- `logo.svg` — letreiro com chifres, espinhos, raízes e a cedilha em forma de foice. Para a abertura e tamanhos acima de 40 px de altura. Preenchido em osso; na página, usa o degradê de brasa.
- `logo-curto.svg` — a mesma palavra sem os ornamentos longos. Para a barra do app e o cabeçalho.
- `png/adesivo.png` — o mascote em adesivo recortado. É a versão principal, para 80 px ou mais.
- `png/icone.png` e `png/icone-p.png` — a versão mínima, chapada e sem arranhões. Para o ícone do app e tamanhos menores que 80 px.
- `png/malha.jpg` — fumaça e brasa para fundos.
- `png/multidao.png` — faixa de capetas para telas vazias. O brilho tem transparência: use só sobre fundo escuro.
- `mascote/*.svg` — o balde em 3D e animado, um por seção (casa, claquete, TV, anime, coração, seta, fitas) e a marca com a pipoca pulando. Funcionam em `<img>`, sem script, e ficam parados quando o sistema pede menos movimento.
- `png/p-*.png` — estados do app. `png/rail-*.png` — a navegação antiga.
- `src/capeta.js` — o shader que desenha o mascote em 3D. Aceita brasa, cara, inclinação e olhar.
- `src/icone.png` — o desenho mínimo que gera os ícones.

## Cores

| Uso | Nome | Cor |
|---|---|---|
| Fundo | breu | `#0a0708` |
| Superfície | carvão | `#191112` |
| Superfície elevada | carvão claro | `#2b1f1c` |
| Texto | osso | `#efe4d0` |
| Texto de apoio | cinza | `#b3a596` |
| Ação principal, com texto preto | brasa | `#ff5a1a` |
| Foco e seleção | enxofre | `#d9ec2c` |

São oito brasas para o mascote: alma, febre, enxofre, cobre, sangue, heresia, peste e brasa.

## No app: Locadora 666

O app usa a mesma marca em outro cenário: uma locadora de VHS. As peças ficam em `native/assets/locadora`.

| Uso | Cor |
|---|---|
| Parede e estante | `#0c0e10` e `#060708` |
| Texto | `#efe4cf` |
| Escolhido e ação principal | `#f4d03f`, com texto `#16130d` |
| Progresso | `#57c7b6` |
| Visor do videocassete | `#ff2b34` |

A fita do menu sai da estante quando está escolhida. Papel rasgado só em títulos de seção. As peças não levam texto: o app escreve por cima.

## Letras

Grenze Gotisch 800 nos títulos da página. No app, os títulos usam Cambria e as etiquetas usam a Etiqueta, uma Barlow estreitada por `src/etiqueta.py`. Barlow 500, 700 e 800 no restante. As letras do logo partem da New Rocker e foram redesenhadas em curvas. As três famílias usam a licença OFL, com os textos em `src/`.

## Regras

- O balde tem sempre quinas e listras. As pipocas são brancas e poucas. Nada marrom, nada de massa redonda com gomos.
- Texto corrido usa sempre Barlow. A gótica fica para títulos curtos.
- Nada centralizado em cima do Ç. Qualquer enfeite ali parece outro acento.
- Cantos secos, de 2 a 6 px. Nada de pílulas.
- O logo aparece em osso ou no degradê de brasa, nunca em vermelho chapado.
- No menu o mascote se mexe ao passar o mouse e ao escolher a seção. O da seção aberta e o do título repetem de tempos em tempos. Tudo para quando o Windows pede menos movimento.

## Exportar de novo

`native/src/mascote.rs` é o desenho 3D que o app usa ao vivo. `src/mascote.rs` grava o mesmo desenho em `mascote/`: `rustc --edition 2024 -O brand/src/mascote.rs -o mascote.exe`, depois `./mascote.exe brand/mascote`. `src/logo.py` desenha os dois letreiros (Python com `fonttools` e `shapely`). `src/fumaca.py` gera o fundo. `src/forja.mjs` renderiza o mascote pelo Chrome com Playwright, e `src/compor.py <pasta>` monta os ícones e a multidão. `src/midia.py <pasta> <saída>` exporta as imagens da página. `src/fontes.py` ajusta os nomes das fontes para o Slint.
