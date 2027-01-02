package app.desgracaflix;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;

/** Recebe links de outros aplicativos e passa adiante. Nunca aparece. */
public class Porta extends Activity {
    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Intent in = getIntent();
        String link = Intent.ACTION_SEND.equals(in.getAction()) ? in.getStringExtra(Intent.EXTRA_TEXT) : in.getDataString();
        if (link != null && link.length() < 8192) {
            startActivity(new Intent(this, Inicio.class).putExtra("link", link.trim()).addFlags(
                    Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP));
        }
        finish();
    }
}
