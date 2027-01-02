package app.desgracaflix;

import android.content.Context;
import android.media.AudioAttributes;
import android.os.Build;
import android.os.VibrationAttributes;
import android.os.VibrationEffect;
import android.os.Vibrator;
import android.os.VibratorManager;

/** Vibração da interface. Cada deixa de som da ruido tem um desenho equivalente para o dedo. */
final class Tato {
    /** Batida: o que fazer no motor bom, com que força, depois de quanto e a duração no motor simples. */
    private static final class Hit {
        final int kind, wait, length;
        final float force;

        Hit(int kind, double force, int wait, int length) {
            this.kind = kind;
            this.force = (float) force;
            this.wait = wait;
            this.length = length;
        }
    }

    private static final int CLICK = 1, THUD = 2, RISE = 4, TICK = 7, LOW = 8;

    private static Hit[] shape(String cue) {
        switch (cue) {
            case "tap-leve":
            case "select":
            case "open-leve":
            case "close-leve":
                return new Hit[] {new Hit(TICK, 0.7, 0, 10)};
            case "tap-solta":
            case "tick":
                return new Hit[] {new Hit(LOW, 0.5, 0, 7)};
            case "tap":
            case "open":
            case "close":
            case "type-enter":
                return new Hit[] {new Hit(CLICK, 0.65, 0, 16)};
            case "tap-forte":
            case "fim":
                return new Hit[] {new Hit(CLICK, 1, 0, 24)};
            case "toggle-liga":
                return new Hit[] {new Hit(TICK, 0.5, 0, 9), new Hit(CLICK, 0.9, 55, 20)};
            case "toggle-desliga":
                return new Hit[] {new Hit(CLICK, 0.7, 0, 18), new Hit(TICK, 0.4, 55, 8)};
            case "success-leve":
            case "success":
            case "notify":
                return new Hit[] {new Hit(CLICK, 0.5, 0, 14), new Hit(CLICK, 0.95, 90, 24)};
            case "success-forte":
            case "sorte":
                return new Hit[] {new Hit(TICK, 0.5, 0, 9), new Hit(TICK, 0.8, 45, 12), new Hit(CLICK, 1, 70, 32)};
            case "warning":
            case "warning-leve":
                return new Hit[] {new Hit(CLICK, 0.8, 0, 22), new Hit(CLICK, 0.8, 110, 22)};
            case "error":
                return new Hit[] {new Hit(THUD, 1, 0, 45), new Hit(THUD, 1, 120, 60)};
            default:
                // O teclado do aparelho já vibra sozinho nas letras.
                return new Hit[0];
        }
    }

    private static Vibrator motor(Context c) {
        if (Build.VERSION.SDK_INT >= 31) {
            VibratorManager all = c.getSystemService(VibratorManager.class);
            return all == null ? null : all.getDefaultVibrator();
        }
        return c.getSystemService(Vibrator.class);
    }

    static boolean has(Context c) {
        Vibrator v = motor(c);
        return v != null && v.hasVibrator();
    }

    /** `level`: 0 desligada, 1 leve, 2 forte. */
    static void play(Context c, String cue, int level) {
        Hit[] hits = level <= 0 ? new Hit[0] : shape(cue);
        Vibrator v = hits.length == 0 ? null : motor(c);
        if (v == null || !v.hasVibrator()) {
            return;
        }
        try {
            VibrationEffect effect = effect(v, hits, level == 1 ? 0.5f : 1);
            if (Build.VERSION.SDK_INT >= 33) {
                // Assim vale também o que a pessoa escolheu para toques nos ajustes do aparelho.
                v.vibrate(effect, VibrationAttributes.createForUsage(VibrationAttributes.USAGE_TOUCH));
            } else {
                v.vibrate(effect, new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                        .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build());
            }
        } catch (RuntimeException e) {
            // Um motor que recusa o desenho não pode derrubar um clique.
        }
    }

    private static VibrationEffect effect(Vibrator v, Hit[] hits, float k) {
        if (Build.VERSION.SDK_INT >= 31) {
            boolean all = true;
            for (Hit h : hits) {
                all &= v.areAllPrimitivesSupported(h.kind);
            }
            if (all) {
                VibrationEffect.Composition c = VibrationEffect.startComposition();
                for (Hit h : hits) {
                    c.addPrimitive(h.kind, Math.max(0.05f, h.force * k), h.wait);
                }
                return c.compose();
            }
        }
        if (Build.VERSION.SDK_INT >= 29 && hits.length == 1 && !v.hasAmplitudeControl()) {
            return VibrationEffect.createPredefined(hits[0].force * k >= 0.6f ? VibrationEffect.EFFECT_CLICK
                    : VibrationEffect.EFFECT_TICK);
        }
        long[] times = new long[hits.length * 2];
        int[] force = new int[hits.length * 2];
        boolean fine = v.hasAmplitudeControl();
        for (int i = 0; i < hits.length; i++) {
            times[2 * i] = hits[i].wait;
            times[2 * i + 1] = Math.max(5, fine ? hits[i].length : Math.round(hits[i].length * k));
            force[2 * i + 1] = fine ? Math.max(1, Math.round(255 * hits[i].force * k)) : VibrationEffect.DEFAULT_AMPLITUDE;
        }
        return VibrationEffect.createWaveform(times, force, -1);
    }

    private Tato() {
    }
}
