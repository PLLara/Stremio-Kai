package app.desgracaflix;

import android.Manifest;
import android.app.NativeActivity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import java.io.File;

/** Tela principal. Quem desenha é o Rust; aqui ficam só os pedidos que precisam do sistema. */
public class Inicio extends NativeActivity {
    static {
        // A mesma biblioteca que o sistema já abre. Assim o Java também enxerga as funções dela.
        System.loadLibrary("kai_native");
    }

    private volatile boolean visible;
    /** A interface está no ar e pode receber recados. */
    static volatile boolean alive;
    /** A pessoa já passou pela tranca. */
    static boolean open;
    /** Saiu para o filme ou para uma tela que nós abrimos, e volta logo. */
    static boolean fora;
    private long leftAt;
    private Nativo device;

    /** Um link que chegou com o aplicativo já aberto. */
    private static native void chegou(String link);
    private static native void iniciarTls(Context context);
    private static native void aconteceu(String what, String value);
    private static native void mexeu(float x, float y);

    static void conta(String what, String value) {
        if (alive) {
            aconteceu(what, value);
        }
    }

    static void inclinou(float x, float y) {
        if (alive) {
            mexeu(x, y);
        }
    }

    /** Abre o aplicativo já fazendo alguma coisa: continuar, lista, voz. */
    static Intent to(Context c, String what) {
        return new Intent(c, Inicio.class).putExtra("link", "desgracaflix:" + what)
                .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP | Intent.FLAG_ACTIVITY_CLEAR_TOP);
    }

    static int art(Context c, String name) {
        return c.getResources().getIdentifier(name, "drawable", c.getPackageName());
    }

    @Override
    protected void onCreate(Bundle state) {
        // Os rastreadores HTTPS usam o verificador de certificados do Android.
        iniciarTls(getApplicationContext());
        // No celular a estante só cabe em pé. Tablet e televisão ficam como estão.
        if (getResources().getConfiguration().smallestScreenWidthDp < 600 && !tv()) {
            setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_PORTRAIT);
        }
        device = new Nativo(this);
        alive = true;
        super.onCreate(state);
    }

    @Override
    protected void onStart() {
        super.onStart();
        if (leftAt > 0 && SystemClock.elapsedRealtime() - leftAt > 30000) {
            open = false;
        }
        leftAt = 0;
        fora = false;
        if (!open && Nativo.prefs(this).getBoolean("trava", false)) {
            Nativo.hide(this, true);
            startActivity(new Intent(this, Tranca.class));
        }
    }

    @Override
    protected void onStop() {
        super.onStop();
        // Ver um filme inteiro não é sair do aplicativo.
        if (!fora && open) {
            leftAt = SystemClock.elapsedRealtime();
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        visible = true;
        device.resume();
    }

    @Override
    protected void onPause() {
        visible = false;
        device.pause();
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        alive = false;
        device.close();
        super.onDestroy();
    }

    @Override
    protected void onActivityResult(int code, int result, Intent data) {
        if (!device.answer(code, result == RESULT_OK ? data : null)) {
            super.onActivityResult(code, result, data);
        }
    }

    @Override
    public void onConfigurationChanged(Configuration c) {
        super.onConfigurationChanged(c);
        device.pause();
        if (visible) {
            device.resume();
        }
    }

    @Override
    protected void onNewIntent(Intent in) {
        super.onNewIntent(in);
        String link = in.getStringExtra("link");
        if (link != null) {
            chegou(link);
        }
    }

    // Chamados por src/android.rs.

    /** O pedido e a resposta estão em Nativo. */
    public String pedir(String what, String arg) {
        return device.ask(what, arg);
    }

    public void tocar(String video) {
        fora = true;
        startActivity(new Intent(this, Tela.class).putExtra("video", video));
    }

    /** Entrega um endereço a outro aplicativo. Falso quando nenhum aceita. */
    public boolean abrir(String address) {
        try {
            startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse(address)).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            return true;
        } catch (RuntimeException e) {
            return false;
        }
    }

    /** O link que abriu o aplicativo, uma vez só. */
    public String chegada() {
        String link = getIntent().getStringExtra("link");
        getIntent().removeExtra("link");
        return link == null ? "" : link;
    }

    public boolean visivel() {
        return visible;
    }

    public boolean tv() {
        return (getResources().getConfiguration().uiMode & Configuration.UI_MODE_TYPE_MASK)
                == Configuration.UI_MODE_TYPE_TELEVISION
                || getPackageManager().hasSystemFeature(PackageManager.FEATURE_LEANBACK);
    }

    public long livre(String folder) {
        return new File(folder).getUsableSpace();
    }

    /** Mantém o download vivo com a tela apagada. Porcentagem negativa encerra. */
    public void baixando(String text, int percent) {
        runOnUiThread(() -> {
            if (percent >= 0) {
                ask();
            }
            Baixando.show(this, text, percent);
        });
    }

    private void ask() {
        if (Build.VERSION.SDK_INT >= 33
                && checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED
                && getPreferences(MODE_PRIVATE).getBoolean("perguntar", true)) {
            getPreferences(MODE_PRIVATE).edit().putBoolean("perguntar", false).apply();
            requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, 1);
        }
    }

    public boolean avisar(String title, String text) {
        NotificationManager all = getSystemService(NotificationManager.class);
        if (!all.areNotificationsEnabled()) {
            return false;
        }
        all.createNotificationChannel(new NotificationChannel("avisos", "Avisos", NotificationManager.IMPORTANCE_DEFAULT));
        all.notify(title.hashCode(), new Notification.Builder(this, "avisos")
                .setSmallIcon(art(this, "balde")).setColor(0xffd3222c)
                .setContentTitle(title).setContentText(text).setAutoCancel(true)
                .setContentIntent(PendingIntent.getActivity(this, 0, new Intent(this, Inicio.class)
                        .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE))
                .build());
        return true;
    }
}
