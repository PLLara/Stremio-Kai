package app.desgracaflix;

import android.app.Activity;
import android.app.AlertDialog;
import android.app.PendingIntent;
import android.app.PictureInPictureParams;
import android.app.RemoteAction;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.ContentValues;
import android.content.IntentFilter;
import android.content.pm.ActivityInfo;
import android.content.pm.PackageManager;
import android.content.res.Configuration;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.Icon;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.media.MediaMetadata;
import android.media.MediaPlayer;
import android.media.MediaRouter2;
import android.media.PlaybackParams;
import android.media.audiofx.Equalizer;
import android.media.audiofx.LoudnessEnhancer;
import android.media.session.MediaSession;
import android.media.session.PlaybackState;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.PersistableBundle;
import android.os.PowerManager;
import android.provider.MediaStore;
import android.speech.tts.TextToSpeech;
import android.util.Rational;
import android.view.GestureDetector;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.PixelCopy;
import android.view.Surface;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.WindowManager;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ProgressBar;
import android.widget.SeekBar;
import android.widget.TextView;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.ByteBuffer;
import java.nio.charset.CharacterCodingException;
import java.nio.charset.Charset;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.json.JSONException;
import org.json.JSONObject;

/** Player integrado do Android, sobre o decodificador do próprio aparelho. */
public class Tela extends Activity implements SurfaceHolder.Callback, Movimento.Ear {
    private static final int YELLOW = 0xfff4d03f, BONE = 0xffefe4cf;

    private final Handler clock = new Handler();
    private final List<Cue> cues = new ArrayList<>();
    private MediaPlayer player;
    private SurfaceView picture;
    private FrameLayout stage;
    private LinearLayout top, bottom;
    private View wait;
    private Key pause;
    private SeekBar bar;
    private TextView times, words, said, download;
    private int downloadClicks;
    private boolean torrent;
    private String address, headers, subtitles;
    private File progress;
    private int position, chosen = -1, request;
    private boolean ready, paused, dragging, failed;
    /** Último trecho escolhido dentro do próprio vídeo, ou -1. */
    private int inside = -1;
    private int jump = 10, size = 100, delay, end, sleep;
    private long sleepAt;
    private float speed = 1;
    private boolean next, fill, floating, visible, quieted, started;
    private MediaSession session;
    private AudioManager audio;
    private AudioFocusRequest focus;
    private Movimento motion;
    /** Vibração: 0 desligada, 1 leve, 2 forte. */
    private int haptics;
    private boolean flip, shake, turned, rushing, dozed, loud, speaking;
    private long restedAt, paintedAt, paintedMs;
    private int boost, notch = -1, steady;
    private LoudnessEnhancer louder;
    private Equalizer voices;
    private TextToSpeech narrator;
    private String cover;
    private final BroadcastReceiver orders = new BroadcastReceiver() {
        @Override
        public void onReceive(Context context, Intent in) {
            if (AudioManager.ACTION_AUDIO_BECOMING_NOISY.equals(in.getAction())) {
                // O fone saiu. O filme não continua no alto-falante.
                hold(true);
            } else if ("pause".equals(in.getStringExtra("do"))) {
                toggle();
            } else if ("next".equals(in.getStringExtra("do"))) {
                leave(3);
            }
        }
    };

    private static final class Cue {
        int from, to;
        String text;
    }

    /** Botão desenhado à mão, para não depender de fonte nem de imagem. */
    private final class Key extends View {
        final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
        String kind;

        Key(String kind, String label, Runnable action) {
            super(Tela.this);
            this.kind = kind;
            setContentDescription(label);
            setFocusable(true);
            setOnClickListener(v -> {
                feel(kind.equals("play") || kind.equals("pause") ? "tap-forte" : "tap");
                action.run();
                show();
            });
        }

