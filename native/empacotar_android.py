"""Monta o APK com o SDK do Android, sem Gradle. O primeiro uso busca o AAR de TLS e a biblioteca Kotlin.

uso: py -3 empacotar_android.py destino.apk x86_64=caminho/libkai_native.so arm64-v8a=caminho/libkai_native.so
"""
import hashlib, os, shutil, subprocess, sys, tempfile, urllib.request, zipfile
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

AQUI = Path(__file__).resolve().parent
SDK = Path(os.environ.get("ANDROID_HOME") or Path(os.environ["LOCALAPPDATA"]) / "Android/Sdk")
TOOLS = SDK / "build-tools/36.0.0"
JAR = SDK / "platforms/android-36/android.jar"
JAVA = Path(os.environ.get("JAVA_HOME") or "C:/Program Files/Java/jdk-17") / "bin"
VERSAO = next(l.split('"')[1] for l in (AQUI / "Cargo.toml").read_text("utf8").splitlines() if l.startswith("version"))
CODIGO = sum(int(n) * k for n, k in zip(VERSAO.split("."), (10000, 100, 1)))

MANIFESTO = f"""<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="app.desgracaflix"
    android:versionCode="{CODIGO}" android:versionName="{VERSAO}">
    <uses-sdk android:minSdkVersion="26" android:targetSdkVersion="35"/>
    <uses-permission android:name="android.permission.INTERNET"/>
    <uses-permission android:name="android.permission.POST_NOTIFICATIONS"/>
    <uses-permission android:name="android.permission.FOREGROUND_SERVICE"/>
    <uses-permission android:name="android.permission.FOREGROUND_SERVICE_DATA_SYNC"/>
    <uses-permission android:name="android.permission.VIBRATE"/>
    <uses-permission android:name="android.permission.WAKE_LOCK"/>
    <uses-permission android:name="android.permission.ACCESS_NETWORK_STATE"/>
    <uses-permission android:name="android.permission.USE_BIOMETRIC"/>
    <queries>
        <intent><action android:name="android.speech.action.RECOGNIZE_SPEECH"/></intent>
        <intent><action android:name="android.intent.action.TTS_SERVICE"/></intent>
    </queries>
    <uses-feature android:name="android.hardware.sensor.accelerometer" android:required="false"/>
    <uses-feature android:name="android.hardware.sensor.proximity" android:required="false"/>
    <uses-feature android:name="android.software.leanback" android:required="false"/>
    <uses-feature android:glEsVersion="0x00020000" android:required="true"/>
    <uses-feature android:name="android.hardware.touchscreen" android:required="false"/>
    <application android:label="DESGRAÇAFLIX" android:icon="@mipmap/icone" android:banner="@drawable/faixa" android:hasCode="true"
        android:theme="@style/Tema" android:allowBackup="false" android:usesCleartextTraffic="true"
        android:extractNativeLibs="false" android:resizeableActivity="true">
        <activity android:name=".Inicio" android:exported="true" android:launchMode="singleTop"
            android:windowSoftInputMode="adjustResize"
            android:configChanges="orientation|screenSize|smallestScreenSize|screenLayout|keyboard|keyboardHidden|navigation|uiMode|density|fontScale|locale|layoutDirection">
            <meta-data android:name="android.app.lib_name" android:value="kai_native"/>
            <intent-filter>
                <action android:name="android.intent.action.MAIN"/>
                <category android:name="android.intent.category.LAUNCHER"/>
                <category android:name="android.intent.category.LEANBACK_LAUNCHER"/>
            </intent-filter>
        </activity>
        <activity android:name=".Porta" android:exported="true" android:theme="@android:style/Theme.NoDisplay"
            android:excludeFromRecents="true" android:taskAffinity="">
            <intent-filter>
                <action android:name="android.intent.action.VIEW"/>
                <category android:name="android.intent.category.DEFAULT"/>
                <category android:name="android.intent.category.BROWSABLE"/>
                <data android:scheme="stremio"/>
                <data android:scheme="magnet"/>
            </intent-filter>
            <intent-filter>
                <action android:name="android.intent.action.SEND"/>
                <category android:name="android.intent.category.DEFAULT"/>
                <data android:mimeType="text/plain"/>
            </intent-filter>
        </activity>
        <activity android:name=".Tranca" android:exported="false" android:excludeFromRecents="true"
            android:configChanges="orientation|screenSize|smallestScreenSize|screenLayout|keyboard|keyboardHidden|uiMode|density|fontScale"/>
        <receiver android:name=".Ordens" android:exported="false"/>
        <receiver android:name=".Estante" android:exported="false" android:label="Continuar assistindo">
            <intent-filter><action android:name="android.appwidget.action.APPWIDGET_UPDATE"/></intent-filter>
            <meta-data android:name="android.appwidget.provider" android:resource="@xml/estante"/>
        </receiver>
        <service android:name=".Bloco" android:exported="true" android:icon="@drawable/seta" android:label="Downloads"
            android:permission="android.permission.BIND_QUICK_SETTINGS_TILE">
            <intent-filter><action android:name="android.service.quicksettings.action.QS_TILE"/></intent-filter>
        </service>
        <service android:name=".Baixando" android:exported="false" android:foregroundServiceType="dataSync"/>
        <activity android:name=".Tela" android:exported="false" android:process=":filme"
            android:supportsPictureInPicture="true" android:theme="@style/Filme"
            android:screenOrientation="sensorLandscape"
            android:configChanges="orientation|screenSize|smallestScreenSize|screenLayout|keyboard|keyboardHidden|navigation|uiMode|density|fontScale"/>
    </application>
</manifest>
"""
TEMAS = """<?xml version="1.0" encoding="utf-8"?>
<resources>
    <color name="fundo">#0c0e10</color>
    <style name="Tema" parent="@android:style/Theme.DeviceDefault.NoActionBar">
        <item name="android:windowBackground">@color/fundo</item>
        <item name="android:statusBarColor">@android:color/transparent</item>
        <item name="android:navigationBarColor">@color/fundo</item>
    </style>
    <style name="Filme" parent="@android:style/Theme.DeviceDefault.NoActionBar.Fullscreen">
        <item name="android:windowBackground">@android:color/black</item>
        <item name="android:windowLayoutInDisplayCutoutMode">shortEdges</item>
    </style>
</resources>
"""
ICONE = """<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/fundo"/>
    <foreground android:drawable="@mipmap/icone_frente"/>
</adaptive-icon>
"""

