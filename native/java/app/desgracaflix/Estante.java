package app.desgracaflix;

import android.app.PendingIntent;
import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.view.View;
import android.widget.RemoteViews;
import org.json.JSONException;
import org.json.JSONObject;

/** Widget da tela inicial: o filme que ficou pela metade, a um toque. */
public class Estante extends AppWidgetProvider {
    @Override
    public void onUpdate(Context c, AppWidgetManager all, int[] ids) {
        draw(c, all, ids);
    }

    private static int id(Context c, String name) {
        return c.getResources().getIdentifier(name, "id", c.getPackageName());
    }

    static void draw(Context c, AppWidgetManager all, int[] ids) {
        JSONObject now = null;
        try {
            now = new JSONObject(Nativo.prefs(c).getString("estante", ""));
        } catch (JSONException e) {
            // Nada pela metade.
        }
        RemoteViews v = new RemoteViews(c.getPackageName(),
                c.getResources().getIdentifier("estante", "layout", c.getPackageName()));
        v.setTextViewText(id(c, "nome"), now == null ? "Nada pela metade" : now.optString("title"));
        v.setTextViewText(id(c, "resto"), now == null ? "Toque para escolher um filme" : now.optString("text"));
        Bitmap cover = now == null ? null : cover(now.optString("cover"), 360);
        if (cover == null) {
            v.setImageViewResource(id(c, "capa"), Inicio.art(c, "balde"));
        } else {
            v.setImageViewBitmap(id(c, "capa"), cover);
        }
        int part = now == null ? 0 : now.optInt("part");
        v.setProgressBar(id(c, "parte"), 100, part, false);
        v.setViewVisibility(id(c, "parte"), part > 0 ? View.VISIBLE : View.GONE);
        v.setOnClickPendingIntent(id(c, "fundo"), PendingIntent.getActivity(c, 20,
                Inicio.to(c, now == null ? "inicio" : "continuar"),
                PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE));
        for (int one : ids) {
            all.updateAppWidget(one, v);
        }
    }

    /** Capa reduzida: o sistema limita o tamanho do que atravessa para a tela inicial. */
    static Bitmap cover(String path, int tall) {
        if (path == null || path.isEmpty()) {
            return null;
        }
        BitmapFactory.Options o = new BitmapFactory.Options();
        o.inJustDecodeBounds = true;
        BitmapFactory.decodeFile(path, o);
        if (o.outHeight <= 0) {
            return null;
        }
        o.inJustDecodeBounds = false;
        o.inSampleSize = Math.max(1, o.outHeight / tall);
        return BitmapFactory.decodeFile(path, o);
    }
}
