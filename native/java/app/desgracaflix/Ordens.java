package app.desgracaflix;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/** Botão do aviso de download. */
public class Ordens extends BroadcastReceiver {
    @Override
    public void onReceive(Context c, Intent in) {
        Inicio.conta("baixar", "");
    }
}