# Desenhos de uma cor só, para avisos, atalhos e o painel rápido.
DESENHOS = {
    "balde": "M4,7.5 L20,7.5 L20,10 L18.9,10 L17,22 L7,22 L5.1,10 L4,10 Z M5,6.5 C2.2,4.8 2.6,2.2 4.2,1 C4,3 5.2,4.4 7.4,5 L7.4,6.5 Z "
             "M19,6.5 C21.8,4.8 21.4,2.2 19.8,1 C20,3 18.8,4.4 16.6,5 L16.6,6.5 Z M8.6,12 L11.2,14 L8.9,14.2 Z M15.4,12 L12.8,14 L15.1,14.2 Z "
             "M8.6,16 L9.8,17.4 L11,16 L12,17.4 L13,16 L14.2,17.4 L15.4,16 L14.9,18.6 L14,17.9 L13,19 L12,17.9 L11,19 L10,17.9 L9.1,18.6 Z",
    "seta": "M10,3 L14,3 L14,11 L18,11 L12,17.5 L6,11 L10,11 Z M4,19 L20,19 L20,21.5 L4,21.5 Z",
    "salvo": "M6,3 L18,3 L18,21 L12,16.5 L6,21 Z",
    "microfone": "M12,2.5 C13.7,2.5 15,3.8 15,5.5 L15,11 C15,12.7 13.7,14 12,14 C10.3,14 9,12.7 9,11 L9,5.5 C9,3.8 10.3,2.5 12,2.5 Z "
                 "M5.5,11 L7.5,11 C7.5,13.5 9.5,15.5 12,15.5 C14.5,15.5 16.5,13.5 16.5,11 L18.5,11 C18.5,14.2 16.1,16.9 13,17.4 L13,21 L11,21 L11,17.4 C7.9,16.9 5.5,14.2 5.5,11 Z",
}
WIDGET = """<?xml version="1.0" encoding="utf-8"?>
<LinearLayout xmlns:android="http://schemas.android.com/apk/res/android" android:id="@+id/fundo"
    android:layout_width="match_parent" android:layout_height="match_parent" android:orientation="horizontal"
    android:gravity="center_vertical" android:padding="10dp" android:background="@drawable/papel">
    <ImageView android:id="@+id/capa" android:layout_width="54dp" android:layout_height="match_parent"
        android:scaleType="centerCrop" android:contentDescription="Capa" android:src="@drawable/balde"/>
    <LinearLayout android:layout_width="0dp" android:layout_height="wrap_content" android:layout_weight="1"
        android:orientation="vertical" android:paddingStart="12dp" android:paddingEnd="6dp">
        <TextView android:layout_width="match_parent" android:layout_height="wrap_content" android:text="CONTINUAR"
            android:textColor="#f4d03f" android:textSize="11sp" android:textStyle="bold" android:maxLines="1"/>
        <TextView android:id="@+id/nome" android:layout_width="match_parent" android:layout_height="wrap_content"
            android:textColor="#efe4cf" android:textSize="16sp" android:textStyle="bold" android:maxLines="1" android:ellipsize="end"
            android:text="Nada pela metade"/>
        <TextView android:id="@+id/resto" android:layout_width="match_parent" android:layout_height="wrap_content"
            android:textColor="#a89f90" android:textSize="13sp" android:maxLines="1" android:ellipsize="end"
            android:text="Toque para escolher um filme"/>
        <ProgressBar android:id="@+id/parte" style="@android:style/Widget.ProgressBar.Horizontal" android:visibility="gone"
            android:layout_width="match_parent" android:layout_height="4dp" android:layout_marginTop="6dp"
            android:progressTint="#57c7b6" android:progressBackgroundTint="#55ffffff"/>
    </LinearLayout>
</LinearLayout>
"""
WIDGET_INFO = """<?xml version="1.0" encoding="utf-8"?>
<appwidget-provider xmlns:android="http://schemas.android.com/apk/res/android" android:minWidth="180dp" android:minHeight="60dp"
    android:targetCellWidth="4" android:targetCellHeight="1" android:minResizeWidth="150dp" android:minResizeHeight="50dp"
    android:resizeMode="horizontal|vertical" android:widgetCategory="home_screen" android:updatePeriodMillis="0"
    android:initialLayout="@layout/estante" android:previewLayout="@layout/estante"/>
"""
PAPEL = """<?xml version="1.0" encoding="utf-8"?>
<shape xmlns:android="http://schemas.android.com/apk/res/android">
    <solid android:color="#f2121516"/><stroke android:width="1dp" android:color="#6d6353"/><corners android:radius="18dp"/>
</shape>
"""


