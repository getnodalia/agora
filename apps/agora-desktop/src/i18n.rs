//! Interface text in English, Spanish and the other languages of the Nodalia suite.
//!
//! The source is written in English, through [`tr`]; Spanish comes from [`SPANISH`] and every other
//! language from `i18n/<code>.tsv` (English, a tab, the translation). Tests read every `tr("…")` in
//! `src/` and fail when one has no Spanish entry or a catalog lacks it, so a new string cannot ship
//! untranslated. Text with a value in it uses `{}` placeholders filled by [`trf`].

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Lang {
    Es,
    En,
    Ar,
    Bg,
    Bs,
    Cs,
    Da,
    De,
    Fi,
    Fr,
    He,
    Hu,
    Id,
    It,
    Ja,
    Ka,
    Ko,
    Nb,
    Nl,
    Pl,
    PtBr,
    Ro,
    Ru,
    Sr,
    Sv,
    Tr,
    Uk,
    Vi,
    ZhHans,
    ZhHant,
}

impl Lang {
    /// Every language, in the order the preferences list them. The first is the initial one.
    pub const ALL: [Lang; 30] = [
        Lang::Es,
        Lang::En,
        Lang::Ar,
        Lang::Bg,
        Lang::Bs,
        Lang::Cs,
        Lang::Da,
        Lang::De,
        Lang::Fi,
        Lang::Fr,
        Lang::He,
        Lang::Hu,
        Lang::Id,
        Lang::It,
        Lang::Ja,
        Lang::Ka,
        Lang::Ko,
        Lang::Nb,
        Lang::Nl,
        Lang::Pl,
        Lang::PtBr,
        Lang::Ro,
        Lang::Ru,
        Lang::Sr,
        Lang::Sv,
        Lang::Tr,
        Lang::Uk,
        Lang::Vi,
        Lang::ZhHans,
        Lang::ZhHant,
    ];

    /// The system language when the app has it, English otherwise. macOS and Windows keep the
    /// language in their own settings (an app opened from the Dock has no `LANG`), so ask them;
    /// Linux and the BSDs say it in the environment.
    pub fn system() -> Lang {
        system_tag().map_or(Lang::En, |tag| from_tag(&tag))
    }

    /// The language's own name.
    pub fn name(self) -> &'static str {
        match self {
            Lang::Es => "Español",
            Lang::En => "English",
            Lang::Ar => "العربية",
            Lang::Bg => "Български",
            Lang::Bs => "Bosanski",
            Lang::Cs => "Čeština",
            Lang::Da => "Dansk",
            Lang::De => "Deutsch",
            Lang::Fi => "Suomi",
            Lang::Fr => "Français",
            Lang::He => "עברית",
            Lang::Hu => "Magyar",
            Lang::Id => "Bahasa Indonesia",
            Lang::It => "Italiano",
            Lang::Ja => "日本語",
            Lang::Ka => "ქართული",
            Lang::Ko => "한국어",
            Lang::Nb => "Norsk bokmål",
            Lang::Nl => "Nederlands",
            Lang::Pl => "Polski",
            Lang::PtBr => "Português (Brasil)",
            Lang::Ro => "Română",
            Lang::Ru => "Русский",
            Lang::Sr => "Српски",
            Lang::Sv => "Svenska",
            Lang::Tr => "Türkçe",
            Lang::Uk => "Українська",
            Lang::Vi => "Tiếng Việt",
            Lang::ZhHans => "简体中文",
            Lang::ZhHant => "繁體中文",
        }
    }

    /// The code the shared Nodalia crates use (`pt-br`, `zh-hans`).
    pub fn code(self) -> &'static str {
        match self {
            Lang::Es => "es",
            Lang::En => "en",
            Lang::Ar => "ar",
            Lang::Bg => "bg",
            Lang::Bs => "bs",
            Lang::Cs => "cs",
            Lang::Da => "da",
            Lang::De => "de",
            Lang::Fi => "fi",
            Lang::Fr => "fr",
            Lang::He => "he",
            Lang::Hu => "hu",
            Lang::Id => "id",
            Lang::It => "it",
            Lang::Ja => "ja",
            Lang::Ka => "ka",
            Lang::Ko => "ko",
            Lang::Nb => "nb",
            Lang::Nl => "nl",
            Lang::Pl => "pl",
            Lang::PtBr => "pt-br",
            Lang::Ro => "ro",
            Lang::Ru => "ru",
            Lang::Sr => "sr",
            Lang::Sv => "sv",
            Lang::Tr => "tr",
            Lang::Uk => "uk",
            Lang::Vi => "vi",
            Lang::ZhHans => "zh-hans",
            Lang::ZhHant => "zh-hant",
        }
    }

    /// The catalog of a language that has one: English is the source and Spanish is [`SPANISH`].
    fn catalog_text(self) -> &'static str {
        match self {
            Lang::Es | Lang::En => "",
            Lang::Ar => include_str!("i18n/ar.tsv"),
            Lang::Bg => include_str!("i18n/bg.tsv"),
            Lang::Bs => include_str!("i18n/bs.tsv"),
            Lang::Cs => include_str!("i18n/cs.tsv"),
            Lang::Da => include_str!("i18n/da.tsv"),
            Lang::De => include_str!("i18n/de.tsv"),
            Lang::Fi => include_str!("i18n/fi.tsv"),
            Lang::Fr => include_str!("i18n/fr.tsv"),
            Lang::He => include_str!("i18n/he.tsv"),
            Lang::Hu => include_str!("i18n/hu.tsv"),
            Lang::Id => include_str!("i18n/id.tsv"),
            Lang::It => include_str!("i18n/it.tsv"),
            Lang::Ja => include_str!("i18n/ja.tsv"),
            Lang::Ka => include_str!("i18n/ka.tsv"),
            Lang::Ko => include_str!("i18n/ko.tsv"),
            Lang::Nb => include_str!("i18n/nb.tsv"),
            Lang::Nl => include_str!("i18n/nl.tsv"),
            Lang::Pl => include_str!("i18n/pl.tsv"),
            Lang::PtBr => include_str!("i18n/pt-br.tsv"),
            Lang::Ro => include_str!("i18n/ro.tsv"),
            Lang::Ru => include_str!("i18n/ru.tsv"),
            Lang::Sr => include_str!("i18n/sr.tsv"),
            Lang::Sv => include_str!("i18n/sv.tsv"),
            Lang::Tr => include_str!("i18n/tr.tsv"),
            Lang::Uk => include_str!("i18n/uk.tsv"),
            Lang::Vi => include_str!("i18n/vi.tsv"),
            Lang::ZhHans => include_str!("i18n/zh-hans.tsv"),
            Lang::ZhHant => include_str!("i18n/zh-hant.tsv"),
        }
    }
}

