package app.desgracaflix;

import android.app.PendingIntent;
import android.content.Intent;
import android.os.Build;
import android.service.quicksettings.Tile;
import android.service.quicksettings.TileService;

/** Bloco do painel rápido: pausa e retoma o download sem abrir o aplicativo. */
public class Bloco extends TileService {
    /** Só existe com o painel aberto. */
    private static Bloco seen;

    static void refresh() {
        if (seen != null) {
            seen.paint();
        }
    }

    @Override
    public void onStartListening() {
        seen = this;
        paint();
    }

    @Override
    public void onStopListening() {
        seen = null;
    }

    private void paint() {
        Tile t = getQsTile();
        if (t == null) {
            return;
        }
        int n = Baixando.percent;
        t.setState(n >= 0 ? Tile.STATE_ACTIVE : Tile.STATE_INACTIVE);
        t.setLabel("Downloads");
        if (Build.VERSION.SDK_INT >= 29) {
            t.setSubtitle(n > 100 ? "Esperando a rede" : n > 0 ? "Baixando " + n + "%" : n == 0 ? "Preparando" : Inicio.alive ? "Sem download" : "Abrir");
        }
        t.updateTile();
    }

    @Override
    @SuppressWarnings({"deprecation", "StartActivityAndCollapseDeprecated"})
    public void onClick() {
        if (Inicio.alive) {
            Inicio.conta("baixar", "");
            return;
        }
        Intent open = Inicio.to(this, "lista").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        if (Build.VERSION.SDK_INT >= 34) {
            startActivityAndCollapse(PendingIntent.getActivity(this, 21, open,
                    PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE));
        } else {
            startActivityAndCollapse(open);
        }
    }
}
