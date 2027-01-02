package app.desgracaflix;

import android.content.Context;
import android.hardware.Sensor;
import android.hardware.SensorEvent;
import android.hardware.SensorEventListener;
import android.hardware.SensorManager;
import android.os.SystemClock;
import android.view.Surface;
import android.view.WindowManager;

/** Acelerômetro e proximidade: sacudir, inclinar, virar para baixo e largar o aparelho. */
final class Movimento implements SensorEventListener {
    interface Ear {
        default void shaken() {
        }

        /** De -1 a 1, zero na posição em que a pessoa está segurando. */
        default void tilted(float x, float y) {
        }

        default void flipped(boolean down) {
        }
    }

    private static final float G = SensorManager.GRAVITY_EARTH;
    private final SensorManager all;
    private final Sensor motion, near;
    private final WindowManager windows;
    private final Ear ear;
    private final float[] pull = new float[3], last = new float[3], home = new float[2], said = new float[2];
    private boolean on, started, covered, down, shake, tilt, flip;
    private int swings;
    private long swingAt, shakenAt, flatAt, saidAt, movedAt;

    @SuppressWarnings("deprecation")
    Movimento(Context c, Ear ear) {
        this.ear = ear;
        all = (SensorManager) c.getSystemService(Context.SENSOR_SERVICE);
        windows = (WindowManager) c.getSystemService(Context.WINDOW_SERVICE);
        motion = all.getDefaultSensor(Sensor.TYPE_ACCELEROMETER);
        near = all.getDefaultSensor(Sensor.TYPE_PROXIMITY);
    }

    boolean exists() {
        return motion != null;
    }

    /** Liga só o que alguém usa. Sem nada para ouvir, o sensor fica desligado. */
    void listen(boolean shake, boolean tilt, boolean flip, boolean rest) {
        this.shake = shake;
        this.tilt = tilt;
        this.flip = flip;
        boolean want = motion != null && (shake || tilt || flip || rest);
        if (want == on) {
            return;
        }
        on = want;
        if (!on) {
            all.unregisterListener(this);
            return;
        }
        started = covered = down = false;
        swings = 0;
        flatAt = 0;
        movedAt = SystemClock.elapsedRealtime();
        all.registerListener(this, motion, SensorManager.SENSOR_DELAY_GAME);
        if (near != null) {
            all.registerListener(this, near, SensorManager.SENSOR_DELAY_NORMAL);
        }
    }

    void stop() {
        listen(false, false, false, false);
    }

    /** Há quanto tempo o aparelho está parado. */
    long still() {
        return on ? SystemClock.elapsedRealtime() - movedAt : 0;
    }

    @Override
    public void onSensorChanged(SensorEvent e) {
        if (e.sensor.getType() == Sensor.TYPE_PROXIMITY) {
            covered = e.values[0] < Math.min(4, e.sensor.getMaximumRange());
            return;
        }
        long now = SystemClock.elapsedRealtime();
        if (!started) {
            System.arraycopy(e.values, 0, pull, 0, 3);
            aim();
            home[0] = said[0] = lean(0);
            home[1] = said[1] = lean(1);
            started = true;
        }
        float size = 0, with = 0;
        float[] push = new float[3];
        for (int i = 0; i < 3; i++) {
            // A parte lenta é a gravidade. O que sobra é a mão.
            pull[i] += 0.14f * (e.values[i] - pull[i]);
            push[i] = e.values[i] - pull[i];
            size += push[i] * push[i];
            with += push[i] * last[i];
        }
        size = (float) Math.sqrt(size);
        if (size > 0.45f) {
            movedAt = now;
        }
        if (shake) {
            swing(push, size, with, now);
        }
        if (flip) {
            flat(now);
        }
        if (tilt) {
            lean(now);
        }
    }

    /** Três idas e vindas fortes em menos de um segundo. Uma queda ou um tranco vai para um lado só. */
    private void swing(float[] push, float size, float with, long now) {
        if (now - swingAt > 450) {
            swings = 0;
        }
        if (size < 11 || swings > 0 && with > 0) {
            return;
        }
        System.arraycopy(push, 0, last, 0, 3);
        swings++;
        swingAt = now;
        // No bolso o sensor de proximidade está tapado, e o passo não conta.
        if (swings >= 4 && now - shakenAt > 1600) {
            swings = 0;
            if (!covered) {
                shakenAt = now;
                ear.shaken();
            }
        }
    }

    private void flat(long now) {
        boolean face = pull[2] < -0.86f * G && (near == null || covered || down);
        if (face == down) {
            flatAt = 0;
        } else if (flatAt == 0) {
            flatAt = now;
        } else if (now - flatAt > (face ? 500 : 250)) {
            down = face;
            flatAt = 0;
            ear.flipped(down);
        }
    }

    private int turn;

    @SuppressWarnings("deprecation")
    private void aim() {
        turn = windows.getDefaultDisplay().getRotation();
    }

    private float lean(int axis) {
        boolean side = turn == Surface.ROTATION_90 || turn == Surface.ROTATION_270;
        float sign = turn == Surface.ROTATION_180 || turn == (axis == 0 ? Surface.ROTATION_90 : Surface.ROTATION_270) ? -1 : 1;
        return sign * pull[side ? 1 - axis : axis] / G;
    }

    private void lean(long now) {
        if (now - saidAt < 30) {
            return;
        }
        float[] at = new float[2];
        boolean moved = false;
        for (int i = 0; i < 2; i++) {
            float here = lean(i);
            // O centro acompanha devagar: quem muda de posição não fica com a capa torta.
            home[i] += 0.012f * (here - home[i]);
            at[i] = Math.max(-1, Math.min(1, (here - home[i]) * 2.6f));
            moved |= Math.abs(at[i] - said[i]) > 0.02f;
        }
        if (moved) {
            saidAt = now;
            said[0] = at[0];
            said[1] = at[1];
            ear.tilted(at[0], at[1]);
        }
    }

    @Override
    public void onAccuracyChanged(Sensor s, int n) {
    }
}