/// The language a locale tag (`de`, `pt_BR.UTF-8`, `zh-Hant-TW`) names; English when the app has none.
fn from_tag(tag: &str) -> Lang {
    let tag = tag.split(':').next().unwrap_or_default();
    if is_spanish(tag) {
        return Lang::Es;
    }
    let tag = tag.trim().to_ascii_lowercase();
    let mut parts = tag.split(['-', '_', '.', '@']);
    match parts.next().unwrap_or_default() {
        "ar" => Lang::Ar,
        "bg" => Lang::Bg,
        "bs" => Lang::Bs,
        "cs" => Lang::Cs,
        "da" => Lang::Da,
        "de" => Lang::De,
        "fi" => Lang::Fi,
        "fr" => Lang::Fr,
        "hu" => Lang::Hu,
        "it" => Lang::It,
        "ja" => Lang::Ja,
        "ka" => Lang::Ka,
        "ko" => Lang::Ko,
        "nl" => Lang::Nl,
        "pl" => Lang::Pl,
        "ro" => Lang::Ro,
        "ru" => Lang::Ru,
        "sr" => Lang::Sr,
        "sv" => Lang::Sv,
        "tr" => Lang::Tr,
        "uk" => Lang::Uk,
        "vi" => Lang::Vi,
        "nb" | "nn" | "no" => Lang::Nb,
        "he" | "iw" => Lang::He,
        "id" | "in" => Lang::Id,
        "pt" => Lang::PtBr,
        "zh" => {
            let rest: Vec<&str> = parts.collect();
            let has = |t: &str| rest.contains(&t);
            if has("hant") || (!has("hans") && (has("tw") || has("hk") || has("mo"))) {
                Lang::ZhHant
            } else {
                Lang::ZhHans
            }
        }
        _ => Lang::En,
    }
}

fn system_tag() -> Option<String> {
    let platform = || sys_locale::get_locale().filter(|tag| !tag.is_empty() && tag.len() <= 64);
    if cfg!(any(target_os = "macos", target_os = "windows")) {
        return platform();
    }
    ["LC_ALL", "LC_MESSAGES", "LANG", "LANGUAGE"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .find(|v| !v.is_empty())
        .or_else(platform)
}

/// Whether a locale tag (`es`, `es-ES`, `es_MX.UTF-8`, `es-419`) names Spanish.
fn is_spanish(tag: &str) -> bool {
    let tag = tag.trim().to_ascii_lowercase();
    tag.strip_prefix("es")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['-', '_', '.', '@']))
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set(lang: Lang) {
    let index = Lang::ALL.iter().position(|&l| l == lang).unwrap_or(0);
    CURRENT.store(u8::try_from(index).unwrap_or(0), Ordering::Relaxed);
}

pub fn current() -> Lang {
    let index = usize::from(CURRENT.load(Ordering::Relaxed));
    Lang::ALL.get(index).copied().unwrap_or(Lang::Es)
}

/// A catalog's rows, read once.
fn catalog(lang: Lang) -> &'static HashMap<&'static str, &'static str> {
    static CATALOGS: [OnceLock<HashMap<&str, &str>>; Lang::ALL.len()] =
        [const { OnceLock::new() }; Lang::ALL.len()];
    static EMPTY: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    let index = Lang::ALL.iter().position(|&l| l == lang).unwrap_or(0);
    CATALOGS
        .get(index)
        .unwrap_or(&EMPTY)
        .get_or_init(|| rows(lang.catalog_text()))
}

fn rows(text: &'static str) -> HashMap<&'static str, &'static str> {
    text.lines().filter_map(|l| l.split_once('\t')).collect()
}

/// The text in the current language.
pub fn tr(english: &'static str) -> &'static str {
    if current() == Lang::En {
        return english;
    }
    lookup(english).unwrap_or(english)
}

/// The Spanish for an English text that is only known at run time, such as a server's message.
fn lookup(english: &str) -> Option<&'static str> {
    match current() {
        Lang::En => None,
        Lang::Es => SPANISH
            .binary_search_by(|(en, _)| (*en).cmp(english))
            .ok()
            .and_then(|i| SPANISH.get(i))
            .map(|(_, es)| *es),
        other => catalog(other).get(english).copied(),
    }
}

/// What to tell a person about a failed request, in their language and in plain words: what
/// went wrong and, where there is one, what to do. The server's own message is kept when it
/// says something specific and has a translation (or the interface is English).
pub fn explain(error: &agora_client::ClientError) -> String {
    use agora_client::ClientError as E;
    use agora_protocol::ErrorCode as C;
    let english = current() == Lang::En;
    match error {
        E::Api { error, .. } => {
            if !english {
                if let Some(es) = lookup(&error.message) {
                    return es.to_owned();
                }
            }
            let general = match error.code {
                C::Forbidden => tr("You are not allowed to do that."),
                C::NotFound => tr("That no longer exists, or you cannot see it."),
                C::Unauthenticated => tr("Your session ended. Sign in again."),
                C::RateLimited => tr("Too many requests. Wait a moment and try again."),
                C::Conflict => tr("That already exists."),
                C::RegistrationClosed => tr("This server does not accept new accounts."),
                C::Invalid => tr("That is not valid."),
                _ => "",
            };
            match (english, general.is_empty()) {
                (true, _) | (_, true) => error.message.clone(),
                (false, false) if matches!(error.code, C::Invalid | C::Conflict) => {
                    format!("{general} ({})", error.message)
                }
                (false, false) => general.to_owned(),
            }
        }
        E::Network(_) => tr("Cannot reach the server. Check the address and your connection.").to_owned(),
        E::InvalidUrl(_) => tr("The server address is not valid.").to_owned(),
        E::Decode(_) => tr("The server answered something unexpected. Is it running a compatible version of Ágora?").to_owned(),
        E::Encryption(detail) => trf("Encryption failed: {}", &[detail]),
        E::Local(detail) => detail.clone(),
    }
}

/// [`tr`] with each `{}` replaced, in order, by `args`.
pub fn trf(english: &'static str, args: &[&str]) -> String {
    let mut out = String::new();
    let mut rest = tr(english);
    for arg in args {
        match rest.split_once("{}") {
            Some((before, after)) => {
                out.push_str(before);
                out.push_str(arg);
                rest = after;
            }
            None => break,
        }
    }
    out.push_str(rest);
    out
}

