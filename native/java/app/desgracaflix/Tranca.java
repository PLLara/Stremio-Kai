package app.desgracaflix;

import android.app.Activity;
import android.app.KeyguardManager;
import android.content.Intent;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.os.Build;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.view.Gravity;
import android.widget.Button;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Pede a digital, o rosto ou a senha do aparelho. Quem confere é o Android; aqui só chega sim ou não. */
public class Tranca extends Activity {
    private CancellationSignal stop;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        Nativo.hide(this, true);
        float dp = getResources().getDisplayMetrics().density;
        LinearLayout all = new LinearLayout(this);
        all.setOrientation(LinearLayout.VERTICAL);
        all.setGravity(Gravity.CENTER);
        all.setBackgroundColor(0xff0c0e10);
        ImageView mark = new ImageView(this);
        mark.setImageResource(getApplicationInfo().icon);
        all.addView(mark, new LinearLayout.LayoutParams(Math.round(132 * dp), Math.round(132 * dp)));
        TextView text = new TextView(this);
        text.setText("A locadora está trancada.");
        text.setTextColor(0xffefe4cf);
        text.setTextSize(20);
        text.setPadding(0, Math.round(18 * dp), 0, Math.round(18 * dp));
        all.addView(text, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT));
        Button open = new Button(this);
        open.setText("Desbloquear");
        open.setTextColor(0xff16130d);
        open.setBackgroundTintList(android.content.res.ColorStateList.valueOf(0xfff4d03f));
        open.setAllCaps(false);
        open.setTextSize(17);
        open.setPadding(Math.round(30 * dp), 0, Math.round(30 * dp), 0);
        open.setOnClickListener(v -> ask());
        all.addView(open, new LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT));
        setContentView(all);
        ask();
    }

    @SuppressWarnings("deprecation")
    private void ask() {
        KeyguardManager guard = getSystemService(KeyguardManager.class);
        if (!guard.isDeviceSecure()) {
            // A pessoa tirou a senha do aparelho. Sem ela não há o que conferir.
            pass();
            return;
        }
        if (Build.VERSION.SDK_INT < 29) {
            Intent i = guard.createConfirmDeviceCredentialIntent("DESGRAÇAFLIX", "Destrave a locadora");
            startActivityForResult(i, 1);
            return;
        }
        if (stop != null) {
            stop.cancel();
        }
        stop = new CancellationSignal();
        BiometricPrompt.Builder b = new BiometricPrompt.Builder(this).setTitle("Destrave a locadora");
        if (Build.VERSION.SDK_INT >= 30) {
            b.setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_WEAK
                    | BiometricManager.Authenticators.DEVICE_CREDENTIAL);
        } else {
            b.setDeviceCredentialAllowed(true);
        }
        b.build().authenticate(stop, getMainExecutor(), new BiometricPrompt.AuthenticationCallback() {
            @Override
            public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult r) {
                pass();
            }
        });
    }

    private void pass() {
        Inicio.open = true;
        finish();
        overridePendingTransition(0, 0);
    }

    @Override
    protected void onActivityResult(int code, int result, Intent data) {
        if (result == RESULT_OK) {
            pass();
        }
    }

    @Override
    public void onBackPressed() {
        moveTaskToBack(true);
    }

    @Override
    protected void onDestroy() {
        if (stop != null) {
            stop.cancel();
        }
        super.onDestroy();
    }
}
