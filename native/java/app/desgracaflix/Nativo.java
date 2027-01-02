package app.desgracaflix;

import android.app.Activity;
import android.app.KeyguardManager;
import android.app.StatusBarManager;
import android.appwidget.AppWidgetManager;
import android.content.ComponentName;
import android.content.ContentResolver;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.ShortcutInfo;
import android.content.pm.ShortcutManager;
import android.graphics.drawable.Icon;
import android.net.ConnectivityManager;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.os.PowerManager;
import android.provider.MediaStore;
import android.speech.RecognizerIntent;
import android.view.WindowManager;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONException;
import org.json.JSONObject;

/** O que o aparelho oferece ao catálogo. O Rust pede por nome (`pedir`) e ouve por nome (`Inicio.conta`). */
final class Nativo implements Movimento.Ear {
    private static final int VOICE = 40, KEEP = 41, PICK = 42;
    private final Activity screen;
    private final Movimento motion;
    private final SharedPreferences saved;
    private volatile int haptics;
    private boolean shake, tilt, seen;
    private File keeping;

    Nativo(Activity screen) {
        this.screen = screen;
        motion = new Movimento(screen, this);
        saved = prefs(screen);
        ConnectivityManager net = screen.getSystemService(ConnectivityManager.class);
        try {
            net.registerDefaultNetworkCallback(watch);
        } catch (RuntimeException e) {
            // Sem aviso de rede o aplicativo segue como antes.
        }
    }

    static SharedPreferences prefs(Context c) {
        return c.getSharedPreferences("nativo", Context.MODE_PRIVATE);
    }

    /** Fica registrado enquanto o processo existir, junto com os downloads. */
    private static final class Watch extends ConnectivityManager.NetworkCallback {
        private String last = "";

        private void say(String now) {
            if (!now.equals(last)) {
                last = now;
                Inicio.conta("rede", now);
            }
        }

        @Override
        public void onCapabilitiesChanged(Network n, NetworkCapabilities c) {
            say(c.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) ? "livre" : "medida");
        }