/// English → Spanish, sorted by the English text (the lookup is a binary search).
const SPANISH: &[(&str, &str)] = &[
    ("(edited)", "(editado)"),
    ("1 earlier message was encrypted before this device joined.", "1 mensaje anterior se cifró antes de que este dispositivo se uniera."),
    ("1 hour", "1 hora"),
    ("1 member", "1 miembro"),
    ("1 new message", "1 mensaje nuevo"),
    ("1 person in the call", "1 persona en la llamada"),
    ("1 person voted", "Ha votado 1 persona"),
    ("1 reply", "1 respuesta"),
    ("30 minutes", "30 minutos"),
    ("A new message", "Un mensaje nuevo"),
    ("A voice message lasts ten minutes at most.", "Un mensaje de voz dura diez minutos como máximo."),
    ("About you", "Sobre ti"),
    ("About Ágora", "Acerca de Ágora"),
    ("Accent, typefaces, icons and window controls come from the Nodalia Design Language.", "Acento, tipografías, iconos y controles de ventana vienen del Nodalia Design Language."),
    ("Account", "Cuenta"),
    ("Actions", "Acciones"),
    ("Add", "Añadir"),
    ("Add a reaction", "Añadir una reacción"),
    ("Add an emoji", "Añadir un emoji"),
    ("Add an integration", "Añadir una integración"),
    ("Add to the message", "Añadir al mensaje"),
    ("Address", "Dirección"),
    ("Admin", "Administrador"),
    ("Alerts from your servers and services.", "Alertas de tus servidores y servicios."),
    ("All conversations", "Todas las conversaciones"),
    ("All messages", "Todos los mensajes"),
    ("Another app", "Otra app"),
    ("Another app or script", "Otra app o script"),
    ("Answer {}", "Respuesta {}"),
    ("Answers", "Respuestas"),
    ("Any app that can send a signed web request.", "Cualquier app que pueda enviar una petición web firmada."),
    ("Anyone can create an account.", "Cualquiera puede crear una cuenta."),
    ("Anything that can send a signed web request: a build server, monitoring, or your own script.", "Cualquier cosa que pueda enviar una petición web firmada: un servidor de compilación, una monitorización o tu propio script."),
    ("Anything you run yourself, from a cron job to a shell.", "Lo que ejecutes tú, desde una tarea programada hasta una terminal."),
    ("Anything your team should know about you", "Lo que tu equipo debería saber de ti"),
    ("Appearance", "Apariencia"),
    ("Archive channel", "Archivar canal"),
    ("Archived", "Archivado"),
    ("At least {} characters.", "Al menos {} caracteres."),
    ("Attach", "Adjuntar"),
    ("Automatic", "Automático"),
    ("Back", "Atrás"),
    ("Back to sign in", "Volver a iniciar sesión"),
    ("Bring channel back", "Recuperar canal"),
    ("Build or check", "Compilación o comprobación"),
    ("Build server", "Servidor de compilación"),
    ("Builds", "Compilaciones"),
    ("Builds and deployments: started, passed, failed.", "Compilaciones y despliegues: iniciados, correctos, fallidos."),
    ("Calls", "Llamadas"),
    ("Calls are end-to-end encrypted.", "Las llamadas están cifradas de extremo a extremo."),
    ("Cancel", "Cancelar"),
    ("Cannot reach the server. Check the address and your connection.", "No se puede conectar con el servidor. Revisa la dirección y tu conexión."),
    ("Change password", "Cambiar contraseña"),
    ("Change the banner", "Cambiar el banner"),
    ("Change the picture", "Cambiar la foto"),
    ("Changing an organization role does not change existing workspace access.", "Cambiar el rol de empresa no modifica los accesos existentes a espacios."),
    ("Channel", "Canal"),
    ("Channel name", "Nombre del canal"),
    ("Channels", "Canales"),
    ("Channels keep a conversation about one subject in one place.", "Los canales mantienen en un solo sitio la conversación sobre un tema."),
    ("Chat", "Chat"),
    ("Check for updates…", "Buscar actualizaciones…"),
    ("Check it works", "Comprueba que funciona"),
    ("Choose new password", "Elegir contraseña nueva"),
    ("Choose Ágora and paste this address:", "Elige Ágora y pega esta dirección:"),
    ("Classical key agreement (X25519): not protected against quantum computers yet.", "Acuerdo de claves clásico (X25519): aún sin protección frente a ordenadores cuánticos."),
    ("Clear after", "Quitar tras"),
    ("Clear the status", "Quitar el estado"),
    ("Close", "Cerrar"),
    ("Close the thread", "Cerrar el hilo"),
    ("Closed", "Cerrado"),
    ("Code from your authenticator app", "Código de tu app de autenticación"),
    ("Color", "Color"),
    ("Color {}", "Color {}"),
    ("Comment", "Comentario"),
    ("Compact layout", "Diseño compacto"),
    ("Companies contain separate workspaces. Membership alone does not grant access to every workspace.", "Las empresas contienen espacios independientes. Pertenecer a una empresa no da acceso a todos sus espacios."),
    ("Compare fingerprints", "Comparar huellas"),
    ("Compare them in person to be sure of who is on the other end.", "Compáralas en persona para estar seguro de quién está al otro lado."),
    ("Complete a mention", "Completar una mención"),
    ("Completed", "Completado"),
    ("Connect Hito", "Conectar Hito"),
    ("Connect an app", "Conectar una app"),
    ("Connect another app to this channel and its notices appear here as they happen: a Hito project, a build server, a script.", "Conecta otra app a este canal y sus avisos aparecerán aquí al instante: un proyecto de Hito, un servidor de compilación, un script."),
    ("Connect {}", "Conectar {}"),
    ("Connected", "Conectado"),
    ("Connected ({})", "Conectadas ({})"),
    ("Connecting…", "Conectando…"),
    ("Connection created: {}", "Conexión creada: {}"),
    ("Connection test", "Prueba de conexión"),
    ("Continue", "Continuar"),
    ("Conversation", "Conversación"),
    ("Copied.", "Copiado."),
    ("Copy", "Copiar"),
    ("Copy example command", "Copiar comando de ejemplo"),
    ("Copy text", "Copiar el texto"),
    ("Copy the code", "Copiar el código"),
    ("Could not load GitHub activity.", "No se pudo cargar la actividad de GitHub."),
    ("Could not load organization details. Select it to retry.", "No se pudieron cargar los detalles. Selecciona la empresa para reintentar."),
    ("Could not load organizations. Close and try again.", "No se pudieron cargar las empresas. Cierra y vuelve a intentarlo."),
    ("Create", "Crear"),
    ("Create a channel", "Crear un canal"),
    ("Create a poll", "Crear una encuesta"),
    ("Create a recovery key", "Crear una clave de recuperación"),
    ("Create a workspace", "Crear un espacio de trabajo"),
    ("Create account", "Crear cuenta"),
    ("Create an account", "Crear una cuenta"),
    ("Create connection", "Crear conexión"),
    ("Create organization", "Crear empresa"),
    ("Create workspace in organization", "Crear espacio en la empresa"),
    ("Created", "Creado"),
    ("Created {}", "Creado {}"),
    ("Current password", "Contraseña actual"),
    ("Dark", "Oscuro"),
    ("Date format", "Formato de fecha"),
    ("Delete", "Eliminar"),
    ("Delete account", "Eliminar cuenta"),
    ("Delete my account…", "Eliminar mi cuenta…"),
    ("Delete this message?", "¿Eliminar este mensaje?"),
    ("Delete this workspace?", "¿Eliminar este espacio de trabajo?"),
    ("Delete this workspace…", "Eliminar este espacio de trabajo…"),
    ("Delete workspace", "Eliminar espacio de trabajo"),
    ("Deleted", "Eliminado"),
    ("Delivered · read by {} of {}", "Entregado · leído por {} de {}"),
    ("Details", "Detalles"),
    ("Direct messages", "Mensajes directos"),
    ("Direct messages only", "Solo mensajes directos"),
    ("Discard", "Descartar"),
    ("Disconnected. Retrying in {} s.", "Sin conexión. Reintentando en {} s."),
    ("Display name", "Nombre visible"),
    ("Do not disturb", "No molestar"),
    ("Don't clear", "No quitar"),
    ("Don't quote", "No citar"),
    ("Done", "Hecho"),
    ("Drop the files to send them", "Suelta los archivos para enviarlos"),
    ("Each computer you sign in on can read your conversations. Logging out keeps a computer's place; remove the ones you no longer use.", "Cada ordenador en el que inicias sesión puede leer tus conversaciones. Cerrar sesión conserva el sitio de ese ordenador; quita los que ya no uses."),
    ("Earlier messages shared with new members ({})", "Mensajes anteriores compartidos con los nuevos miembros ({})"),
    ("Edit", "Editar"),
    ("Edit message", "Editar mensaje"),
    ("Edit profile", "Editar perfil"),
    ("Edited", "Editado"),
    ("Encrypted before this device could read this conversation.", "Cifrado antes de que este dispositivo pudiera leer esta conversación."),
    ("Encrypted end to end", "Cifrado de extremo a extremo"),
    ("Encryption", "Cifrado"),
    ("Encryption failed: {}", "Falló el cifrado: {}"),
    ("Enter a current code. Your old recovery codes stop working.", "Escribe un código actual. Tus códigos de recuperación anteriores dejarán de funcionar."),
    ("Enter sends, Shift+Enter adds a line", "Intro envía, Mayús+Intro añade una línea"),
    ("Enter starts a new line.", "Enter empieza una línea nueva."),
    ("Enter your password and a current code to turn two-step verification off.", "Escribe tu contraseña y un código actual para desactivar la verificación en dos pasos."),
    ("Enter your password to continue.", "Escribe tu contraseña para continuar."),
    ("Enter your password to make a new recovery key. The old one stops working.", "Escribe tu contraseña para crear una clave nueva. La anterior dejará de funcionar."),
    ("Enter your password to sign out every other session.", "Escribe tu contraseña para cerrar todas las demás sesiones."),
    ("Enter your password, and type your username to confirm. Workspaces you are the only owner of must be handed over or deleted first.", "Escribe tu contraseña y tu nombre de usuario para confirmar. Los espacios de trabajo de los que eres el único propietario deben traspasarse o eliminarse antes."),
    ("Every conversation", "Todas las conversaciones"),
    ("Every device here supports post-quantum encryption, but this conversation still uses the classical one.", "Todos los dispositivos admiten cifrado poscuántico, pero esta conversación sigue con el clásico."),
    ("Everyone in the workspace", "Todo el espacio de trabajo"),
    ("Everyone in the workspace can find it and join.", "Cualquiera del espacio de trabajo puede encontrarlo y unirse."),
    ("Everything new", "Todo lo nuevo"),
    ("Everything that happens here stays on your server.", "Todo lo que pasa aquí se queda en tu servidor."),
    ("Exit full screen", "Salir de pantalla completa"),
    ("Expires after", "Caduca en"),
    ("Failed to send. Click to retry.", "No se pudo enviar. Pulsa para reintentar."),
    ("File", "Archivo"),
    ("Files", "Archivos"),
    ("Finish in the other app", "Termina en la otra app"),
    ("Forgot your password?", "¿Has olvidado tu contraseña?"),
    ("Forward", "Reenviar"),
    ("Forward to…", "Reenviar a…"),
    ("Forwarded.", "Reenviado."),
    ("Full screen", "Pantalla completa"),
    ("General", "General"),
    ("GitHub activity", "Actividad de GitHub"),
    ("GitHub activity is visible to this workspace and the server. It is not end-to-end encrypted.", "La actividad de GitHub es visible para este espacio y el servidor. No está cifrada de extremo a extremo."),
    ("GitHub has to reach your server, so the address must be public and use https.", "GitHub tiene que llegar a tu servidor, así que la dirección debe ser pública y usar https."),
    ("GitHub in #{}", "GitHub en #{}"),
    ("Go on recording", "Seguir grabando"),
    ("Guest", "Invitado"),
    ("High contrast", "Alto contraste"),
    ("Hito in #{}", "Hito en #{}"),
    ("How many messages", "Cuántos mensajes"),
    ("How other people see you.", "Cómo te ven las demás personas."),
    (
        "How you write and what others see while you do.",
        "Cómo escribes y qué ven los demás mientras lo haces.",
    ),
    ("How Ágora looks on this computer.", "Cómo se ve Ágora en este equipo."),
    ("I have saved it", "Ya la he guardado"),
    ("Images", "Imágenes"),
    ("In Hito, open the project and go to its settings, then Integrations.", "En Hito, abre el proyecto y ve a sus ajustes, luego a Integraciones."),
    ("In Hito, open the project's settings, add an Ágora connection and paste this address and key. The key is shown only now.", "En Hito, abre los ajustes del proyecto, añade una conexión con Ágora y pega esta dirección y esta clave. La clave solo se muestra ahora."),
    ("Integrations", "Integraciones"),
    ("Interface size", "Tamaño de la interfaz"),
    ("Invitation code", "Código de invitación"),
    ("Invitation code (if you have one)", "Código de invitación (si tienes uno)"),
    ("Invite", "Invitar"),
    ("Invite people", "Invitar a gente"),
    ("Invited members only", "Solo miembros invitados"),
    ("Issue", "Incidencia"),
    ("It disappears for everyone in the conversation, and replies to it keep their place. This cannot be undone.", "Desaparece para todas las personas de la conversación, y sus respuestas se quedan donde están. No se puede deshacer."),
    ("Join", "Unirse"),
    ("Join a workspace", "Unirse a un espacio de trabajo"),
    ("Join call", "Unirse a la llamada"),
    ("Join channel", "Unirse al canal"),
    ("Jump to a channel or a person", "Ir a un canal o a una persona"),
    ("Jump to latest", "Ir al último"),
    ("Keep me signed in on this computer", "Mantener la sesión en este ordenador"),
    ("Keep these recovery codes somewhere safe. Each one signs you in once if you lose your authenticator app. They are shown only now.", "Guarda estos códigos de recuperación en un lugar seguro. Cada uno permite iniciar sesión una vez si pierdes tu app de autenticación. Solo se muestran ahora."),
    ("Key", "Clave"),
    ("Keyboard shortcuts", "Atajos de teclado"),
    ("Language", "Idioma"),
    ("Language and time", "Idioma y hora"),
    ("Last seen {}", "Visto por última vez el {}"),
    ("Leave call", "Salir de la llamada"),
    ("Leave channel", "Salir del canal"),
    ("Leave the content type as it is and choose Send me everything. Ágora shows only what matters.", "Deja el tipo de contenido como está y elige Send me everything. Ágora solo muestra lo que importa."),
    ("Leave this workspace?", "¿Salir de este espacio de trabajo?"),
    ("Leave this workspace…", "Salir de este espacio de trabajo…"),
    ("Leave workspace", "Salir del espacio de trabajo"),
    ("Less room between messages and between rows.", "Menos espacio entre los mensajes y entre las filas."),
    ("Light", "Claro"),
    ("Load older messages", "Cargar mensajes anteriores"),
    ("Loading…", "Cargando…"),
    ("Log out", "Cerrar sesión"),
    ("Log out and forget this computer", "Cerrar sesión y olvidar este equipo"),
    ("Main menu", "Menú principal"),
    ("Make a code that lets people join this workspace. Each use lets one person in, until the code runs out or expires.", "Crea un código con el que otras personas se unan a este espacio de trabajo. Cada uso deja entrar a una persona, hasta que el código se agote o caduque."),
    ("Manage this workspace", "Gestionar este espacio de trabajo"),
    ("Manage this workspace…", "Gestionar este espacio de trabajo…"),
    ("Maximize", "Maximizar"),
    ("Member", "Miembro"),
    ("Members", "Miembros"),
    ("Members, files and details beside the conversation.", "Miembros, archivos y detalles junto a la conversación."),
    ("Mentions", "Menciones"),
    ("Message #{}", "Mensaje en #{}"),
    ("Message {}", "Mensaje para {}"),
    ("Messages", "Mensajes"),
    ("Messages are encrypted for the people in a conversation when they are sent, so someone who joins later cannot read what came before. This sends a copy of the newest messages to everyone in it now.", "Los mensajes se cifran para quienes están en la conversación al enviarlos, así que quien entra después no puede leer lo anterior. Esto envía una copia de los mensajes más recientes a todos los que están ahora."),
    ("Messages are end-to-end encrypted with MLS: the server stores only ciphertext. Use TLS (https) for any server outside your computer.", "Los mensajes van cifrados de extremo a extremo con MLS: el servidor solo guarda texto cifrado. Usa TLS (https) para cualquier servidor fuera de tu ordenador."),
    (
        "Messages that name you, among those this computer has read.",
        "Mensajes que te nombran, entre los que este equipo ha leído.",
    ),
    ("Minimize", "Minimizar"),
    ("Monitoring", "Monitorización"),
    ("More", "Más"),
    ("Move between channels", "Moverse entre canales"),
    ("My script", "Mi script"),
    ("Name", "Nombre"),
    ("Name it", "Ponle nombre"),
    ("Name it after the repository, for example acme/app. The name appears on every notice.", "Ponle el nombre del repositorio, por ejemplo acme/app. El nombre aparece en cada aviso."),
    ("Nature", "Naturaleza"),
    ("New device in this conversation: {}", "Nuevo dispositivo en esta conversación: {}"),
    ("New direct message", "Nuevo mensaje directo"),
    ("New line", "Nueva línea"),
    ("New message", "Nuevo mensaje"),
    ("New messages", "Mensajes nuevos"),
    ("New password", "Contraseña nueva"),
    ("New recovery codes", "Nuevos códigos de recuperación"),
    ("New recovery key", "Nueva clave de recuperación"),
    ("No GitHub activity yet, or the integration is not configured.", "Todavía no hay actividad de GitHub o la integración no está configurada."),
    ("No camera was found.", "No se encontró ninguna cámara."),
    ("No channel selected", "Ningún canal seleccionado"),
    ("No conversation matches.", "Ninguna conversación coincide."),
    ("No files here yet.", "Aquí todavía no hay archivos."),
    ("No integrations in this channel yet.", "Este canal aún no tiene integraciones."),
    ("No messages yet. Say hello.", "Aún no hay mensajes. Saluda."),
    ("No microphone was found.", "No se encontró ningún micrófono."),
    ("No organizations yet.", "Todavía no hay empresas."),
    ("No replies yet", "Aún no hay respuestas"),
    ("No results.", "Sin resultados."),
    ("No speaker was found.", "No se encontró ningún altavoz."),
    ("No topic yet", "Aún sin tema"),
    ("No votes yet", "Nadie ha votado aún"),
    ("Nobody else is here yet. Invite someone first.", "Aún no hay nadie más. Invita a alguien primero."),
    ("Nobody has mentioned you here yet.", "Todavía no te ha mencionado nadie aquí."),
    ("Nobody is in a call right now.", "Ahora mismo no hay nadie en una llamada."),
    ("Nodalia", "Nodalia"),
    ("Nodalia controls", "Controles de Nodalia"),
    ("Not end-to-end encrypted", "Sin cifrado de extremo a extremo"),
    ("Nothing", "Nada"),
    ("Nothing is connected to this channel yet.", "Todavía no hay nada conectado a este canal."),
    ("Nothing is pinned here yet. Pin a message to keep it where everyone can find it.", "Aún no hay nada fijado aquí. Fija un mensaje para que todos lo encuentren fácilmente."),
    ("Nothing matches.", "Nada coincide."),
    ("Nothing saved yet. Save a message to find it here, only you can see this list.", "Aún no has guardado nada. Guarda un mensaje para encontrarlo aquí; solo tú ves esta lista."),
    ("Nothing was heard. Check the microphone.", "No se ha oído nada. Comprueba el micrófono."),
    ("Notices from other apps are not end-to-end encrypted: the server can read them.", "Los avisos de otras apps no tienen cifrado de extremo a extremo: el servidor puede leerlos."),
    ("Notifications", "Notificaciones"),
    ("Notifications never include message text or sender.", "Las notificaciones nunca incluyen el texto ni el remitente."),
    ("Notify me about", "Avisarme de"),
    ("Notify me about new messages", "Avisarme de mensajes nuevos"),
    ("Objects", "Objetos"),
    ("Off. Add a code from an authenticator app to your password, so a stolen password is not enough to sign in.", "Desactivada. Añade a tu contraseña un código de una app de autenticación, para que una contraseña robada no baste para entrar."),
    ("Offline", "Sin conexión"),
    ("On GitHub, open the repository and go to Settings, Webhooks, then Add webhook.", "En GitHub, abre el repositorio y ve a Settings, Webhooks y Add webhook."),
    ("On. Signing in asks for a code from your authenticator app. Recovery codes left: {}.", "Activada. Al iniciar sesión se pide un código de tu app de autenticación. Códigos de recuperación restantes: {}."),
    ("Online", "En línea"),
    ("Only mentions", "Solo menciones"),
    ("Only people with an invitation can register.", "Solo puede registrarse quien tenga invitación."),
    ("Only the owner can manage this organization; other organization roles have the same permissions.", "Solo el propietario puede administrar esta empresa; los demás roles de empresa tienen los mismos permisos."),
    ("Only the people you add can see it and read it.", "Solo las personas que añadas podrán verlo y leerlo."),
    ("Only these devices can read what is said here. The server cannot. Compare fingerprints in person to be sure.", "Solo estos dispositivos pueden leer lo que se dice aquí; el servidor no. Comparad las huellas en persona para estar seguros."),
    ("Only you can see this list.", "Solo tú ves esta lista."),
    ("Open", "Abrir"),
    ("Open a thread", "Abrir un hilo"),
    ("Open source, self-hosted team chat.", "Chat de equipo de código abierto y alojado por ti."),
    ("Opened", "Abierto"),
    ("Or start from this command and change the text:", "O parte de este comando y cambia el texto:"),
    ("Organization members", "Miembros de la empresa"),
    ("Organization name", "Nombre de la empresa"),
    ("Organizations", "Empresas"),
    ("Other apps can post notices here: a Hito project, a build server, a script. Notices are not end-to-end encrypted; the server can read them.", "Otras apps pueden publicar avisos aquí: un proyecto de Hito, un servidor de compilación, un script. Los avisos no tienen cifrado de extremo a extremo; el servidor puede leerlos."),
    ("Other computers and sessions are signed out when you change it. Your conversations stay readable.", "Se cerrará la sesión en los demás ordenadores. Tus conversaciones seguirán siendo legibles."),
    ("Owner", "Propietario"),
    ("Owners can change anyone's role. Admins manage members and guests.", "Los propietarios pueden cambiar el rol de cualquiera. Los administradores gestionan miembros e invitados."),
    ("Panels and lists change at once, with no animation.", "Los paneles y las listas cambian al instante, sin animación."),
    ("Part of Nodalia · Enterprise", "Parte de Nodalia · Empresa"),
    ("Password", "Contraseña"),
    ("Password and recovery", "Contraseña y recuperación"),
    ("Paste this address as the Payload URL:", "Pega esta dirección como Payload URL:"),
    ("Paste this key as the Secret:", "Pega esta clave como Secret:"),
    ("Paste this key:", "Pega esta clave:"),
    ("Pause", "Pausar"),
    ("People", "Personas"),
    ("People can choose several answers", "Se pueden elegir varias respuestas"),
    (
        "Pick a conversation at the left to start a call there.",
        "Elige una conversación a la izquierda para empezar allí una llamada.",
    ),
    ("Pick what to connect to this channel. Each one posts its notices here.", "Elige qué conectar a este canal. Cada una publica aquí sus avisos."),
    ("Pin to channel", "Fijar en el canal"),
    ("Pinned", "Fijados"),
    ("Pinned messages", "Mensajes fijados"),
    ("Play", "Reproducir"),
    ("Plugins", "Plugins"),
    ("Position", "Posición"),
    ("Post-quantum: keys are agreed with ML-KEM-768 and X25519.", "Poscuántico: las claves se acuerdan con ML-KEM-768 y X25519."),
    ("Preferences", "Preferencias"),
    ("Press Add webhook. GitHub sends a first message, and Ágora answers here that it is connected.", "Pulsa Add webhook. GitHub envía un primer mensaje y Ágora avisa aquí de que está conectado."),
    ("Private", "Privado"),
    ("Private channel", "Canal privado"),
    ("Profile", "Perfil"),
    ("Published", "Publicado"),
    ("Pull request", "Solicitud de cambios"),
    ("Pushes, pull requests, issues and releases of a repository.", "Cambios, pull requests, incidencias y versiones de un repositorio."),
    ("Question", "Pregunta"),
    ("Quick switcher", "Selector rápido"),
    ("Quit", "Salir"),
    ("Quote", "Citar"),
    ("Read", "Leído"),
    ("Record a voice message", "Grabar un mensaje de voz"),
    ("Recovery code", "Código de recuperación"),
    ("Recovery key or code", "Clave de recuperación o código"),
    ("Reduce motion", "Reducir el movimiento"),
    ("Refresh", "Actualizar"),
    ("Registration is closed on this server.", "El registro está cerrado en este servidor."),
    ("Release", "Versión"),
    ("Remove", "Quitar"),
    ("Remove from saved", "Quitar de guardados"),
    ("Remove the banner", "Quitar el banner"),
    ("Remove the picture", "Quitar la foto"),
    ("Remove this answer", "Quitar esta respuesta"),
    ("Removes you from every workspace and ends every session. Messages you wrote stay, shown as from a deleted account. This cannot be undone.", "Te quita de todos los espacios de trabajo y cierra todas las sesiones. Tus mensajes se quedan, mostrados como de una cuenta eliminada. No se puede deshacer."),
    ("Remove…", "Quitar…"),
    ("Rename", "Renombrar"),
    ("Reopened", "Reabierto"),
    ("Reply", "Responder"),
    ("Reply in thread", "Responder en el hilo"),
    ("Reply…", "Responder…"),
    ("Report an issue", "Informar de un problema"),
    ("Repository change", "Cambio en el repositorio"),
    ("Reset your password", "Restablece tu contraseña"),
    ("Restore", "Restaurar"),
    ("Review", "Revisión"),
    ("Save", "Guardar"),
    ("Save file", "Guardar archivo"),
    ("Save for later", "Guardar para después"),
    ("Saved", "Guardados"),
    ("Saved messages", "Mensajes guardados"),
    ("Saved {}.", "Se ha guardado {}."),
    ("Scan this code with an authenticator app (any app that supports TOTP), or type the key. Then enter the six digits it shows.", "Escanea este código con una app de autenticación (cualquiera compatible con TOTP) o escribe la clave. Después introduce los seis dígitos que muestre."),
    ("Script", "Script"),
    ("Search", "Buscar"),
    ("Search messages", "Buscar mensajes"),
    ("Search messages and files", "Buscar mensajes y archivos"),
    ("Search results", "Resultados de la búsqueda"),
    ("Security alert", "Alerta de seguridad"),
    ("Security and devices", "Seguridad y dispositivos"),
    ("Send", "Enviar"),
    ("Send a POST to this address with a JSON body whose text field holds the notice. Sign it with the key: the header X-Agora-Signature is sha256= and the HMAC-SHA256 of the body in hex. The key is shown only now.", "Envía un POST a esta dirección con un cuerpo JSON cuyo campo text contenga el aviso. Fírmalo con la clave: la cabecera X-Agora-Signature es sha256= y el HMAC-SHA256 del cuerpo en hexadecimal. La clave solo se muestra ahora."),
    ("Send a message", "Enviar un mensaje"),
    ("Send a test", "Enviar una prueba"),
    ("Send a test notice to this channel to see it arrive.", "Envía un aviso de prueba a este canal para verlo llegar."),
    ("Send an HTTP POST with a JSON body whose text field holds the notice, to this address:", "Envía un HTTP POST con un cuerpo JSON cuyo campo text contenga el aviso, a esta dirección:"),
    ("Send files", "Enviar archivos"),
    ("Send poll", "Enviar encuesta"),
    ("Send with", "Enviar con"),
    ("Sending…", "Enviando…"),
    ("Sent", "Enviado"),
    ("Sent · delivered to {} of {}", "Enviado · entregado a {} de {}"),
    ("Sent. Look for it in the channel.", "Enviado. Búscalo en el canal."),
    ("Server", "Servidor"),
    ("Sessions", "Sesiones"),
    ("Set up", "Configurar"),
    ("Set up a web connection", "Configurar una conexión web"),
    ("Settings", "Ajustes"),
    ("Share", "Compartir"),
    ("Share earlier messages", "Compartir mensajes anteriores"),
    ("Shift+Enter starts a new line.", "Mayús+Enter empieza una línea nueva."),
    ("Short and lower case, like design or launch-plan.", "Corto y en minúsculas, como diseño o plan-de-lanzamiento."),
    ("Show or hide", "Mostrar u ocultar"),
    ("Show or hide the details panel", "Mostrar u ocultar el panel de detalles"),
    ("Show or hide the side panel", "Mostrar u ocultar el panel lateral"),
    ("Show others when I am typing", "Mostrar a los demás cuando escribo"),
    ("Shown once. Share it privately: whoever has it can join.", "Se muestra una vez. Compártelo en privado: quien lo tenga puede entrar."),
    ("Sign in", "Iniciar sesión"),
    ("Sign in to Ágora", "Inicia sesión en Ágora"),
    ("Sign out other sessions", "Cerrar las demás sesiones"),
    ("Sign the body with this key. Send the HMAC-SHA256 in hex as sha256=… in the X-Agora-Signature header:", "Firma el cuerpo con esta clave. Envía el HMAC-SHA256 en hexadecimal como sha256=… en la cabecera X-Agora-Signature:"),
    ("Sign-in", "Inicio de sesión"),
    ("Signed in", "Con sesión iniciada"),
    ("Signed out", "Sin sesión"),
    ("Signed out. Sign in again.", "Sesión cerrada. Vuelve a iniciar sesión."),
    ("Signs out every other computer and phone where this account is open. This computer stays signed in.", "Cierra la sesión en cualquier otro ordenador o teléfono donde esté abierta esta cuenta. Este ordenador sigue conectado."),
    ("Smileys", "Caras"),
    ("Someone", "Alguien"),
    ("Someone who can read them can share them: Details, then Share earlier messages.", "Quien pueda leerlos puede compartirlos: Detalles y luego «Compartir mensajes anteriores»."),
    ("Speed", "Velocidad"),
    ("Start a call", "Iniciar una llamada"),
    ("Start a call in {}", "Empezar una llamada en {}"),
    ("Status", "Estado"),
    ("Step {} of 3 · {}", "Paso {} de 3 · {}"),
    ("Symbols", "Símbolos"),
    ("System", "Sistema"),
    ("System controls", "Controles del sistema"),
    ("Tasks and milestones of a Hito project show up here as they are completed or change.", "Las tareas e hitos de un proyecto de Hito aparecen aquí cuando se completan o cambian."),
    ("Tasks and milestones of a project, as they change.", "Tareas e hitos de un proyecto, según cambian."),
    ("Test notice sent. Look for it in the channel.", "Aviso de prueba enviado. Búscalo en el canal."),
    ("That already exists.", "Eso ya existe."),
    ("That code is not valid. Check the time on this computer and try again.", "Ese código no es válido. Comprueba la hora de este ordenador y vuelve a intentarlo."),
    ("That file cannot be used as a picture.", "Ese archivo no sirve como imagen."),
    ("That is not valid.", "Eso no es válido."),
    ("That no longer exists, or you cannot see it.", "Eso ya no existe, o no puedes verlo."),
    ("The camera cannot be used: {}", "No se puede usar la cámara: {}"),
    (
        "The conversations with messages you have not read.",
        "Las conversaciones con mensajes sin leer.",
    ),
    ("The desktop's own", "Los del escritorio"),
    ("The details panel", "El panel de detalles"),
    ("The key is shown only now. If you lose it, remove the connection and make a new one.", "La clave solo se muestra ahora. Si la pierdes, elimina la conexión y crea otra."),
    (
        "The language of the interface, and how times and dates are written.",
        "El idioma de la interfaz y cómo se escriben las horas y las fechas.",
    ),
    ("The microphone cannot be used: {}", "No se puede usar el micrófono: {}"),
    ("The name appears on every notice, so people know where it came from.", "El nombre aparece en cada aviso, para que se sepa de dónde viene."),
    (
        "The newest files among the messages this computer has read.",
        "Los archivos más recientes entre los mensajes que este equipo ha leído.",
    ),
    ("The password is not right.", "La contraseña no es correcta."),
    ("The server address is not valid.", "La dirección del servidor no es válida."),
    ("The server answered something unexpected. Is it running a compatible version of Ágora?", "El servidor respondió algo inesperado. ¿Ejecuta una versión compatible de Ágora?"),
    ("The speaker cannot be used: {}", "No se puede usar el altavoz: {}"),
    ("The system notification service is unavailable.", "El servicio de notificaciones del sistema no está disponible."),
    ("The voice message was too short to send.", "El mensaje de voz era demasiado corto para enviarlo."),
    ("The window buttons on Linux.", "Los botones de la ventana en Linux."),
    (
        "The workspace's name and the people in it.",
        "El nombre del espacio de trabajo y las personas que están en él.",
    ),
    ("Theme", "Tema"),
    ("There are no messages to share yet.", "Aún no hay mensajes que compartir."),
    ("This account uses two-step verification.", "Esta cuenta usa verificación en dos pasos."),
    ("This address uses http: passwords and messages travel unencrypted. Use it only on your own computer or network.", "Esta dirección usa http: las contraseñas y los mensajes viajan sin cifrar. Úsala solo en tu ordenador o tu red."),
    ("This call is full.", "Esta llamada está llena."),
    ("This channel is archived. It is read-only.", "Este canal está archivado. Es de solo lectura."),
    ("This computer", "Este ordenador"),
    ("This device", "Este dispositivo"),
    ("This is the name other people see next to your messages.", "Es el nombre que ven los demás junto a tus mensajes."),
    ("This is the start of #{}.", "Este es el principio de #{}."),
    ("This is the start of your conversation with {}.", "Este es el principio de tu conversación con {}."),
    ("This is your recovery key. If you forget your password, choose “Forgot your password?” on the sign-in screen and enter it. Keep it somewhere safe, apart from your password. It is shown only now.", "Esta es tu clave de recuperación. Si olvidas tu contraseña, elige «¿Has olvidado tu contraseña?» en la pantalla de inicio de sesión e introdúcela. Guárdala en un lugar seguro, aparte de tu contraseña. Solo se muestra ahora."),
    ("This server does not accept new accounts.", "Este servidor no admite cuentas nuevas."),
    ("This server stopped accepting post-quantum keys it accepted before.", "Este servidor dejó de aceptar claves poscuánticas que antes aceptaba."),
    ("This server stopped accepting post-quantum keys it accepted before. New conversations will not be protected until it is fixed.", "Este servidor dejó de aceptar claves poscuánticas que antes aceptaba. Las conversaciones nuevas no estarán protegidas hasta que se arregle."),
    ("This voice message cannot be played.", "Este mensaje de voz no se puede reproducir."),
    ("Thread", "Hilo"),
    ("Time format", "Formato de hora"),
    ("Title", "Cargo"),
    ("Today", "Hoy"),
    ("Too many attempts. Wait a minute.", "Demasiados intentos. Espera un minuto."),
    ("Too many requests. Wait a moment and try again.", "Demasiadas peticiones. Espera un momento e inténtalo de nuevo."),
    ("Topic", "Tema del canal"),
    ("Topic (optional)", "Tema (opcional)"),
    ("Turn off", "Desactivar"),
    ("Turn on", "Activar"),
    ("Turn the camera off", "Apagar la cámara"),
    ("Turn the camera on", "Encender la cámara"),
    ("Turn the microphone off", "Silenciar el micrófono"),
    ("Turn the microphone on", "Activar el micrófono"),
    ("Two-step verification", "Verificación en dos pasos"),
    ("Type {} to confirm", "Escribe {} para confirmar"),
    ("Unpin", "Desfijar"),
    ("Unpin from channel", "Quitar de los fijados"),
    ("Until {}", "Hasta: {}"),
    ("Use a recovery code", "Usar un código de recuperación"),
    ("Use letters, numbers and hyphens, up to 80 characters.", "Usa letras, números y guiones, hasta 80 caracteres."),
    ("Use the authenticator app", "Usar la app de autenticación"),
    ("Use the recovery key you saved, or a code from whoever runs this server.", "Usa la clave de recuperación que guardaste, o un código de quien administra este servidor."),
    ("Username", "Usuario"),
    ("Uses", "Usos"),
    ("Version {}", "Versión {}"),
    ("View", "Ver"),
    ("Voice message", "Mensaje de voz"),
    ("Webhook", "Webhook"),
    ("Website", "Sitio web"),
    ("Website launch", "Lanzamiento de la web"),
    ("What are you up to?", "¿En qué andas?"),
    ("What do you want to ask?", "¿Qué quieres preguntar?"),
    ("What do you want to connect?", "¿Qué quieres conectar?"),
    (
        "What other services can post in this channel.",
        "Lo que otros servicios pueden publicar en este canal.",
    ),
    ("What to connect", "Qué conectar"),
    ("What you do", "A qué te dedicas"),
    ("What you do, in a few words", "A qué te dedicas, en pocas palabras"),
    ("When it is off, the session ends when the app closes.", "Si está desactivado, la sesión termina al cerrar la aplicación."),
    (
        "When this computer tells you about new messages.",
        "Cuándo te avisa este equipo de mensajes nuevos.",
    ),
    ("Who can see it", "Quién puede verlo"),
    ("Window", "Ventana"),
    ("Window buttons", "Botones de la ventana"),
    ("Working…", "Procesando…"),
    ("Workspace", "Espacio de trabajo"),
    ("Workspace admins can add integrations.", "Los administradores del espacio de trabajo pueden añadir integraciones."),
    ("Workspace admins can connect apps.", "Los administradores del espacio de trabajo pueden conectar apps."),
    ("Workspace name", "Nombre del espacio de trabajo"),
    ("Workspaces", "Espacios de trabajo"),
    ("You are not a member of this channel.", "No eres miembro de este canal."),
    ("You are not allowed to do that.", "No tienes permiso para hacer eso."),
    ("You are up to date.", "Estás al día."),
    ("You can't join this call.", "No puedes unirte a esta llamada."),
    ("You don't belong to any workspace yet.", "Aún no perteneces a ningún espacio de trabajo."),
    ("You have a new message.", "Tienes un mensaje nuevo."),
    ("You have a recovery key. If you forget your password, it lets you choose a new one from the sign-in screen.", "Tienes una clave de recuperación. Si olvidas tu contraseña, te permite elegir una nueva desde la pantalla de inicio de sesión."),
    ("You have no recovery key yet. Without one, only whoever runs this server can help you if you forget your password.", "Aún no tienes clave de recuperación. Sin ella, si olvidas tu contraseña solo puede ayudarte quien administra este servidor."),
    ("You joined this call from another device.", "Te has unido a esta llamada desde otro dispositivo."),
    ("You will leave {} and lose access to its channels and messages. You can come back with a new invitation.", "Saldrás de {} y perderás el acceso a sus canales y mensajes. Podrás volver con una nueva invitación."),
    ("Your account", "Tu cuenta"),
    ("Your account was deleted.", "Tu cuenta se ha eliminado."),
    ("Your devices", "Tus dispositivos"),
    (
        "Your password, second factor and the devices that can read your messages.",
        "Tu contraseña, el segundo factor y los dispositivos que pueden leer tus mensajes.",
    ),
    ("Your profile", "Tu perfil"),
    ("Your profile and status are seen by the people in your workspaces and stored by the server. They are not end-to-end encrypted.", "Tu perfil y tu estado los ven las personas de tus espacios de trabajo y los guarda el servidor. No van cifrados de extremo a extremo."),
    ("Your session ended. Sign in again.", "Tu sesión ha terminado. Vuelve a iniciar sesión."),
    ("Your session on this computer.", "Tu sesión en este equipo."),
    ("Your username", "Tu nombre de usuario"),
    ("added {}", "añadida el {}"),
    ("authentication failed", "No se pudo comprobar tu identidad. Revisa la contraseña."),
    ("deleted message", "mensaje eliminado"),
    ("direct conversations do not take integrations", "Las conversaciones directas no admiten integraciones."),
    ("enter the code from your authenticator app", "Escribe el código de tu app de autenticación."),
    ("everyone in the workspace", "todo el espacio de trabajo"),
    ("invited members only", "solo los miembros invitados"),
    ("last notice {}", "último aviso {}"),
    ("no notices yet", "aún sin avisos"),
    ("one answer each", "una respuesta por persona"),
    ("only admins and the channel's creator can change it", "Solo los administradores y quien creó el canal pueden cambiarlo."),
    ("only owners and admins can invite people", "Solo el propietario y los administradores pueden invitar a personas."),
    ("only the workspace owner can delete it", "Solo quien creó el espacio de trabajo puede eliminarlo."),
    ("only workspace admins can manage integrations", "Solo los administradores del espacio de trabajo pueden gestionar integraciones."),
    ("only workspace owners and admins can change the icon", "Solo el propietario y los administradores pueden cambiar el icono."),
    ("several answers allowed", "se admiten varias respuestas"),
    ("that code is not valid", "Ese código no es válido."),
    ("that recovery code is not valid or has expired", "Esa clave o código de recuperación no es válido o ha caducado."),
    ("that username is taken", "Ese nombre de usuario ya está en uso."),
    ("type the workspace's name exactly to confirm deleting it", "Escribe el nombre exacto del espacio de trabajo para confirmar que quieres eliminarlo."),
    ("wrong username or password", "Usuario o contraseña incorrectos."),
    ("{} (this device)", "{} (este dispositivo)"),
    ("{} and everything in it will be deleted for good: every channel, message, file, task and integration, for all {} of its members. This cannot be undone.", "{} y todo lo que contiene se eliminará para siempre: todos los canales, mensajes, archivos, tareas e integraciones, para sus {} miembros. No se puede deshacer."),
    ("{} devices can read this. The server cannot.", "{} dispositivos pueden leer esto. El servidor no."),
    ("{} earlier messages were encrypted before this device joined.", "{} mensajes anteriores se cifraron antes de que este dispositivo se uniera."),
    ("{} hours", "{} horas"),
    ("{} is ready", "{} está lista"),
    ("{} is too large to send.", "{} es demasiado grande para enviarlo."),
    ("{} is typing…", "{} está escribiendo…"),
    ("{} members", "{} miembros"),
    ("{} mentions", "{} menciones"),
    ("{} new messages", "{} mensajes nuevos"),
    ("{} notices", "{} avisos"),
    ("{} people are typing…", "{} personas están escribiendo…"),
    ("{} people in the call", "{} personas en la llamada"),
    ("{} people voted", "Han votado {} personas"),
    ("{} replies", "{} respuestas"),
    ("{} unread", "{} sin leer"),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanish_locale_tags_are_recognised() {
        for tag in ["es", "es-ES", "es_ES.UTF-8", "es-419", "ES_mx", "es@euro"] {
            assert!(is_spanish(tag), "{tag}");
        }
        for tag in ["en-US", "en_GB.UTF-8", "et-EE", "", "C", "POSIX", "est"] {
            assert!(!is_spanish(tag), "{tag}");
        }
    }

    #[test]
    fn locale_tags_choose_the_language() {
        for (tag, lang) in [
            ("es_ES.UTF-8", Lang::Es),
            ("de-DE", Lang::De),
            ("de:en", Lang::De),
            ("pt_BR.UTF-8", Lang::PtBr),
            ("nn_NO", Lang::Nb),
            ("iw-IL", Lang::He),
            ("zh-CN", Lang::ZhHans),
            ("zh_TW.UTF-8", Lang::ZhHant),
            ("zh-Hans-HK", Lang::ZhHans),
            ("zh-Hant", Lang::ZhHant),
            ("et-EE", Lang::En),
            ("C", Lang::En),
            ("", Lang::En),
        ] {
            assert_eq!(from_tag(tag), lang, "{tag}");
        }
    }

    #[test]
    fn every_catalog_translates_the_same_strings_as_spanish() {
        for lang in Lang::ALL {
            if matches!(lang, Lang::En | Lang::Es) {
                continue;
            }
            let catalog = catalog(lang);
            assert_eq!(catalog.len(), SPANISH.len(), "{}", lang.code());
            assert_eq!(
                lang.catalog_text().lines().count(),
                SPANISH.len(),
                "{}",
                lang.code()
            );
            for (english, _) in SPANISH {
                let text = catalog.get(english).copied().unwrap_or_default();
                assert!(!text.is_empty(), "{}: {english}", lang.code());
                assert_eq!(
                    text.matches("{}").count(),
                    english.matches("{}").count(),
                    "{}: {english}",
                    lang.code()
                );
            }
        }
    }

    #[test]
    fn the_table_is_sorted_without_duplicates() {
        for pair in SPANISH.windows(2) {
            if let [(a, _), (b, _)] = pair {
                assert!(a < b, "{a:?} must come before {b:?} and appear once");
            }
        }
    }

    /// The English literal each `tr(` / `trf(` call takes, wherever the call
    /// breaks its line: rustfmt moves a long literal below the parenthesis.
    fn literal_arguments(text: &str) -> Vec<String> {
        let mut found = Vec::new();
        for marker in ["tr(", "trf("] {
            for (at, _) in text.match_indices(marker) {
                let before = text[..at].chars().next_back();
                if before.is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
                    continue;
                }
                let rest = text[at + marker.len()..].trim_start();
                let Some(rest) = rest.strip_prefix('"') else {
                    continue;
                };
                let mut end = None;
                let mut escaped = false;
                for (i, c) in rest.char_indices() {
                    if escaped {
                        escaped = false;
                    } else if c == '\\' {
                        escaped = true;
                    } else if c == '"' {
                        end = Some(i);
                        break;
                    }
                }
                if let Some(end) = end {
                    found.push(rest[..end].to_string());
                }
            }
        }
        found
    }

    #[test]
    fn every_interface_string_has_spanish() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut missing = Vec::new();
        let mut stack = vec![src];
        while let Some(dir) = stack.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.file_name().is_some_and(|n| n == "i18n.rs") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap();
                for english in literal_arguments(&text) {
                    if SPANISH
                        .binary_search_by(|(en, _)| en.cmp(&english.as_str()))
                        .is_err()
                    {
                        missing.push(format!("{}: {english}", path.display()));
                    }
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(
            missing.is_empty(),
            "untranslated strings:\n{}",
            missing.join("\n")
        );
    }

    #[test]
    fn placeholders_fill_in_order() {
        set(Lang::Es);
        assert_eq!(trf("{} replies", &["3"]), "3 respuestas");
        assert_eq!(tr("not in the table"), "not in the table");
        set(Lang::En);
        assert_eq!(trf("Message #{}", &["general"]), "Message #general");
        set(Lang::Es);
    }
}
