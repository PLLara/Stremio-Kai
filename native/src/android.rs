//! Entrada do aplicativo no Android e as poucas coisas que só o sistema dele faz.
use crate::lugar;
use jni::{
    JNIEnv, JavaVM,
    objects::{JClass, JObject, JString, JValue},
};
use slint::android::AndroidApp;
use std::{path::Path, sync::OnceLock};

static APP: OnceLock<AndroidApp> = OnceLock::new();

// A referência global do verificador é do aplicativo, para a Activity poder ser destruída.
#[unsafe(no_mangle)]
extern "system" fn Java_app_desgracaflix_Inicio_iniciarTls<'a>(
    mut env: jni22::EnvUnowned<'a>,
    _: jni22::objects::JClass<'a>,
    context: jni22::objects::JObject<'a>,
) {
    env.with_env(|env| rustls_platform_verifier::android::init_with_env(env, context))
        .resolve::<jni22::errors::ThrowRuntimeExAndDefault>();
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    let Some(data) = app.internal_data_path() else {
        return;
    };
    let videos = app.external_data_path().unwrap_or_else(|| data.clone());
    let _ = lugar::GIVEN.set((data, videos.join("Movies")));
    let _ = APP.set(app.clone());
    slint::android::init(app).unwrap();
    let _ = i_slint_backend_android_activity::ON_LOST_ARROW.set(|key| {
        let text = slint::SharedString::from(key);
        crate::with_app(move |app| {
            if let Some(way) = crate::foco::way(&text) {
                crate::foco::go(app, way);
            }
        });
    });
    if let Err(error) = crate::run() {
        eprintln!("Falha ao abrir: {error}");
    }
    // O Android mantém o processo depois de fechar a tela, mas o Slint só começa uma vez em cada um.
    // Sai direto: os fios de desenho do sistema ainda estão vivos e não aceitam a limpeza normal.
    unsafe extern "C" {
        fn _exit(code: i32) -> !;
    }
    unsafe { _exit(0) }
}

/// Chama o sistema com a tela do aplicativo. Um erro do Java vira `None` e não derruba nada.
fn with<T>(f: impl FnOnce(&mut JNIEnv, &JObject) -> jni::errors::Result<T>) -> Option<T> {
    let app = APP.get()?;
    // SAFETY: o android-activity guarda a máquina virtual e a tela enquanto `app` existe.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.ok()?;
    let screen = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let mut env = vm.attach_current_thread().ok()?;
    let result = f(&mut env, &screen);
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    result.ok()
}
/// Abre o vídeo na tela de player do próprio aplicativo (`java/app/desgracaflix/Tela.java`).
pub fn play(video: &str) -> bool {
    with(|env, screen| {
        let video = env.new_string(video)?;
        env.call_method(
            screen,
            "tocar",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&video)],
        )?;
        Ok(())
    })
    .is_some()
}
fn ask(name: &str) -> bool {
    with(|env, screen| env.call_method(screen, name, "()Z", &[])?.z()).unwrap_or(false)
}
/// Televisão: sem toque, com controle remoto.
pub fn tv() -> bool {
    ask("tv")
}
/// A tela principal está à vista.
pub fn visible() -> bool {
    ask("visivel")
}
/// O link que abriu o aplicativo.
pub fn arrival() -> String {
    with(|env, screen| {
        let text = env
            .call_method(screen, "chegada", "()Ljava/lang/String;", &[])?
            .l()?;
        Ok(env.get_string(&text.into())?.into())
    })
    .unwrap_or_default()
}
/// Um pedido por nome ao aparelho. A lista está em `java/app/desgracaflix/Nativo.java`.
pub fn request(what: &str, arg: &str) -> String {
    with(|env, screen| {
        let (what, arg) = (env.new_string(what)?, env.new_string(arg)?);
        let said = env
            .call_method(
                screen,
                "pedir",
                "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                &[JValue::Object(&what), JValue::Object(&arg)],
            )?
            .l()?;
        Ok(env.get_string(&said.into())?.into())
    })
    .unwrap_or_default()
}
/// O desenho de cada batida está em `Tato.java`.
pub fn haptic(cue: &str) {
    if !cue.starts_with("type") || cue == "type-enter" {
        request("vibrar", cue);
    }
}
#[unsafe(no_mangle)]
extern "system" fn Java_app_desgracaflix_Inicio_aconteceu(
    mut env: JNIEnv,
    _: JClass,
    what: JString,
    value: JString,
) {
    let mut text = |s: &JString| env.get_string(s).map(String::from).unwrap_or_default();
    let (what, value) = (text(&what), text(&value));
    crate::post(crate::Event::Native(what, value));
}
#[unsafe(no_mangle)]
extern "system" fn Java_app_desgracaflix_Inicio_mexeu(_: JNIEnv, _: JClass, x: f32, y: f32) {
    crate::with_app(move |app| crate::nativo::tilted(app, x, y));
}
/// O aviso fixo troca o andamento pelo motivo da espera.
pub fn waiting(why: &str) {
    progress(why, 101);
}
/// Aviso fixo com o andamento. `None` tira.
pub fn downloading(percent: Option<u32>) {
    let n = percent.map_or(-1, |n| n as i32);
    let text = if n > 0 {
        format!("{n}%")
    } else {
        "Preparando…".into()
    };
    progress(&text, n);
}
fn progress(text: &str, n: i32) {
    with(|env, screen| {
        let text = env.new_string(text)?;
        env.call_method(
            screen,
            "baixando",
            "(Ljava/lang/String;I)V",
            &[JValue::Object(&text), JValue::Int(n)],
        )?;
        Ok(())
    });
}
pub fn notify(title: &str, text: &str) -> bool {
    with(|env, screen| {
        let (title, text) = (env.new_string(title)?, env.new_string(text)?);
        env.call_method(
            screen,
            "avisar",
            "(Ljava/lang/String;Ljava/lang/String;)Z",
            &[JValue::Object(&title), JValue::Object(&text)],
        )?
        .z()
    })
    .unwrap_or(false)
}
pub fn free_space(folder: &Path) -> Option<u64> {
    with(|env, screen| {
        let folder = env.new_string(folder.to_string_lossy())?;
        env.call_method(
            screen,
            "livre",
            "(Ljava/lang/String;)J",
            &[JValue::Object(&folder)],
        )?
        .j()
    })
    .filter(|n| *n > 0)
    .map(|n| n as u64)
}
/// Um link que outro aplicativo mandou com este já aberto.
#[unsafe(no_mangle)]
extern "system" fn Java_app_desgracaflix_Inicio_chegou(mut env: JNIEnv, _: JClass, link: JString) {
    if let Ok(link) = env.get_string(&link) {
        crate::post(crate::Event::Arg(link.into()));
    }
}
/// Entrega um endereço a outro aplicativo. Falso quando nenhum aceita.
pub fn open(address: &str) -> bool {
    with(|env, screen| {
        let address = env.new_string(address)?;
        env.call_method(
            screen,
            "abrir",
            "(Ljava/lang/String;)Z",
            &[JValue::Object(&address)],
        )?
        .z()
    })
    .unwrap_or(false)
}