        @Override
        public void onLost(Network n) {
            say("nenhuma");
        }
    }

    private final Watch watch = new Watch();

    void close() {
        motion.stop();
        try {
            screen.getSystemService(ConnectivityManager.class).unregisterNetworkCallback(watch);
        } catch (RuntimeException e) {
            // Nunca chegou a registrar.
        }
    }

    void resume() {
        seen = true;
        sense();
        Inicio.conta("economia", power());
    }

    void pause() {
        seen = false;
        motion.stop();
    }

    private void sense() {
        screen.runOnUiThread(() -> motion.listen(seen && shake, seen && tilt, false, false));
    }

    private String power() {
        // Quem desligou as animações do aparelho também não quer as daqui.
        return screen.getSystemService(PowerManager.class).isPowerSaveMode()
                || !android.animation.ValueAnimator.areAnimatorsEnabled() ? "sim" : "nao";
    }

    @Override
    public void shaken() {
        Inicio.conta("sacudiu", "");
    }

    @Override
    public void tilted(float x, float y) {
        Inicio.inclinou(x, y);
    }

    /** Vem da linha do Rust. Nada aqui pode esperar pela pessoa. */
    String ask(String what, String arg) {
        try {
            switch (what) {
                case "vibrar":
                    Tato.play(screen, arg, haptics);
                    return "";
                case "configurar":
                    setup(new JSONObject(arg));
                    return "";
                case "tem":
                    return has(arg) ? "sim" : "";
                case "rede":
                    return net();
                case "voz":
                    return launch(new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
                            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_WEB_SEARCH)
                            .putExtra(RecognizerIntent.EXTRA_LANGUAGE, "pt-BR")
                            .putExtra(RecognizerIntent.EXTRA_PROMPT, "O que você quer ver?"), VOICE);
                case "compartilhar":
                    return launch(Intent.createChooser(new Intent(Intent.ACTION_SEND).setType("text/plain")
                            .putExtra(Intent.EXTRA_TEXT, arg), "Indicar para alguém")
                            .putExtra(Intent.EXTRA_EXCLUDE_COMPONENTS,
                                    new ComponentName[] {new ComponentName(screen, Porta.class)}), 0);
                case "galeria":
                    new Thread(() -> gallery(new File(arg))).start();
                    return "sim";
                case "guardar":
                    keeping = new File(arg);
                    return launch(new Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                            .setType("application/json").putExtra(Intent.EXTRA_TITLE, keeping.getName()), KEEP);
                case "escolher":
                    return launch(new Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE)
                            .setType(arg), PICK);
                case "widget":
                    AppWidgetManager.getInstance(screen).requestPinAppWidget(new ComponentName(screen, Estante.class), null, null);
                    return "sim";
                case "bloco":
                    if (Build.VERSION.SDK_INT >= 33) {
                        screen.runOnUiThread(() -> screen.getSystemService(StatusBarManager.class).requestAddTileService(
                                new ComponentName(screen, Bloco.class), "Downloads", Icon.createWithResource(screen, R("seta")),
                                screen.getMainExecutor(), said -> {
                                    if (said == 1 || said == 2) {
                                        Inicio.conta("bloco", String.valueOf(said));
                                    }
                                }));
                    }
                    return "sim";
                case "continuar":
                    shelf(arg);
                    return "";
                default:
                    return "";
            }
        } catch (JSONException | RuntimeException e) {
            return "";
        }
    }

    private boolean has(String what) {
        switch (what) {
            case "vibrar":
                return Tato.has(screen);
            case "movimento":
                return motion.exists();
            case "voz":
                return new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).resolveActivity(screen.getPackageManager()) != null;
            case "trava":
                return screen.getSystemService(KeyguardManager.class).isDeviceSecure();
            case "widget":
                return AppWidgetManager.getInstance(screen) != null
                        && AppWidgetManager.getInstance(screen).isRequestPinAppWidgetSupported();
            case "bloco":
                return Build.VERSION.SDK_INT >= 33;
            case "galeria":
                return Build.VERSION.SDK_INT >= 29;
            default:
                return false;
        }
    }

    private String net() {
        ConnectivityManager all = screen.getSystemService(ConnectivityManager.class);
        NetworkCapabilities c = all.getNetworkCapabilities(all.getActiveNetwork());
        return c == null ? "nenhuma" : c.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) ? "livre" : "medida";
    }

    private String launch(Intent i, int code) {
        screen.runOnUiThread(() -> {
            try {
                if (code == 0) {
                    screen.startActivity(i);
                } else {
                    Inicio.fora = true;
                    screen.startActivityForResult(i, code);
                }
            } catch (RuntimeException e) {
                answer(code, null);
            }
        });
        return "sim";
    }

    private void setup(JSONObject in) {
        haptics = in.optInt("haptics");
        shake = in.optBoolean("shake");
        tilt = in.optBoolean("tilt");
        boolean lock = in.optBoolean("lock");
        if (lock && !saved.getBoolean("trava", false)) {
            // Quem acabou de ligar a trava já está do lado de dentro.
            Inicio.open = true;
        }
        saved.edit().putBoolean("trava", lock).apply();
        sense();
        screen.runOnUiThread(() -> hide(screen, lock));
    }

    /** Com a trava ligada, a lista de aplicativos recentes não mostra o que estava na tela. */
    static void hide(Activity screen, boolean yes) {
        if (Build.VERSION.SDK_INT >= 33) {
            screen.setRecentsScreenshotEnabled(!yes);
        } else if (yes) {
            screen.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        } else {
            screen.getWindow().clearFlags(WindowManager.LayoutParams.FLAG_SECURE);
        }
    }

    /** Resposta das telas do sistema. Falso quando o código não é nosso. */
    boolean answer(int code, Intent data) {
        Uri at = data == null ? null : data.getData();
        if (code == VOICE) {
            List<String> heard = data == null ? null : data.getStringArrayListExtra(RecognizerIntent.EXTRA_RESULTS);
            if (heard != null && !heard.isEmpty()) {
                Inicio.conta("voz", heard.get(0));
            }
        } else if (code == KEEP) {
            File from = keeping;
            keeping = null;
            new Thread(() -> {
                String said = "";
                if (at != null && from != null) {
                    try (InputStream in = new FileInputStream(from);
                            OutputStream out = screen.getContentResolver().openOutputStream(at)) {
                        copy(in, out);
                        said = "sim";
                    } catch (IOException | RuntimeException e) {
                        said = "nao";
                    }
                }
                if (from != null) {
                    from.delete();
                }
                Inicio.conta("guardou", said);
            }).start();
        } else if (code == PICK) {
            new Thread(() -> {
                String said = "";
                File to = new File(screen.getCacheDir(), "escolhido.json");
                if (at != null) {
                    try (InputStream in = screen.getContentResolver().openInputStream(at);
                            OutputStream out = new FileOutputStream(to)) {
                        copy(in, out);
                        said = to.getPath();
                    } catch (IOException | RuntimeException e) {
                        to.delete();
                    }
                }
                Inicio.conta("escolheu", said);
            }).start();
        } else {
            return false;
        }
        return true;
    }

    static void copy(InputStream in, OutputStream out) throws IOException {
        if (in == null || out == null) {
            throw new IOException();
        }
        byte[] part = new byte[1 << 17];
        for (int n; (n = in.read(part)) > 0;) {
            out.write(part, 0, n);
        }
    }

    /** Cópia na galeria do aparelho. Ela fica mesmo que o aplicativo saia. */
    private void gallery(File video) {
        String said = "nao";
        if (Build.VERSION.SDK_INT >= 29) {
            ContentResolver all = screen.getContentResolver();
            ContentValues v = new ContentValues();
            String name = video.getName();
            v.put(MediaStore.MediaColumns.DISPLAY_NAME, name);
            v.put(MediaStore.MediaColumns.MIME_TYPE, name.endsWith(".mkv") ? "video/x-matroska"
                    : name.endsWith(".webm") ? "video/webm" : "video/mp4");
            v.put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_MOVIES + "/DESGRACAFLIX");
            v.put(MediaStore.MediaColumns.IS_PENDING, 1);
            Uri at = null;
            try {
                at = all.insert(MediaStore.Video.Media.EXTERNAL_CONTENT_URI, v);
                try (InputStream in = new FileInputStream(video); OutputStream out = all.openOutputStream(at)) {
                    copy(in, out);
                }
                v.clear();
                v.put(MediaStore.MediaColumns.IS_PENDING, 0);
                all.update(at, v, null, null);
                said = "sim";
            } catch (IOException | RuntimeException e) {
                if (at != null) {
                    all.delete(at, null, null);
                }
            }
        }
        Inicio.conta("galeria", said);
    }

    /** O último filme vai para o widget e para os atalhos do ícone. Texto vazio apaga os dois. */
    private void shelf(String text) throws JSONException {
        if (text.equals(saved.getString("estante", null))) {
            return;
        }
        saved.edit().putString("estante", text).apply();
        AppWidgetManager all = AppWidgetManager.getInstance(screen);
        if (all != null) {
            Estante.draw(screen, all, all.getAppWidgetIds(new ComponentName(screen, Estante.class)));
        }
        ShortcutManager keys = screen.getSystemService(ShortcutManager.class);
        List<ShortcutInfo> list = new ArrayList<>();
        if (!text.isEmpty()) {
            list.add(key("continuar", "Continuar", "Continuar " + new JSONObject(text).optString("title"), R("balde"), 0));
        }
        list.add(key("lista", "Minha lista", "Abrir Minha lista", R("salvo"), 1));
        if (has("voz")) {
            list.add(key("voz", "Buscar por voz", "Buscar por voz", R("microfone"), 2));
        }
        if (keys != null && !keys.isRateLimitingActive()) {
            keys.setDynamicShortcuts(list);
        }
    }

    private int R(String name) {
        return Inicio.art(screen, name);
    }

    private ShortcutInfo key(String id, String label, String all, int art, int rank) {
        return new ShortcutInfo.Builder(screen, id).setShortLabel(label).setLongLabel(all).setRank(rank)
                .setIcon(Icon.createWithResource(screen, art))
                .setIntent(Inicio.to(screen, id).setAction(Intent.ACTION_VIEW)).build();
    }
}
