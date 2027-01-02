#!/bin/bash
# Compila e monta o AppImage dentro de um contêiner Debian 12. Ainda não foi executado.
#
# uso, a partir da raiz do repositório (dentro do contêiner rust:1-bookworm):
#   bash native/empacotar_linux.sh ferramentas destino.AppImage
# ferramentas/ precisa ter:
#   runtime-x86_64   de github.com/AppImage/type2-runtime
#   node             o executável do Node para linux-x64, de nodejs.org
#   server.js        o motor do Kai 4.8.0, o mesmo que acompanha o Windows
# Instale antes: squashfs-tools patchelf libmpv2 fonts-crosextra-caladea libfontconfig-dev libxkbcommon-dev libasound2
# ALVO escolhe a pasta de compilação.
set -euo pipefail
NATIVO="$(cd "$(dirname "$0")" && pwd)"
FERRAMENTAS="$(realpath "$1")"; DESTINO="$(realpath -m "$2")"
ALVO="${ALVO:-$NATIVO/target/linux}"
VERSAO="$(sed -n 's/^version = "\(.*\)"/\1/p' "$NATIVO/Cargo.toml" | head -1)"
for f in runtime-x86_64 node server.js; do
  [ -s "$FERRAMENTAS/$f" ] || { echo "Falta $FERRAMENTAS/$f"; exit 1; }
done
# engine.cjs recusa qualquer outro server.js.
echo "fcc4c5e620effda04c9e1d29a76aa087ec86fd08a747cdcbdccc5bb8f0ec4818  $FERRAMENTAS/server.js" | sha256sum -c --quiet
for p in patchelf mksquashfs; do command -v "$p" >/dev/null || { echo "Instale patchelf e squashfs-tools"; exit 1; }; done
MPV="$(ldconfig -p | awk '/libmpv\.so\.2 .*x86-64/ {print $NF; exit}')"
[ -n "$MPV" ] || { echo "Instale libmpv2"; exit 1; }

cargo build --release --offline --locked --manifest-path "$NATIVO/Cargo.toml" --target-dir "$ALVO"

T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
D="$T/AppDir"; B="$D/usr/bin"; L="$D/usr/lib"
mkdir -p "$B" "$L" "$D/usr/share/fonts"
install -m755 "$ALVO/release/kai-native" "$B/"
install -m755 "$FERRAMENTAS/node" "$B/stremio-runtime"
install -m644 "$FERRAMENTAS/server.js" "$NATIVO/engine.cjs" "$NATIVO/player.lua" "$B/"
install -m644 "$NATIVO"/{README,STREMIO-CORE-LICENSE}.md "$NATIVO"/{FONTS,RUIDO}-LICENSE.txt "$NATIVO/../LICENSE.md" "$B/"

# A fonte dos títulos, com as medidas da Cambria do Windows.
find /usr/share/fonts -name 'Caladea-Bold.ttf' -exec install -m644 {} "$D/usr/share/fonts/" \;
[ -s "$D/usr/share/fonts/Caladea-Bold.ttf" ] || { echo "Instale fonts-crosextra-caladea"; exit 1; }
cp /usr/share/doc/fonts-crosextra-caladea/copyright "$D/usr/share/fonts/LICENCA"

# As bibliotecas do MPV vão junto. Ficam de fora as que precisam ser as do próprio computador:
# a libc, o driver de vídeo, o servidor gráfico e a saída de som.
FORA='^(ld-linux.*|lib(c|m|dl|rt|pthread|resolv|util|nsl|anl)|lib(GL|EGL|GLX|GLdispatch|OpenGL|GLESv2|drm|gbm|vulkan)|lib(X11|X11-xcb|xcb|xcb-dri[23])|libwayland-(client|egl|cursor)|lib(asound|jack|pipewire-0\.3)|libstdc\+\+|libgcc_s|lib(fontconfig|freetype|expat|z))\.so'
cp -L "$MPV" "$L/libmpv.so.2"
ldd "$MPV" | awk '$3 ~ /^\// {print $3}' | while read -r so; do
  [[ "$(basename "$so")" =~ $FORA ]] || cp -L "$so" "$L/"
done
# Cada uma procura as outras na própria pasta. Sem variável de ambiente, os programas que o aplicativo
# abre, como o navegador, continuam com as bibliotecas do sistema.
chmod 644 "$L"/*.so*
for so in "$L"/*.so*; do patchelf --force-rpath --set-rpath '$ORIGIN' "$so"; done
FALTA="$(ldd "$L/libmpv.so.2" | grep 'not found' || true)"
[ -z "$FALTA" ] || { echo "$FALTA"; exit 1; }

cat > "$D/AppRun" <<'FIM'
#!/bin/sh
# O Wayland não deixa um programa ficar por cima dos outros nem escolher o lugar da janela, e o player
# suspenso precisa dos dois. Pelo XWayland funciona. KAI_WAYLAND=1 usa o Wayland direto.
if [ -n "$DISPLAY" ] && [ -z "$KAI_WAYLAND" ]; then unset WAYLAND_DISPLAY WAYLAND_SOCKET; fi
# Onde cada distribuição guarda a decodificação de vídeo pela placa.
: "${LIBVA_DRIVERS_PATH:=/usr/lib/x86_64-linux-gnu/dri:/usr/lib64/dri:/usr/lib64/dri-nonfree:/usr/lib/dri}"
export LIBVA_DRIVERS_PATH
exec "$(dirname "$(readlink -f "$0")")/usr/bin/kai-native" "$@"
FIM
chmod 755 "$D/AppRun"
cat > "$D/desgracaflix.desktop" <<FIM
[Desktop Entry]
Type=Application
Name=DESGRAÇAFLIX
Exec=kai-native
Icon=desgracaflix
Categories=AudioVideo;Video;Player;
Terminal=false
X-AppImage-Version=$VERSAO
FIM
install -m644 "$NATIVO/assets/marca/icone.png" "$D/desgracaflix.png"
ln -s desgracaflix.png "$D/.DirIcon"

mksquashfs "$D" "$T/conteudo" -root-owned -noappend -comp zstd -quiet
mkdir -p "$(dirname "$DESTINO")"
cat "$FERRAMENTAS/runtime-x86_64" "$T/conteudo" > "$DESTINO"
chmod 755 "$DESTINO"
echo "$DESTINO $(stat -c %s "$DESTINO" | awk '{printf "%.1f MB", $1/1e6}')"