        @Override
        protected void onDraw(Canvas c) {
            float w = getWidth(), h = getHeight(), x = w / 2, y = h / 2, u = h / 48;
            boolean main = kind.equals("play") || kind.equals("pause");
            if (main || isFocused()) {
                paint.setStyle(Paint.Style.FILL);
                paint.setColor(main ? YELLOW : 0x40ffffff);
                c.drawCircle(x, y, 22 * u, paint);
            }
            paint.setColor(main ? 0xff16130d : BONE);
            Path p = new Path();
            if (kind.equals("play")) {
                p.moveTo(x - 6 * u, y - 10 * u);
                p.lineTo(x + 11 * u, y);
                p.lineTo(x - 6 * u, y + 10 * u);
                p.close();
                c.drawPath(p, paint);
            } else if (kind.equals("pause")) {
                c.drawRect(x - 8 * u, y - 9 * u, x - 2.5f * u, y + 9 * u, paint);
                c.drawRect(x + 2.5f * u, y - 9 * u, x + 8 * u, y + 9 * u, paint);
            } else if (kind.equals("next")) {
                p.moveTo(x - 9 * u, y - 9 * u);
                p.lineTo(x + 5 * u, y);
                p.lineTo(x - 9 * u, y + 9 * u);
                p.close();
                c.drawPath(p, paint);
                c.drawRect(x + 6 * u, y - 9 * u, x + 9 * u, y + 9 * u, paint);
            } else if (kind.equals("mini")) {
                paint.setStyle(Paint.Style.STROKE);
                paint.setStrokeWidth(2.2f * u);
                c.drawRect(x - 11 * u, y - 8 * u, x + 11 * u, y + 8 * u, paint);
                paint.setStyle(Paint.Style.FILL);
                c.drawRect(x + 0.5f * u, y - 0.5f * u, x + 8 * u, y + 5 * u, paint);
            } else if (kind.equals("more")) {
                paint.setStyle(Paint.Style.FILL);
                for (int i = -1; i < 2; i++) {
                    c.drawCircle(x, y + 7 * i * u, 2.2f * u, paint);
                }
            } else if (kind.equals("back")) {
                paint.setStyle(Paint.Style.STROKE);
                paint.setStrokeWidth(2.4f * u);
                p.moveTo(x + 4 * u, y - 9 * u);
                p.lineTo(x - 5 * u, y);
                p.lineTo(x + 4 * u, y + 9 * u);
                c.drawPath(p, paint);
            } else {
                paint.setStyle(Paint.Style.FILL);
                paint.setTypeface(Typeface.DEFAULT_BOLD);
                paint.setTextSize(15 * u);
                paint.setTextAlign(Paint.Align.CENTER);
                c.drawText(kind, x, y + 5.5f * u, paint);
            }
        }
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        JSONObject in;
        try {
            in = new JSONObject(getIntent().getStringExtra("video"));
            address = in.getString("address");
            progress = new File(in.getString("progress"));
        } catch (JSONException | RuntimeException e) {
            super.finish();
            return;
        }
        headers = in.optString("headers");
        torrent = in.optBoolean("torrent");
        subtitles = in.optString("subtitles");
        next = in.optBoolean("next");
        jump = Math.max(5, in.optInt("jump", 10));
        size = in.optInt("size", 100);
        haptics = in.optInt("haptics");
        flip = in.optBoolean("flip");
        shake = in.optBoolean("shake");
        cover = in.optString("cover");
        motion = new Movimento(this, this);
        position = (int) Math.min(Integer.MAX_VALUE, 1000 * in.optLong("seconds"));
        int first = in.optInt("first", -1);
        if (state != null) {
            position = state.getInt("position", position);
            first = state.getInt("chosen", first);
            inside = state.getInt("inside", -1);
            paused = state.getBoolean("paused");
            speed = state.getFloat("speed", 1);
            delay = state.getInt("delay");
            size = state.getInt("size", size);
            fill = state.getBoolean("fill");
            boost = state.getInt("boost");
            loud = state.getBoolean("loud");
            speaking = state.getBoolean("speaking");
            downloadClicks = state.getInt("downloadClicks");
        }
        audio = (AudioManager) getSystemService(AUDIO_SERVICE);
        started = true;
        IntentFilter events = new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY);
        events.addAction(getPackageName() + ".CONTROLE");
        if (Build.VERSION.SDK_INT >= 33) {
            registerReceiver(orders, events, Context.RECEIVER_NOT_EXPORTED);
        } else {
            registerReceiver(orders, events);
        }
        session(in.optString("title"));
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);

        stage = new FrameLayout(this);
        stage.setBackgroundColor(Color.BLACK);
        picture = new SurfaceView(this);
        picture.getHolder().addCallback(this);
        stage.addView(picture, new FrameLayout.LayoutParams(-1, -1, Gravity.CENTER));
        stage.addOnLayoutChangeListener((v, l, t, r, b, ol, ot, or, ob) -> {
            if (r - l != or - ol || b - t != ob - ot) {
                stage.post(this::fit);
            }
        });
        gestures();

        words = text(19 * size / 100f, Color.WHITE);
        words.setGravity(Gravity.CENTER);
        words.setShadowLayer(px(3), 0, px(1), Color.BLACK);
        words.setTypeface(Typeface.DEFAULT_BOLD);
        FrameLayout.LayoutParams at = new FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM);
        at.setMargins(px(40), 0, px(40), px(34));
        stage.addView(words, at);

        said = text(18, YELLOW);
        said.setPadding(px(18), px(8), px(18), px(8));
        GradientDrawable paper = new GradientDrawable();
        paper.setColor(0xc0060708);
        paper.setCornerRadius(px(8));
        said.setBackground(paper);
        said.setVisibility(View.GONE);
        FrameLayout.LayoutParams high = new FrameLayout.LayoutParams(-2, -2, Gravity.TOP | Gravity.CENTER_HORIZONTAL);
        high.topMargin = px(76);
        stage.addView(said, high);

        ProgressBar ring = new ProgressBar(this);
        ring.setIndeterminateTintList(android.content.res.ColorStateList.valueOf(YELLOW));
        wait = ring;
        stage.addView(wait, new FrameLayout.LayoutParams(px(56), px(56), Gravity.CENTER));

        top = row(GradientDrawable.Orientation.TOP_BOTTOM);
        top.addView(new Key("back", "Voltar", () -> leave(1)), new LinearLayout.LayoutParams(px(48), px(48)));
        TextView title = text(16, BONE);
        title.setText(in.optString("title"));
        title.setSingleLine(true);
        title.setEllipsize(android.text.TextUtils.TruncateAt.END);
        top.addView(title, new LinearLayout.LayoutParams(0, -2, 1));
        TextView action = text(14, YELLOW);
        action.setPadding(px(14), px(12), px(14), px(12));
        if (torrent) {
            // O endereço local deixa de existir ao fechar o player. O próprio app
            // pode guardar o vídeo, compartilhando a mesma sessão de torrent.
            download = action;
            download.setText("Baixar");
            download.setOnClickListener(v -> {
                downloadClicks++;
                report();
                download.setEnabled(false);
            });
            downloadStatus();
        } else {
            action.setText("Abrir em outro app");
            action.setOnClickListener(v -> other());
        }
        top.addView(action);
        stage.addView(top, new FrameLayout.LayoutParams(-1, -2, Gravity.TOP));

        bottom = row(GradientDrawable.Orientation.BOTTOM_TOP);
        LinearLayout.LayoutParams key = new LinearLayout.LayoutParams(px(48), px(48));
        bottom.addView(new Key("−" + jump, "Voltar " + jump + " segundos", () -> jump(-1000 * jump)), key);
        pause = new Key("pause", "Pausar ou reproduzir", this::toggle);
        bottom.addView(pause, key);
        bottom.addView(new Key("+" + jump, "Avançar " + jump + " segundos", () -> jump(1000 * jump)), key);
        if (next) {
            bottom.addView(new Key("next", "Próximo episódio", () -> leave(3)), key);
        }
        bar = new SeekBar(this);
        bar.setMax(1000);
        bar.setProgressTintList(android.content.res.ColorStateList.valueOf(0xff57c7b6));
        bar.setThumbTintList(android.content.res.ColorStateList.valueOf(YELLOW));
        bar.setContentDescription("Posição do vídeo");
        bar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            public void onProgressChanged(SeekBar s, int value, boolean user) {
                if (user && ready) {
                    time((int) ((long) player.getDuration() * value / 1000));
                    notch(value / 20, value == 0 || value == 1000);
                }
            }

            public void onStartTrackingTouch(SeekBar s) {
                dragging = true;
                notch = -1;
                clock.removeCallbacks(hiding);
            }

            public void onStopTrackingTouch(SeekBar s) {
                dragging = false;
                if (ready) {
                    seek((int) ((long) player.getDuration() * s.getProgress() / 1000));
                }
                show();
            }
        });
        bottom.addView(bar, new LinearLayout.LayoutParams(0, px(48), 1));
        times = text(13, BONE);
        bottom.addView(times);
        bottom.addView(new Key("CC", "Legendas", this::chooseSubtitle), key);
        bottom.addView(new Key("♪", "Faixa de áudio", this::chooseAudio), key);
        bottom.addView(new Key("more", "Ajustes do vídeo", this::options), key);
        if (canFloat()) {
            bottom.addView(new Key("mini", "Player suspenso", this::shrink), key);
        }
        stage.addView(bottom, new FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM));
        setContentView(stage);
        report();
        show();
        clock.post(tick);
        chosen = first;
        if (chosen >= 0) {
            List<String> links = links(new ArrayList<>());
            if (chosen < links.size()) {
                load(links.get(chosen), ++request);
            } else {
                chosen = -1;
            }
        }
    }

    /** Um toque mostra os controles. Dois nas beiradas pulam. Arrastar muda brilho e volume. */
    private void gestures() {
        GestureDetector hand = new GestureDetector(this, new GestureDetector.SimpleOnGestureListener() {
            private float from;
            private boolean sliding;

            @Override
            public boolean onDown(MotionEvent e) {
                sliding = false;
                notch = -1;
                return true;
            }

            /** Segurar acelera. Soltar volta à velocidade de antes. */
            @Override
            public void onLongPress(MotionEvent e) {
                if (ready && !paused && !sliding) {
                    try {
                        player.setPlaybackParams(new PlaybackParams().setSpeed(2));
                        rushing = true;
                        feel("tap-forte");
                        say("2× enquanto segura");
                        clock.removeCallbacks(quiet);
                    } catch (RuntimeException x) {
                        say("Este vídeo não aceita mudar a velocidade");
                    }
                }
            }

            @Override
            public boolean onSingleTapConfirmed(MotionEvent e) {
                if (top.getVisibility() == View.VISIBLE) {
                    hide();
                } else {
                    show();
                }
                return true;
            }

            @Override
            public boolean onDoubleTap(MotionEvent e) {
                float x = e.getX() / stage.getWidth();
                if (x > 0.35f && x < 0.65f) {
                    feel("tap-forte");
                    toggle();
                    show();
                } else {
                    jump((x < 0.5f ? -1000 : 1000) * jump);
                }
                return true;
            }

            @Override
            public boolean onScroll(MotionEvent a, MotionEvent b, float dx, float dy) {
                if (a == null || a.getY() < px(40) || a.getY() > stage.getHeight() - px(40)) {
                    return false;
                }
                boolean left = a.getX() < stage.getWidth() / 2f;
                if (!sliding) {
                    if (Math.abs(a.getY() - b.getY()) < px(16) || Math.abs(dx) > Math.abs(dy)) {
                        return false;
                    }
                    sliding = true;
                    from = left ? brightness()
                            : (float) audio.getStreamVolume(AudioManager.STREAM_MUSIC)
                                    / audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC);
                }
                float to = Math.max(0, Math.min(1, from + (a.getY() - b.getY()) / (stage.getHeight() * 0.7f)));
                notch(Math.round(to * 10), to == 0 || to == 1);
                if (left) {
                    WindowManager.LayoutParams p = getWindow().getAttributes();
                    p.screenBrightness = Math.max(0.01f, to);
                    getWindow().setAttributes(p);
                    say("Brilho " + Math.round(to * 100) + "%");
                } else {
                    audio.setStreamVolume(AudioManager.STREAM_MUSIC,
                            Math.round(to * audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC)), 0);
                    say("Volume " + Math.round(to * 100) + "%");
                }
                return true;
            }
        });
        stage.setOnTouchListener((v, e) -> {
            if (rushing && (e.getActionMasked() == MotionEvent.ACTION_UP
                    || e.getActionMasked() == MotionEvent.ACTION_CANCEL)) {
                rushing = false;
                feel("tap-solta");
                quiet.run();
                pace();
            }
            return hand.onTouchEvent(e);
        });
    }

    private void feel(String cue) {
        Tato.play(this, cue, haptics);
    }

    /** Uma batida a cada passo, e outra mais forte no fim do curso. */
    private void notch(int step, boolean edge) {
        if (notch >= 0 && step != notch) {
            feel(edge ? "fim" : "tick");
        }
        notch = step;
    }

    // Movimento do aparelho

    private void sense() {
        motion.listen(shake, false, flip, sleep == SLEEP.length - 1);
    }

    /** Tela na mesa pausa. Desvirar continua, se foi isso que pausou. */
    @Override
    public void flipped(boolean down) {
        if (!ready || floating) {
            return;
        }
        if (down && !paused) {
            hold(true);
            turned = true;
            feel("toggle-desliga");
        } else if (!down && turned) {
            turned = false;
            if (paused) {
                hold(false);
                feel("toggle-liga");
            }
        }
    }

    /** Com o temporizador ligado, sacudir pede mais quinze minutos, mesmo depois de ele pausar. */
    @Override
    public void shaken() {
        if (!ready || sleepAt == 0 && !dozed) {
            return;
        }
        boolean back = dozed;
        dozed = false;
        sleepAt = android.os.SystemClock.elapsedRealtime() + 15 * 60000L;
        sleep = 1;
        mix(fade = 1);
        if (back && paused) {
            hold(false);
        }
        feel("success");
        say("Mais 15 minutos");
        sense();
    }

    private void doze() {
        sleepAt = 0;
        sleep = 0;
        dozed = true;
        hold(true);
        mix(fade = 1);
        say(shake ? "Hora de dormir. Sacuda para mais 15 minutos" : "Hora de dormir");
        clock.removeCallbacks(quiet);
        clock.postDelayed(quiet, 20000);
    }

    // Som do aparelho

    /** Ganho, voz em destaque e narração usam os efeitos do próprio Android, só neste vídeo. */
    private void effects() {
        try {
            if (louder == null && boost > 0) {
                louder = new LoudnessEnhancer(player.getAudioSessionId());
            }
            if (louder != null) {
                louder.setTargetGain(boost * 100);
                louder.setEnabled(boost > 0);
            }
            if (voices == null && loud) {
                voices = new Equalizer(0, player.getAudioSessionId());
                short top = voices.getBandLevelRange()[1];
                for (short i = 0; i < voices.getNumberOfBands(); i++) {
                    int hz = voices.getCenterFreq(i) / 1000;
                    // A fala mora entre 800 e 5000 Hz. Explosão e trilha ficam embaixo.
                    voices.setBandLevel(i, (short) (hz < 200 ? -top / 3 : hz > 700 && hz < 5200 ? top * 2 / 5 : 0));
                }
            }
            if (voices != null) {
                voices.setEnabled(loud);
            }
        } catch (RuntimeException e) {
            boost = 0;
            loud = false;
            say("O aparelho não aceitou este efeito");
        }
    }

    private void silence() {
        if (louder != null) {
            louder.release();
            louder = null;
        }
        if (voices != null) {
            voices.release();
            voices = null;
        }
    }

    private float fade = 1, other = 1;
    private volatile float talk = 1;

    /** O volume do filme junta o sono, o aviso de outro aplicativo e a voz que lê a legenda. */
    private void mix(float changed) {
        if (player != null && ready) {
            float all = fade * other * talk;
            player.setVolume(all, all);
        }
    }

    private void narrate(String line) {
        if (!speaking) {
            return;
        }
        if (narrator == null) {
            narrator = new TextToSpeech(this, result -> clock.post(() -> {
                if (narrator == null) {
                    return;
                }
                if (result != TextToSpeech.SUCCESS
                        || narrator.setLanguage(new Locale("pt", "BR")) < TextToSpeech.LANG_AVAILABLE) {
                    speaking = false;
                    say("O aparelho não tem voz em português");
                } else {
                    narrator.setSpeechRate(1.15f);
                    narrator.setOnUtteranceProgressListener(new android.speech.tts.UtteranceProgressListener() {
                        private void hush(float to) {
                            clock.post(() -> mix(talk = to));
                        }

                        @Override
                        public void onStart(String id) {
                            hush(0.35f);
                        }

                        @Override
                        public void onDone(String id) {
                            hush(1);
                        }

                        @Override
                        public void onStop(String id, boolean cut) {
                            hush(1);
                        }

                        @Override
                        @SuppressWarnings("deprecation")
                        public void onError(String id) {
                            hush(1);
                        }
                    });
                }
            }));
            return;
        }
        if (!line.isEmpty() && !paused) {
            narrator.speak(line.replace('\n', ' '), TextToSpeech.QUEUE_FLUSH, null, "fala");
        }
    }

    // Imagem

    /** Guarda o quadro atual nas fotos, sem os controles por cima. */
    private void photo() {
        if (!ready || Build.VERSION.SDK_INT < 29) {
            return;
        }
        Bitmap frame = Bitmap.createBitmap(Math.max(1, player.getVideoWidth()), Math.max(1, player.getVideoHeight()),
                Bitmap.Config.ARGB_8888);
        HandlerThread side = new HandlerThread("foto");
        side.start();
        try {
            PixelCopy.request(picture, frame, result -> {
                boolean done = result == PixelCopy.SUCCESS && keep(frame);
                side.quitSafely();
                clock.post(() -> {
                    feel(done ? "success-leve" : "error");
                    say(done ? "Imagem salva nas fotos" : "Este vídeo não deixa copiar a imagem");
                });
            }, new Handler(side.getLooper()));
        } catch (IllegalArgumentException e) {
            side.quitSafely();
            say("Este vídeo não deixa copiar a imagem");
        }
    }

    private boolean keep(Bitmap frame) {
        ContentValues v = new ContentValues();
        v.put(MediaStore.MediaColumns.DISPLAY_NAME, "desgracaflix-" + System.currentTimeMillis() + ".jpg");
        v.put(MediaStore.MediaColumns.MIME_TYPE, "image/jpeg");
        v.put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_PICTURES + "/DESGRACAFLIX");
        Uri at = getContentResolver().insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, v);
        if (at == null) {
            return false;
        }
        try (java.io.OutputStream out = getContentResolver().openOutputStream(at)) {
            return frame.compress(Bitmap.CompressFormat.JPEG, 94, out);
        } catch (java.io.IOException | RuntimeException e) {
            getContentResolver().delete(at, null, null);
            return false;
        }
    }

    /** Mede os quadros por segundo e pede à tela a mesma cadência, para o movimento não tremer. */
    private void cadence() {
        if (Build.VERSION.SDK_INT < 30 || steady > 0 || !ready || paused || rushing || speed != 1) {
            paintedMs = 0;
            return;
        }
        PersistableBundle now = player.getMetrics();
        if (now == null) {
            steady = 1;
            return;
        }
        long frames = now.getLong(MediaPlayer.MetricsConstants.FRAMES), ms = now.getLong(MediaPlayer.MetricsConstants.PLAYING);
        long spent = ms - paintedMs, seen = frames - paintedAt;
        boolean fair = paintedMs > 0 && spent > 7000 && seen > 0;
        paintedMs = ms;
        paintedAt = frames;
        if (!fair) {
            return;
        }
        float rate = seen * 1000f / spent;
        for (float want : new float[] {24, 25, 30, 50, 60}) {
            if (Math.abs(rate - want) < want * 0.018f) {
                Surface s = picture.getHolder().getSurface();
                if (s != null && s.isValid()) {
                    s.setFrameRate(want, Surface.FRAME_RATE_COMPATIBILITY_FIXED_SOURCE);
                    steady = Math.round(want);
                }
                return;
            }
        }
    }

    private float brightness() {
        float now = getWindow().getAttributes().screenBrightness;
        if (now >= 0) {
            return now;
        }
        return android.provider.Settings.System.getInt(getContentResolver(),
                android.provider.Settings.System.SCREEN_BRIGHTNESS, 128) / 255f;
    }

    private final Runnable quiet = () -> said.setVisibility(View.GONE);

    private void say(String text) {
        if (floating) {
            return;
        }
        said.setText(text);
        said.setVisibility(View.VISIBLE);
        clock.removeCallbacks(quiet);
        // Frase comprida fica mais tempo.
        clock.postDelayed(quiet, Math.max(1100, text.length() * 75));
    }

    /** Fecha contando ao Rust o motivo: 1 voltar, 2 acabou, 3 próximo, 5 outra fonte. */
    private void leave(int why) {
        end = why;
        finish();
    }

    // Controle remoto, teclado e controle de videogame

    @Override
    public boolean dispatchKeyEvent(KeyEvent e) {
        int k = e.getKeyCode();
        boolean shown = top != null && top.getVisibility() == View.VISIBLE;
        if (top == null || k == KeyEvent.KEYCODE_VOLUME_UP || k == KeyEvent.KEYCODE_VOLUME_DOWN) {
            return super.dispatchKeyEvent(e);
        }
        boolean mine = true;
        boolean down = e.getAction() == KeyEvent.ACTION_DOWN;
        switch (k) {
            case KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE:
            case KeyEvent.KEYCODE_HEADSETHOOK:
            case KeyEvent.KEYCODE_SPACE:
                if (down && e.getRepeatCount() == 0) {
                    toggle();
                    show();
                }
                break;
            case KeyEvent.KEYCODE_MEDIA_PLAY:
            case KeyEvent.KEYCODE_MEDIA_PAUSE:
                if (down) {
                    hold(k == KeyEvent.KEYCODE_MEDIA_PAUSE);
                    show();
                }
                break;
            case KeyEvent.KEYCODE_MEDIA_STOP:
                if (down) {
                    leave(1);
                }
                break;
            case KeyEvent.KEYCODE_MEDIA_NEXT:
                if (down && next) {
                    leave(3);
                }
                break;
            case KeyEvent.KEYCODE_MEDIA_FAST_FORWARD:
            case KeyEvent.KEYCODE_BUTTON_R1:
                if (down) {
                    jump(1000 * jump);
                }
                break;
            case KeyEvent.KEYCODE_MEDIA_REWIND:
            case KeyEvent.KEYCODE_BUTTON_L1:
                if (down) {
                    jump(-1000 * jump);
                }
                break;
            case KeyEvent.KEYCODE_CAPTIONS:
                if (down) {
                    chooseSubtitle();
                }
                break;
            case KeyEvent.KEYCODE_MENU:
                if (down) {
                    options();
                }
                break;
            case KeyEvent.KEYCODE_DPAD_LEFT:
            case KeyEvent.KEYCODE_DPAD_RIGHT:
                if (!shown && down) {
                    jump((k == KeyEvent.KEYCODE_DPAD_LEFT ? -1000 : 1000) * jump);
                }
                mine = !shown;
                break;
            case KeyEvent.KEYCODE_DPAD_UP:
            case KeyEvent.KEYCODE_DPAD_DOWN:
            case KeyEvent.KEYCODE_DPAD_CENTER:
            case KeyEvent.KEYCODE_ENTER:
            case KeyEvent.KEYCODE_BUTTON_A:
                if (!shown && down && e.getRepeatCount() == 0) {
                    if (k == KeyEvent.KEYCODE_DPAD_CENTER || k == KeyEvent.KEYCODE_ENTER
                            || k == KeyEvent.KEYCODE_BUTTON_A) {
                        toggle();
                    }
                    show();
                    pause.requestFocus();
                }
                mine = !shown;
                break;
            default:
                mine = false;
        }
        if (mine) {
            return true;
        }
        if (shown && down) {
            // Enquanto alguém anda pelos botões eles não somem.
            show();
        }
        return super.dispatchKeyEvent(e);
    }

    @Override
    public void onBackPressed() {
        boolean remote = (getResources().getConfiguration().uiMode & Configuration.UI_MODE_TYPE_MASK)
                == Configuration.UI_MODE_TYPE_TELEVISION;
        if (remote && ready && !paused && top.getVisibility() == View.VISIBLE) {
            hide();
        } else {
            leave(1);
        }
    }

    // Sistema: fone, tela de bloqueio, outros aplicativos com som e janelinha

    private void session(String title) {
        session = new MediaSession(this, "desgracaflix");
        name = title;
        card(0);
        session.setCallback(new MediaSession.Callback() {
            @Override
            public void onPlay() {
                hold(false);
            }

            @Override
            public void onPause() {
                hold(true);
            }

            @Override
            public void onStop() {
                leave(1);
            }

            @Override
            public void onSeekTo(long to) {
                if (ready) {
                    seek((int) to);
                }
            }

            @Override
            public void onFastForward() {
                jump(1000 * jump);
            }

            @Override
            public void onRewind() {
                jump(-1000 * jump);
            }

            @Override
            public void onSkipToNext() {
                if (next) {
                    leave(3);
                }
            }
        });
        session.setActive(true);
    }

    private String name;

    /** Título, capa e duração para a tela de bloqueio, o fone, o relógio e o carro. */
    private void card(int length) {
        MediaMetadata.Builder b = new MediaMetadata.Builder().putString(MediaMetadata.METADATA_KEY_TITLE, name)
                .putString(MediaMetadata.METADATA_KEY_DISPLAY_TITLE, name);
        if (length > 0) {
            b.putLong(MediaMetadata.METADATA_KEY_DURATION, length);
        }
        Bitmap art = Estante.cover(cover, 480);
        if (art != null) {
            b.putBitmap(MediaMetadata.METADATA_KEY_ART, art);
        }
        session.setMetadata(b.build());
    }

    /** Conta ao sistema e à janelinha se está tocando. */
    private void tell() {
        if (session == null || isFinishing()) {
            return;
        }
        long can = PlaybackState.ACTION_PLAY | PlaybackState.ACTION_PAUSE | PlaybackState.ACTION_PLAY_PAUSE
                | PlaybackState.ACTION_SEEK_TO | PlaybackState.ACTION_STOP | PlaybackState.ACTION_FAST_FORWARD
                | PlaybackState.ACTION_REWIND | (next ? PlaybackState.ACTION_SKIP_TO_NEXT : 0);
        session.setPlaybackState(new PlaybackState.Builder().setActions(can)
                .setState(paused ? PlaybackState.STATE_PAUSED : PlaybackState.STATE_PLAYING, position, speed).build());
        if (canFloat()) {
            try {
                setPictureInPictureParams(shape());
            } catch (RuntimeException e) {
                // Há aparelhos que anunciam a janelinha e recusam na hora.
            }
        }
    }

    private boolean listen(boolean yes) {
        if (!yes) {
            if (focus != null) {
                audio.abandonAudioFocusRequest(focus);
            }
            return true;
        }
        if (focus == null) {
            focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                    .setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                            .setContentType(AudioAttributes.CONTENT_TYPE_MOVIE).build())
                    .setOnAudioFocusChangeListener(change -> {
                        if (!ready) {
                            return;
                        }
                        if (change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK) {
                            mix(other = 0.25f);
                        } else if (change == AudioManager.AUDIOFOCUS_GAIN) {
                            mix(other = 1);
                            if (quieted) {
                                hold(false);
                            }
                        } else {
                            boolean mine = !paused && change == AudioManager.AUDIOFOCUS_LOSS_TRANSIENT;
                            hold(true);
                            quieted = mine;
                        }
                    }, clock).build();
        }
        return audio.requestAudioFocus(focus) != AudioManager.AUDIOFOCUS_REQUEST_FAILED;
    }

    private boolean canFloat() {
        return getPackageManager().hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE);
    }

    private PictureInPictureParams shape() {
        int w = ready ? player.getVideoWidth() : 0, h = ready ? player.getVideoHeight() : 0;
        // O sistema só aceita proporções até 2,39 por 1.
        Rational r = w < 1 || h < 1 ? new Rational(16, 9) : w > 2.38 * h ? new Rational(238, 100)
                : h > 2.38 * w ? new Rational(100, 238) : new Rational(w, h);
        ArrayList<RemoteAction> keys = new ArrayList<>();
        keys.add(action("pause", paused ? "Reproduzir" : "Pausar",
                paused ? android.R.drawable.ic_media_play : android.R.drawable.ic_media_pause, 1));
        if (next) {
            keys.add(action("next", "Próximo episódio", android.R.drawable.ic_media_next, 2));
        }
        PictureInPictureParams.Builder b = new PictureInPictureParams.Builder().setAspectRatio(r).setActions(keys);
        if (Build.VERSION.SDK_INT >= 31) {
            b.setAutoEnterEnabled(ready && !paused);
        }
        return b.build();
    }

    private RemoteAction action(String what, String label, int icon, int code) {
        Intent i = new Intent(getPackageName() + ".CONTROLE").setPackage(getPackageName()).putExtra("do", what);
        return new RemoteAction(Icon.createWithResource(this, icon), label, label, PendingIntent.getBroadcast(this,
                code, i, PendingIntent.FLAG_UPDATE_CURRENT | PendingIntent.FLAG_IMMUTABLE));
    }

    private void shrink() {
        if (!ready || !canFloat()) {
            return;
        }
        try {
            if (enterPictureInPictureMode(shape())) {
                return;
            }
        } catch (RuntimeException e) {
            // Cai no aviso.
        }
        say("O aparelho não deixou abrir o player suspenso");
    }

    @Override
    protected void onUserLeaveHint() {
        super.onUserLeaveHint();
        if (ready && !paused && Build.VERSION.SDK_INT < 31) {
            shrink();
        }
    }

    @Override
    public void onPictureInPictureModeChanged(boolean yes, Configuration c) {
        super.onPictureInPictureModeChanged(yes, c);
        floating = yes;
        words.setTextSize(19 * size / 100f * (yes ? 0.5f : 1));
        if (yes) {
            top.setVisibility(View.GONE);
            bottom.setVisibility(View.GONE);
            said.setVisibility(View.GONE);
            words.setTranslationY(px(24));
        } else {
            show();
            // Fechada no X da janelinha: a tela nunca volta a aparecer.
            clock.postDelayed(() -> {
                if (!visible && !isFinishing()) {
                    leave(1);
                }
            }, 700);
        }
        report();
    }

    // Ajustes do vídeo

    private interface Turn {
        String by(int step);
    }

    private void line(LinearLayout list, String label, Turn turn) {
        LinearLayout l = new LinearLayout(this);
        l.setGravity(Gravity.CENTER_VERTICAL);
        l.setPadding(px(20), px(2), px(12), px(2));
        TextView name = text(15, BONE);
        name.setText(label);
        l.addView(name, new LinearLayout.LayoutParams(0, -2, 1));
        TextView value = text(15, YELLOW);
        value.setGravity(Gravity.CENTER);
        value.setText(turn.by(0));
        LinearLayout.LayoutParams key = new LinearLayout.LayoutParams(px(46), px(46));
        l.addView(new Key("−", "Diminuir " + label, () -> value.setText(turn.by(-1))), key);
        l.addView(value, new LinearLayout.LayoutParams(px(92), -2));
        l.addView(new Key("+", "Aumentar " + label, () -> value.setText(turn.by(1))), key);
        list.addView(l);
    }

    /** O último é "quando eu largar": vinte minutos com o aparelho parado. */
    private static final int[] SLEEP = {0, 15, 30, 45, 60, 90, 120, -1};
    private static final long REST = 20 * 60000L;

    private AlertDialog sheet;

    private void press(LinearLayout list, String label, Runnable run) {
        TextView t = text(15, YELLOW);
        t.setText(label);
        t.setPadding(px(20), px(13), px(20), px(13));
        t.setFocusable(true);
        t.setClickable(true);
        android.util.TypedValue back = new android.util.TypedValue();
        getTheme().resolveAttribute(android.R.attr.selectableItemBackground, back, true);
        t.setBackgroundResource(back.resourceId);
        t.setOnClickListener(v -> {
            feel("tap");
            if (sheet != null) {
                // O resultado aparece na tela do filme, atrás do painel.
                sheet.dismiss();
                sheet = null;
            }
            run.run();
        });
        list.addView(t);
    }

    /** As telas de som e de espelhamento são do próprio sistema. */
    private void speaker() {
        if (Build.VERSION.SDK_INT >= 34 && MediaRouter2.getInstance(this).showSystemOutputSwitcher()) {
            return;
        }
        visit(new Intent(Build.VERSION.SDK_INT >= 29 ? android.provider.Settings.Panel.ACTION_VOLUME
                : android.provider.Settings.ACTION_SOUND_SETTINGS));
    }

    private void visit(Intent i) {
        try {
            startActivity(i);
        } catch (RuntimeException e) {
            say("Este aparelho não tem essa tela");
        }
    }

    private String facing() {
        int now = getRequestedOrientation();
        return now == ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT ? "Em pé"
                : now == ActivityInfo.SCREEN_ORIENTATION_FULL_SENSOR ? "Livre" : "Deitada";
    }

    private void options() {
        if (!ready) {
            return;
        }
        LinearLayout list = new LinearLayout(this);
        list.setOrientation(LinearLayout.VERTICAL);
        line(list, "Velocidade", step -> {
            if (step != 0) {
                speed = Math.round(Math.max(0.5f, Math.min(2, speed + 0.25f * step)) * 100) / 100f;
                pace();
            }
            return String.format(new Locale("pt", "BR"), "%.2f×", speed);
        });
        line(list, "Tamanho da legenda", step -> {
            size = Math.max(50, Math.min(200, size + 10 * step));
            words.setTextSize(19 * size / 100f);
            return size + "%";
        });
        line(list, "Atraso da legenda", step -> {
            delay += 250 * step;
            return String.format(new Locale("pt", "BR"), "%.2f s", delay / 1000f);
        });
        line(list, "Preencher a tela", step -> {
            if (step != 0) {
                fill = !fill;
                fit();
            }
            return fill ? "Sim" : "Não";
        });
        line(list, "Dormir", step -> {
            if (step != 0) {
                int many = SLEEP.length - (motion.exists() ? 0 : 1);
                sleep = (sleep + step + many) % many;
                long now = android.os.SystemClock.elapsedRealtime();
                dozed = false;
                restedAt = now;
                sleepAt = SLEEP[sleep] <= 0 ? 0 : now + SLEEP[sleep] * 60000L;
                mix(fade = 1);
                sense();
            }
            return SLEEP[sleep] == 0 ? "Nunca" : SLEEP[sleep] < 0 ? "Ao largar" : SLEEP[sleep] + " min";
        });
        line(list, "Volume extra", step -> {
            if (step != 0) {
                boost = Math.max(0, Math.min(12, boost + 3 * step));
                effects();
            }
            return boost == 0 ? "Não" : "+" + boost + " dB";
        });
        line(list, "Realçar vozes", step -> {
            if (step != 0) {
                loud = !loud;
                effects();
            }
            return loud ? "Sim" : "Não";
        });
        line(list, "Ler legendas em voz alta", step -> {
            if (step != 0) {
                speaking = !speaking;
                narrate("");
                if (!speaking && narrator != null) {
                    narrator.stop();
                }
            }
            return speaking ? "Sim" : "Não";
        });
        boolean handheld = getResources().getConfiguration().smallestScreenWidthDp < 900
                && !getPackageManager().hasSystemFeature(PackageManager.FEATURE_LEANBACK);
        if (handheld) {
            int[] ways = {ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE, ActivityInfo.SCREEN_ORIENTATION_SENSOR_PORTRAIT,
                    ActivityInfo.SCREEN_ORIENTATION_FULL_SENSOR};
            line(list, "Posição da tela", step -> {
                if (step != 0) {
                    int at = 0;
                    for (int i = 0; i < ways.length; i++) {
                        at = ways[i] == getRequestedOrientation() ? i : at;
                    }
                    setRequestedOrientation(ways[(at + step + ways.length) % ways.length]);
                }
                return facing();
            });
        }
        if (Build.VERSION.SDK_INT >= 29) {
            press(list, "Salvar imagem nas fotos", this::photo);
        }
        press(list, "Escolher caixa de som ou fone", this::speaker);
        if (handheld) {
            press(list, "Espelhar em uma TV", () -> visit(new Intent(android.provider.Settings.ACTION_CAST_SETTINGS)));
        }
        android.widget.ScrollView scroll = new android.widget.ScrollView(this);
        scroll.addView(list);
        sheet = new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert).setTitle("Ajustes do vídeo")
                .setView(scroll).setPositiveButton("Pronto", null)
                .setNeutralButton("Outra fonte", (d, w) -> leave(5)).show();
    }

    /** Mudar a velocidade também começa a tocar, então só vale com o vídeo andando. */
    private void pace() {
        if (!ready || paused) {
            return;
        }
        try {
            player.setPlaybackParams(new PlaybackParams().setSpeed(speed));
        } catch (RuntimeException e) {
            speed = 1;
            say("Este vídeo não aceita mudar a velocidade");
        }
    }

    private int px(float dp) {
        return Math.round(dp * getResources().getDisplayMetrics().density);
    }

    private TextView text(float size, int color) {
        TextView t = new TextView(this);
        t.setTextSize(size);
        t.setTextColor(color);
        return t;
    }

    private LinearLayout row(GradientDrawable.Orientation side) {
        LinearLayout l = new LinearLayout(this);
        l.setGravity(Gravity.CENTER_VERTICAL);
        l.setPadding(px(20), px(10), px(20), px(10));
        l.setBackground(new GradientDrawable(side, new int[] {0xe0060708, 0x00060708}));
        return l;
    }

    private final Runnable hiding = this::hide;

    private void show() {
        if (floating) {
            return;
        }
        top.setVisibility(View.VISIBLE);
        bottom.setVisibility(View.VISIBLE);
        words.setTranslationY(-px(46));
        clock.removeCallbacks(hiding);
        if (ready && !paused) {
            clock.postDelayed(hiding, 3500);
        }
    }

    private void hide() {
        if (!ready || paused) {
            return;
        }
        top.setVisibility(View.GONE);
        bottom.setVisibility(View.GONE);
        words.setTranslationY(0);
        full();
    }

    @SuppressWarnings("deprecation")
    private void full() {
        stage.setSystemUiVisibility(View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_FULLSCREEN
                | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN);
    }

    @Override
    public void onWindowFocusChanged(boolean focus) {
        if (focus) {
            full();
        }
    }

    // Vídeo

    @Override
    public void surfaceCreated(SurfaceHolder holder) {
        if (player == null && !failed) {
            open();
        } else if (player != null) {
            player.setDisplay(holder);
        }
    }

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int w, int h) {
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        if (player != null) {
            player.setDisplay(null);
        }
    }

    private void open() {
        player = new MediaPlayer();
        player.setDisplay(picture.getHolder());
        player.setAudioAttributes(new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_MOVIE).build());
        player.setOnPreparedListener(m -> {
            ready = true;
            steady = 0;
            paintedMs = 0;
            wait.setVisibility(View.GONE);
            card(m.getDuration());
            if (boost > 0 || loud) {
                effects();
            }
            if (position > 0) {
                m.seekTo(position);
            }
            // O vídeo pode ficar pronto com a pessoa já em outro aplicativo.
            if (!visible) {
                paused = true;
            }
            if (!paused && listen(true)) {
                m.start();
                if (speed != 1) {
                    pace();
                }
            } else {
                paused = true;
            }
            face();
            inner();
            fit();
            show();
        });
        player.setOnVideoSizeChangedListener((m, w, h) -> fit());
        player.setOnInfoListener((m, what, extra) -> {
            if (what == MediaPlayer.MEDIA_INFO_BUFFERING_START) {
                wait.setVisibility(View.VISIBLE);
            } else if (what == MediaPlayer.MEDIA_INFO_BUFFERING_END
                    || what == MediaPlayer.MEDIA_INFO_VIDEO_RENDERING_START) {
                wait.setVisibility(View.GONE);
            }
            return false;
        });
        player.setOnCompletionListener(m -> {
            if (!ready) {
                return;
            }
            int all = m.getDuration();
            // Um fluxo que cai também termina aqui, só que longe do fim.
            if (all > 0 && position < all * 0.9 && all - position > 60000) {
                failed = true;
                broken("A conexão caiu", "O ponto onde parou ficou guardado.");
                return;
            }
            position = all;
            leave(2);
        });
        player.setOnTimedTextListener((m, t) -> {
            if (inside >= 0) {
                words.setText(t == null || t.getText() == null ? "" : t.getText().trim());
                narrate(words.getText().toString());
            }
        });
        player.setOnErrorListener((m, what, extra) -> {
            fail();
            return true;
        });
        try {
            Map<String, String> map = new HashMap<>();
            for (String line : headers.split("\n")) {
                int i = line.indexOf(':');
                if (i > 0) {
                    map.put(line.substring(0, i).trim(), line.substring(i + 1).trim());
                }
            }
            player.setDataSource(this, Uri.parse(address), map);
            player.prepareAsync();
            check(map);
        } catch (Exception e) {
            fail();
        }
    }

    /** O MediaPlayer insiste por minutos num link morto. Aqui o erro do servidor aparece logo. */
    private void check(Map<String, String> map) {
        if (torrent || !address.startsWith("http")) {
            return;
        }
        new Thread(() -> {
            boolean dead;
            try {
                HttpURLConnection c = (HttpURLConnection) new URL(address).openConnection();
                c.setConnectTimeout(20000);
                c.setReadTimeout(30000);
                for (Map.Entry<String, String> h : map.entrySet()) {
                    c.setRequestProperty(h.getKey(), h.getValue());
                }
                c.setRequestProperty("Range", "bytes=0-0");
                int code = c.getResponseCode();
                dead = code >= 400 && code != 405 && code != 416 && code != 429;
                c.disconnect();
            } catch (Exception e) {
                dead = true;
            }
            if (dead) {
                // A folga deixa o player vencer, se o servidor recusou só esta checagem.
                clock.postDelayed(() -> {
                    if (!ready) {
                        fail();
                    }
                }, 5000);
            }
        }).start();
    }

    private void fail() {
        if (failed || isFinishing() || isDestroyed()) {
            return;
        }
        failed = true;
        ready = false;
        silence();
        feel("error");
        wait.setVisibility(View.GONE);
        if (player != null) {
            player.release();
            player = null;
        }
        broken("O aparelho não abriu este vídeo", torrent
                ? "O formato pode ser incompatível ou o torrent ficou sem pares. Tente outra fonte."
                : "O formato pode não ser aceito ou a fonte caiu. Tente outra fonte ou outro player.");
    }

    private void broken(String title, String text) {
        if (floating) {
            leave(1);
            return;
        }
        AlertDialog.Builder dialog = new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert)
                .setTitle(title)
                .setMessage(text)
                .setPositiveButton("Outra fonte", (d, w) -> leave(5))
                .setNegativeButton("Voltar", (d, w) -> leave(1))
                .setOnCancelListener(d -> leave(1));
        if (!torrent) {
            dialog.setNeutralButton("Outro app", (d, w) -> other());
        }
        dialog.show();
    }

    private void fit() {
        int w = player == null ? 0 : player.getVideoWidth(), h = player == null ? 0 : player.getVideoHeight();
        int sw = stage.getWidth(), sh = stage.getHeight();
        if (w == 0 || h == 0 || sw == 0 || sh == 0) {
            return;
        }
        double k = fill && !floating ? Math.max((double) sw / w, (double) sh / h)
                : Math.min((double) sw / w, (double) sh / h);
        FrameLayout.LayoutParams p = (FrameLayout.LayoutParams) picture.getLayoutParams();
        int nw = (int) Math.round(w * k), nh = (int) Math.round(h * k);
        if (p.width != nw || p.height != nh) {
            p.width = nw;
            p.height = nh;
            picture.setLayoutParams(p);
        }
    }

    private void toggle() {
        hold(!paused);
    }

    private void hold(boolean yes) {
        quieted = false;
        if (!yes) {
            turned = false;
            dozed = false;
        }
        if (!ready || paused == yes || !yes && !listen(true)) {
            return;
        }
        paused = yes;
        if (yes) {
            player.pause();
            if (narrator != null) {
                narrator.stop();
            }
        } else {
            player.start();
            pace();
        }
        face();
        show();
    }

    private void face() {
        pause.kind = paused ? "play" : "pause";
        pause.invalidate();
        tell();
    }

    private void seek(int to) {
        int all = player.getDuration();
        position = Math.max(0, all > 0 ? Math.min(to, all - 500) : to);
        player.seekTo(position, MediaPlayer.SEEK_CLOSEST);
        tell();
    }

    private void jump(int by) {
        if (ready) {
            feel("tap-leve");
            seek(player.getCurrentPosition() + by);
            say((by < 0 ? "−" : "+") + Math.abs(by) / 1000 + " s");
        }
    }

    private void other() {
        Intent i = new Intent(Intent.ACTION_VIEW).setDataAndType(Uri.parse(address), "video/*");
        i.putExtra("position", position);
        List<String> pairs = new ArrayList<>();
        for (String line : headers.split("\n")) {
            int at = line.indexOf(':');
            if (at > 0) {
                pairs.add(line.substring(0, at).trim());
                pairs.add(line.substring(at + 1).trim());
            }
        }
        if (!pairs.isEmpty()) {
            // O nome que o VLC, o MX Player e o Just Player entendem.
            i.putExtra("headers", pairs.toArray(new String[0]));
        }
        try {
            startActivity(Intent.createChooser(i, "Abrir com"));
            leave(1);
        } catch (RuntimeException e) {
            new AlertDialog.Builder(this).setMessage("Nenhum outro player aceitou este vídeo.")
                    .setPositiveButton("Ok", null).show();
        }
    }

    private void chooseAudio() {
        if (!ready) {
            return;
        }
        List<String> names = new ArrayList<>();
        List<Integer> tracks = new ArrayList<>();
        MediaPlayer.TrackInfo[] all = player.getTrackInfo();
        for (int i = 0; i < all.length; i++) {
            if (all[i].getTrackType() == MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_AUDIO) {
                tracks.add(i);
                names.add("Faixa " + tracks.size() + tongue(all[i]));
            }
        }
        if (tracks.isEmpty()) {
            say("Este vídeo não tem outra faixa de áudio");
            return;
        }
        new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert).setTitle("Faixa de áudio")
                .setItems(names.toArray(new String[0]), (d, i) -> {
                    if (ready) {
                        try {
                            player.selectTrack(tracks.get(i));
                        } catch (RuntimeException e) {
                            say("O aparelho não aceitou esta faixa");
                        }
                    }
                }).show();
    }

    // Legendas

    private static String tongue(MediaPlayer.TrackInfo t) {
        String code = t.getLanguage();
        if (code == null || code.isEmpty() || code.equals("und")) {
            return "";
        }
        return " · " + new Locale(code).getDisplayLanguage(new Locale("pt", "BR"));
    }

    /** As legendas que vêm dentro do próprio vídeo. */
    private List<Integer> tracks(List<String> names) {
        List<Integer> found = new ArrayList<>();
        if (ready) {
            MediaPlayer.TrackInfo[] all = player.getTrackInfo();
            for (int i = 0; i < all.length; i++) {
                if (all[i].getTrackType() == MediaPlayer.TrackInfo.MEDIA_TRACK_TYPE_TIMEDTEXT) {
                    found.add(i);
                    names.add("No vídeo " + found.size() + tongue(all[i]));
                }
            }
        }
        return found;
    }

    private List<String> links(List<String> names) {
        List<String> links = new ArrayList<>();
        for (String line : subtitles.split("\n")) {
            int i = line.lastIndexOf('\t');
            if (i > 0) {
                names.add(line.substring(0, i));
                links.add(line.substring(i + 1));
            }
        }
        return links;
    }

    /** Sem legenda de addon, vale a que o vídeo traz no idioma do aparelho. */
    private void inner() {
        List<Integer> own = tracks(new ArrayList<>());
        int pick = inside;
        if (pick < 0 && chosen < 0) {
            String wanted = Locale.getDefault().getISO3Language();
            for (int i : own) {
                try {
                    if (wanted.equals(new Locale(player.getTrackInfo()[i].getLanguage()).getISO3Language())) {
                        pick = i;
                        break;
                    }
                } catch (RuntimeException e) {
                    // Idioma que o Java não conhece.
                }
            }
        }
        inside = -1;
        if (own.contains(pick)) {
            embed(pick);
        }
    }

    private void embed(int track) {
        try {
            if (inside >= 0) {
                player.deselectTrack(inside);
            }
            inside = -1;
            if (track >= 0) {
                player.selectTrack(track);
                inside = track;
            }
        } catch (RuntimeException e) {
            say("O aparelho não abriu esta legenda");
        }
    }

    private void chooseSubtitle() {
        List<String> names = new ArrayList<>();
        names.add("Sem legenda");
        List<Integer> own = tracks(names);
        List<String> links = links(names);
        if (names.size() == 1) {
            names.set(0, "Nenhuma legenda no vídeo nem nos seus addons");
        }
        int now = inside >= 0 ? own.indexOf(inside) + 1 : chosen >= 0 ? own.size() + chosen + 1 : 0;
        new AlertDialog.Builder(this, android.R.style.Theme_DeviceDefault_Dialog_Alert).setTitle("Legendas")
                .setSingleChoiceItems(names.toArray(new String[0]), now, (d, i) -> {
                    d.dismiss();
                    request++;
                    cues.clear();
                    words.setText("");
                    chosen = i > own.size() ? i - 1 - own.size() : -1;
                    embed(i > 0 && i <= own.size() ? own.get(i - 1) : -1);
                    if (chosen >= 0) {
                        load(links.get(chosen), request);
                    }
                }).show();
    }

    private void load(String link, int id) {
        new Thread(() -> {
            List<Cue> found = new ArrayList<>();
            try {
                java.net.URLConnection c = new URL(link).openConnection();
                c.setConnectTimeout(15000);
                c.setReadTimeout(15000);
                try (InputStream in = c.getInputStream()) {
                    ByteArrayOutputStream out = new ByteArrayOutputStream();
                    byte[] part = new byte[16384];
                    for (int n; (n = in.read(part)) > 0 && out.size() < 6000000;) {
                        out.write(part, 0, n);
                    }
                    found = parse(decode(out.toByteArray()));
                }
            } catch (Exception e) {
                // Sem legenda o filme continua. O aviso aparece logo abaixo.
            }
            List<Cue> result = found;
            clock.post(() -> {
                if (id != request || isFinishing()) {
                    return;
                }
                cues.addAll(result);
                if (result.isEmpty()) {
                    chosen = -1;
                    android.widget.Toast.makeText(this, "Não foi possível abrir essa legenda.",
                            android.widget.Toast.LENGTH_LONG).show();
                }
            });
        }).start();
    }

    private static String decode(byte[] data) {
        try {
            return StandardCharsets.UTF_8.newDecoder().decode(ByteBuffer.wrap(data)).toString();
        } catch (CharacterCodingException e) {
            return new String(data, Charset.forName("windows-1252"));
        }
    }

    private static final Pattern TIME = Pattern.compile(
            "(?:(\\d+):)?(\\d+):(\\d+)[.,](\\d{1,3})\\s*-->\\s*(?:(\\d+):)?(\\d+):(\\d+)[.,](\\d{1,3}).*");

    private static int millis(Matcher m, int g) {
        int h = m.group(g) == null ? 0 : Integer.parseInt(m.group(g));
        String part = (m.group(g + 3) + "00").substring(0, 3);
        return ((h * 60 + Integer.parseInt(m.group(g + 1))) * 60 + Integer.parseInt(m.group(g + 2))) * 1000
                + Integer.parseInt(part);
    }

    /** SRT e WebVTT: os dois são blocos separados por linha vazia com uma linha de tempos. */
    private static List<Cue> parse(String file) {
        List<Cue> list = new ArrayList<>();
        if (file.contains("Dialogue:")) {
            return styled(file);
        }
        for (String block : file.replace("\r\n", "\n").replace('\r', '\n').split("\n\\s*\n")) {
            Cue cue = null;
            StringBuilder s = new StringBuilder();
            for (String line : block.split("\n")) {
                if (cue == null) {
                    Matcher m = TIME.matcher(line.trim());
                    if (m.matches()) {
                        cue = new Cue();
                        cue.from = millis(m, 1);
                        cue.to = millis(m, 5);
                    }
                } else {
                    s.append(s.length() > 0 ? "\n" : "").append(line.replaceAll("<[^>]*>|\\{\\\\[^}]*\\}", ""));
                }
            }
            if (cue != null) {
                cue.text = s.toString().trim();
                list.add(cue);
            }
        }
        return list;
    }

    private static final Pattern MOMENT = Pattern.compile("(\\d+):(\\d+):(\\d+)[.](\\d{1,3})");

    private static int moment(String text) {
        Matcher m = MOMENT.matcher(text.trim());
        return m.matches() ? millis(m, 1) : -1;
    }

    /** SSA e ASS: só o texto. Posição, cor e animação ficam de fora. */
    private static List<Cue> styled(String file) {
        List<Cue> list = new ArrayList<>();
        for (String line : file.split("\r?\n")) {
            String[] f = line.startsWith("Dialogue:") ? line.split(",", 10) : new String[0];
            if (f.length < 10) {
                continue;
            }
            Cue cue = new Cue();
            cue.from = moment(f[1]);
            cue.to = moment(f[2]);
            cue.text = f[9].replaceAll("\\{[^}]*\\}", "").replace("\\N", "\n").replace("\\n", "\n")
                    .replace("\\h", " ").trim();
            if (cue.from >= 0 && cue.to > cue.from) {
                list.add(cue);
            }
        }
        return list;
    }

    // Relógio

    private final Runnable tick = new Runnable() {
        private int count;

        @Override
        public void run() {
            if (ready) {
                int now = player.getCurrentPosition();
                if (player.isPlaying() || paused) {
                    position = now;
                }
                if (!dragging) {
                    int all = player.getDuration();
                    bar.setProgress(all > 0 ? (int) (1000L * now / all) : 0);
                    time(now);
                }
                if (inside < 0) {
                    String line = "";
                    int at = now - delay;
                    for (Cue c : cues) {
                        if (c.from <= at && at < c.to) {
                            line = c.text;
                        }
                    }
                    if (!line.contentEquals(words.getText())) {
                        words.setText(line);
                        narrate(line);
                    }
                }
                sleeping();
            }
            if (++count % 10 == 0) {
                report();
                if (torrent && top.getVisibility() == View.VISIBLE) {
                    downloadStatus();
                }
                // O catálogo pediu para fechar, por exemplo ao abrir outro filme.
                if (new File(progress.getPath() + ".fim").exists()) {
                    leave(1);
                    return;
                }
                if (ready && !paused && count % 100 == 0) {
                    tell();
                    cadence();
                }
            }
            clock.postDelayed(this, 100);
        }
    };

    /** Nos últimos trinta segundos o som vai sumindo, em vez de cortar. */
    private void sleeping() {
        long now = android.os.SystemClock.elapsedRealtime(), left = Long.MAX_VALUE;
        if (sleepAt > 0) {
            left = sleepAt - now;
        } else if (SLEEP[sleep] < 0 && !paused) {
            left = REST - Math.min(motion.still(), now - restedAt);
        }
        if (paused && SLEEP[sleep] < 0) {
            restedAt = now;
        }
        if (left <= 0) {
            doze();
        } else if (left < 30000 && !paused) {
            mix(fade = left / 30000f);
            fading = true;
        } else if (fading) {
            fading = false;
            mix(fade = 1);
        }
    }

    private boolean fading;

    private void time(int now) {
        times.setText(clock(now) + " / " + (player.getDuration() > 0 ? clock(player.getDuration()) : "–:––"));
    }

    private static String clock(int ms) {
        int s = ms / 1000;
        return s >= 3600 ? String.format(Locale.ROOT, "%d:%02d:%02d", s / 3600, s / 60 % 60, s % 60)
                : String.format(Locale.ROOT, "%d:%02d", s / 60, s % 60);
    }

    /** O catálogo grava o estado da transferência no diretório privado do app. */
    private void downloadStatus() {
        File status = new File(progress.getPath() + ".baixando");
        try {
            String value = new String(java.nio.file.Files.readAllBytes(status.toPath()), StandardCharsets.UTF_8);
            if (value.length() > 1) {
                download.setText(value.substring(1));
                download.setEnabled(value.charAt(0) == '1');
            }
        } catch (java.io.IOException ignored) {
            // A primeira atualização pode chegar depois de a tela abrir.
        }
    }

    /** O Rust lê este arquivo para guardar onde o filme parou e saber quando a tela fechou. */
    private void report() {
        int all = ready ? player.getDuration() : 0;
        File next = new File(progress.getPath() + ".novo");
        try (FileOutputStream out = new FileOutputStream(next)) {
            out.write((position / 1000 + " " + Math.max(0, all) / 1000 + " " + (paused ? 1 : 0) + " " + (ready ? 1 : 0)
                    + " " + end + " " + (floating ? 1 : 0) + " " + downloadClicks).getBytes(StandardCharsets.UTF_8));
        } catch (java.io.IOException e) {
            return;
        }
        next.renameTo(progress);
    }

    @Override
    protected void onResume() {
        super.onResume();
        visible = true;
        if (motion != null) {
            sense();
        }
    }

    @Override
    protected void onPause() {
        super.onPause();
        if (started) {
            report();
        }
    }

    @Override
    protected void onStop() {
        super.onStop();
        visible = false;
        if (!started) {
            return;
        }
        motion.stop();
        boolean lit = ((PowerManager) getSystemService(POWER_SERVICE)).isInteractive();
        if (floating && lit && !isFinishing()) {
            leave(1);
            return;
        }
        hold(true);
        report();
    }

    @Override
    protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        state.putInt("position", position);
        state.putInt("chosen", chosen);
        state.putInt("inside", inside);
        state.putBoolean("paused", paused);
        state.putFloat("speed", speed);
        state.putInt("delay", delay);
        state.putInt("size", size);
        state.putBoolean("fill", fill);
        state.putInt("boost", boost);
        state.putBoolean("loud", loud);
        state.putBoolean("speaking", speaking);
        state.putInt("downloadClicks", downloadClicks);
    }

    @Override
    public void finish() {
        if (started) {
            if (end == 0) {
                end = 1;
            }
            report();
        }
        super.finish();
    }

    @Override
    protected void onDestroy() {
        clock.removeCallbacksAndMessages(null);
        if (started) {
            report();
            unregisterReceiver(orders);
            listen(false);
            session.release();
            session = null;
            motion.stop();
            if (narrator != null) {
                narrator.shutdown();
                narrator = null;
            }
        }
        silence();
        ready = false;
        if (player != null) {
            player.release();
            player = null;
        }
        super.onDestroy();
    }
}