def roda(*args):
    args = [str(a) for a in args]
    # Os .bat do SDK só abrem pelo interpretador do Windows.
    if args[0].endswith(".bat"):
        args = ["cmd", "/c", *args]
    r = subprocess.run(args, capture_output=True, text=True, encoding="utf8", errors="replace", stdin=subprocess.DEVNULL,
                       env={**os.environ, "JAVA_HOME": str(JAVA.parent)})
    if r.returncode:
        sys.exit(f"{Path(args[0]).name} falhou:\n{r.stdout}{r.stderr}")


def recursos(pasta):
    (pasta / "values").mkdir(parents=True)
    (pasta / "values/temas.xml").write_text(TEMAS.replace(
        '        <item name="android:windowLayoutInDisplayCutoutMode">shortEdges</item>\n', ""), "utf8")
    (pasta / "values-v27").mkdir()
    (pasta / "values-v27/temas.xml").write_text("\n".join(
        ['<?xml version="1.0" encoding="utf-8"?>', "<resources>"]
        + TEMAS[TEMAS.index('    <style name="Filme"'):].splitlines()), "utf8")
    for nome, texto in {**{f"drawable/{n}": '<?xml version="1.0" encoding="utf-8"?>\n<vector xmlns:android="http://schemas.android.com/apk/res/android" '
                           'android:width="24dp" android:height="24dp" android:viewportWidth="24" android:viewportHeight="24">'
                           f'<path android:fillColor="#fff4d03f" android:fillType="evenOdd" android:pathData="{d}"/></vector>\n'
                           for n, d in DESENHOS.items()},
                        "drawable/papel": PAPEL, "layout/estante": WIDGET, "xml/estante": WIDGET_INFO}.items():
        (pasta / nome).parent.mkdir(exist_ok=True)
        (pasta / f"{nome}.xml").write_text(texto, "utf8")
    (pasta / "mipmap-anydpi-v26").mkdir()
    (pasta / "mipmap-anydpi-v26/icone.xml").write_text(ICONE, "utf8")
    arte = Image.open(AQUI / "assets/marca/icone.png").convert("RGBA")
    for nome, k in (("mdpi", 1), ("hdpi", 1.5), ("xhdpi", 2), ("xxhdpi", 3), ("xxxhdpi", 4)):
        d = pasta / f"mipmap-{nome}"
        d.mkdir()
        arte.resize((round(48 * k),) * 2, Image.LANCZOS).save(d / "icone.png")
        # No ícone adaptável só o miolo de 72 dos 108 pontos é garantido.
        folha = Image.new("RGBA", (round(108 * k),) * 2)
        lado = round(72 * k)
        folha.paste(arte.resize((lado, lado), Image.LANCZOS), ((folha.width - lado) // 2,) * 2)
        folha.save(d / "icone_frente.png")


    (pasta / "drawable-xhdpi").mkdir()
    faixa = Image.new("RGB", (640, 360), "#0c0e10")
    marca = arte.resize((210, 210), Image.LANCZOS)
    faixa.paste(marca, (215, 30), marca)
    letra = ImageFont.truetype(str(AQUI / "assets/fonts/Barlow-800.ttf"), 58)
    ImageDraw.Draw(faixa).text((320, 295), "DESGRAÇAFLIX", "#f4d03f", font=letra, anchor="mm")
    faixa.save(pasta / "drawable-xhdpi/faixa.png")


def componente(url, sha256):
    """Usa o cache só se a cópia tiver o mesmo hash do artefato publicado."""
    cache = Path(os.environ.get("CARGO_HOME") or Path.home() / ".cargo") / "desgracaflix-android"
    cache.mkdir(parents=True, exist_ok=True)
    path = cache / url.rsplit("/", 1)[1]
    if path.is_file() and hashlib.sha256(path.read_bytes()).hexdigest() == sha256:
        return path
    with urllib.request.urlopen(url, timeout=45) as response:
        data = response.read(6_000_000)
    if hashlib.sha256(data).hexdigest() != sha256:
        sys.exit(f"SHA-256 diferente do esperado para {path.name}.")
    path.write_bytes(data)
    return path


def tls(t):
    # A versão da parte Java acompanha rustls-platform-verifier-android no Cargo.lock.
    lock = (AQUI / "Cargo.lock").read_text("utf8")
    if 'name = "rustls-platform-verifier-android"\nversion = "0.2.0"' not in lock:
        sys.exit("Atualize o AAR do verificador TLS para a versão do Cargo.lock.")
    aar = componente(
        "https://raw.githubusercontent.com/rustls/rustls-platform-verifier/maven-archive/"
        "android-release-support/maven/org/rustls/rustls-platform-verifier/0.2.0/rustls-platform-verifier-0.2.0.aar",
        "aa021794230fbc2f0be355999e2cf67398dd563de066a2e17001ffbd0b69101b")
    with zipfile.ZipFile(aar) as z:
        (t / "verifier.jar").write_bytes(z.read("classes.jar"))
    kotlin = componente(
        "https://repo.maven.apache.org/maven2/org/jetbrains/kotlin/kotlin-stdlib/2.3.20/kotlin-stdlib-2.3.20.jar",
        "0ae12504a5040ebaf37703908483420d1a5624dd1d93f357665f8c77c848a01e")
    return t / "verifier.jar", kotlin


def assinar(apk):
    # Para distribuir, passe só os caminhos. A senha nunca entra na linha de comando.
    chave = os.environ.get("DESGRACAFLIX_KEYSTORE")
    senha = os.environ.get("DESGRACAFLIX_PASSWORD_FILE")
    if bool(chave) != bool(senha):
        sys.exit("Informe a chave e o arquivo de senha juntos.")
    if chave:
        # O PKCS#12 usa a mesma senha para a chave e o cofre.
        args = ["--ks", chave, "--ks-pass", f"file:{senha}"]
    else:
        args = ["--ks", Path.home() / ".android/debug.keystore", "--ks-pass", "pass:android",
                "--ks-key-alias", "androiddebugkey", "--key-pass", "pass:android"]
    roda(TOOLS / "apksigner.bat", "sign", *args, apk)
    roda(TOOLS / "apksigner.bat", "verify", "--min-sdk-version", "26", apk)


def main():
    destino = Path(sys.argv[1]).resolve()
    libs = dict(a.split("=", 1) for a in sys.argv[2:])
    with tempfile.TemporaryDirectory() as t:
        t = Path(t)
        recursos(t / "res")
        (t / "AndroidManifest.xml").write_text(MANIFESTO, "utf8")
        roda(TOOLS / "aapt2.exe", "compile", "--dir", t / "res", "-o", t / "res.zip")
        roda(TOOLS / "aapt2.exe", "link", "-o", t / "base.apk", "-I", JAR, "--manifest", t / "AndroidManifest.xml", t / "res.zip")
        fontes = sorted((AQUI / "java").rglob("*.java"))
        roda(JAVA / "javac.exe", "-encoding", "UTF-8", "-source", "8", "-target", "8", "-nowarn", "-classpath", JAR, "-d", t / "cls", *fontes)
        roda(TOOLS / "d8.bat", "--release", "--min-api", "26", "--lib", JAR, "--output", t,
             *tls(t), *sorted((t / "cls").rglob("*.class")))
        with zipfile.ZipFile(t / "base.apk", "a") as z:
            for dex in sorted(t.glob("classes*.dex")):
                z.write(dex, dex.name, zipfile.ZIP_DEFLATED)
            for abi, lib in libs.items():
                # Sem compressão o sistema usa a biblioteca direto do APK.
                z.write(lib, f"lib/{abi}/libkai_native.so", zipfile.ZIP_STORED)
            for f in ("LICENSE.md", "FONTS-LICENSE.txt", "RUIDO-LICENSE.txt", "STREMIO-CORE-LICENSE.md", "TORRENT-LICENSE.txt"):
                for base in (AQUI, AQUI.parent):
                    if (base / f).is_file():
                        z.write(base / f, f"assets/{f}", zipfile.ZIP_DEFLATED)
                        break
        roda(TOOLS / "zipalign.exe", "-f", "-P", "16", "4", t / "base.apk", t / "pronto.apk")
        assinar(t / "pronto.apk")
        destino.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(t / "pronto.apk", destino)
    print(destino, round(destino.stat().st_size / 1e6, 1), "MB")


main()
