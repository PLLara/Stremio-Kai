package app.desgracaflix;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.net.wifi.WifiManager;
import android.os.IBinder;
import android.os.PowerManager;

/** Mostra o download na barra de avisos e impede que o Android encerre o aplicativo no meio. */
public class Baixando extends Service {
    private static boolean on;
    private static Baixando me;
    /** Andamento, -1 sem download ou 101 esperando a rede. O bloco do painel rápido lê daqui. */
    static volatile int percent = -1;
    private PowerManager.WakeLock awake;
    private WifiManager.WifiLock radio;

    static void show(Context c, String text, int percent) {
        if (Baixando.percent != percent) {
            Baixando.percent = percent;
            Bloco.refresh();
        }
        if (percent < 0) {
            on = false;
            c.stopService(new Intent(c, Baixando.class));
        } else if (on) {
            if (me != null) {
                me.hold(percent <= 100);
            }
            c.getSystemService(NotificationManager.class).notify(7, paper(c, text, percent));
        } else {
            try {
                c.startForegroundService(new Intent(c, Baixando.class).putExtra("text", text).putExtra("percent", percent));
                on = true;
            } catch (RuntimeException e) {
                // Com o aplicativo em segundo plano o Android recusa. O download continua enquanto ele deixar.
            }
        }
    }

    private static Notification paper(Context c, String text, int percent) {
        c.getSystemService(NotificationManager.class).createNotificationChannel(
                new NotificationChannel("downloads", "Downloads", NotificationManager.IMPORTANCE_LOW));
        boolean wait = percent > 100;
        return new Notification.Builder(c, "downloads").setSmallIcon(Inicio.art(c, "seta")).setColor(0xfff4d03f)
                .setContentTitle(wait ? "Download em espera" : "Baixando").setContentText(text)
                .setProgress(wait ? 0 : 100, wait ? 0 : percent, percent == 0)
                .setOngoing(true).setOnlyAlertOnce(true).setCategory(Notification.CATEGORY_PROGRESS)
                .addAction(new Notification.Action.Builder(null, !wait ? "Pausar" : text.startsWith("Sem") ? "Tentar agora" : "Usar dados", PendingIntent.getBroadcast(c, 22,
                        new Intent(c, Ordens.class), PendingIntent.FLAG_IMMUTABLE)).build())
                .setContentIntent(PendingIntent.getActivity(c, 0, new Intent(c, Inicio.class)
                        .addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE))
                .build();
    }

    @Override
    public int onStartCommand(Intent in, int flags, int id) {
        String text = in == null ? "" : in.getStringExtra("text");
        Notification n = paper(this, text, in == null ? 0 : in.getIntExtra("percent", 0));
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(7, n, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
        } else {
            startForeground(7, n);
        }
        if (!on) {
            stopSelf();
        } else {
            me = this;
            hold(percent <= 100);
        }
        return START_NOT_STICKY;
    }

    /** Sem isto o processador e o Wi-Fi dormem com a tela, e o download anda aos soluços. */
    private void hold(boolean yes) {
        if (yes && awake == null) {
            awake = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "desgracaflix:baixando");
            awake.acquire(6 * 3600 * 1000L);
            radio = getApplicationContext().getSystemService(WifiManager.class)
                    .createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, "desgracaflix");
            radio.acquire();
        } else if (!yes && awake != null) {
            if (awake.isHeld()) {
                awake.release();
            }
            if (radio.isHeld()) {
                radio.release();
            }
            awake = null;
            radio = null;
        }
    }

    /** O Android 15 dá seis horas por dia a este tipo de serviço. */
    @Override
    public void onTimeout(int id, int type) {
        on = false;
        stopSelf();
    }

    @Override
    public void onDestroy() {
        on = false;
        percent = -1;
        Bloco.refresh();
        hold(false);
        me = null;
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent in) {
        return null;
    }
}
