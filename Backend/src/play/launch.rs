use tauri::{Emitter, Manager};

use crate::instances::crud::instance_dir;
use crate::db;
use crate::minecraft::{launcher, server_ping};
use crate::state::SharedState;

/// Tout ce qu'il faut savoir d'une instance pour la démarrer, une fois la
/// configuration JVM reliée prise en compte.
///
/// Extrait de `launch_game` le jour où l'essai de compatibilité
/// (`instances::health::compat`) a eu besoin des mêmes valeurs : deux
/// lectures séparées de la même chose auraient fini par diverger, et l'essai
/// aurait alors testé une configuration que personne ne joue.
pub(crate) struct LaunchConfig {
    pub instance: crate::instances::crud::Instance,
    pub jvm_vendor: String,
    pub jvm_custom_path: Option<String>,
    pub gc_policy: String,
    pub jvm_extra_args: String,
    pub jvm_args_mode: String,
    pub ram_mb: u32,
}

pub(crate) async fn resolve_launch_config(
    state: &SharedState,
    instance_id: &str,
) -> Result<LaunchConfig, String> {
    let yuyu_user_id = {
        let s = state.read().await;
        s.current_yuyu_user_id().unwrap_or(0)
    };

    let (instance, jvm_profile) = {
        let s = state.read().await;
        let db = s.db.lock().await;
        let row = db::instance_get(&db, instance_id, yuyu_user_id)
            .map_err(|e| e.to_string())?
            .ok_or("Instance introuvable")?;
        // Une config supprimée entre-temps laisse un id orphelin : on retombe
        // silencieusement sur les réglages de l'instance plutôt que d'échouer
        // le lancement — c'est le comportement par défaut du launcher, jamais
        // des drapeaux inattendus.
        let profile = row.jvm_profile_id.as_deref().and_then(|id| {
            db::jvm_profile_get(&db, id, yuyu_user_id).ok().flatten()
        });
        (row, profile)
    };
    let instance = crate::instances::crud::Instance {
        id: instance.id,
        name: instance.name,
        mc_version: instance.mc_version,
        loader: instance.loader,
        ram_mb: instance.ram_mb,
        favorite: instance.favorite,
        description: instance.description,
        jvm_vendor: instance.jvm_vendor,
        jvm_custom_path: instance.jvm_custom_path,
        gc_policy: instance.gc_policy,
        jvm_extra_args: instance.jvm_extra_args,
        jvm_args_mode: instance.jvm_args_mode,
        jvm_profile_id: instance.jvm_profile_id,
        icon: instance.icon,
        loader_version: instance.loader_version,
        window_custom: instance.window_custom,
        window_fullscreen: instance.window_fullscreen,
        window_width: instance.window_width,
        window_height: instance.window_height,
    };

    // Une config reliée remplace INTÉGRALEMENT le bloc JVM de l'instance —
    // pas de fusion des deux, qui donnerait une troisième configuration que
    // personne n'a écrite et rendrait tout benchmark ininterprétable. Sa RAM
    // reste facultative : la plupart des configs ne cherchent à imposer que
    // des drapeaux, et écraser la RAM choisie sur l'instance serait une
    // surprise.
    let (jvm_vendor, jvm_custom_path, gc_policy, jvm_extra_args, jvm_args_mode, ram_mb) = match &jvm_profile {
        Some(p) => (
            p.jvm_vendor.clone(),
            p.jvm_custom_path.clone(),
            p.gc_policy.clone(),
            p.all_args(),
            p.args_mode.clone(),
            p.ram_mb.unwrap_or(instance.ram_mb),
        ),
        None => (
            instance.jvm_vendor.clone(),
            instance.jvm_custom_path.clone(),
            instance.gc_policy.clone(),
            instance.jvm_extra_args.clone(),
            instance.jvm_args_mode.clone(),
            instance.ram_mb,
        ),
    };

    Ok(LaunchConfig {
        instance,
        jvm_vendor,
        jvm_custom_path,
        gc_policy,
        jvm_extra_args,
        jvm_args_mode,
        ram_mb,
    })
}

#[tauri::command]
pub async fn launch_game(
    state: tauri::State<'_, SharedState>,
    app: tauri::AppHandle,
    instance_id: String,
    p2p: Option<bool>,
    // Jouer avec le client intégré (LauncherAgent) ou sans lui. Absent =
    // avec : c'est le comportement de toujours, et l'agent se désactive de
    // lui-même là où il ne peut pas se charger (voir `agent_compat`).
    use_agent: Option<bool>,
    avoid_beta: Option<bool>,
    show_console: Option<bool>,
    connect_server: Option<String>,
    // Une partie de plus sur une instance qui tourne déjà (bouton « Lancer un
    // autre Minecraft » de l'accueil) : même dossier, même compte actif.
    extra: Option<bool>,
) -> Result<(), String> {
    // Sur téléphone, seule une instance Horizon se lance — avant même de
    // toucher au compte, pour que l'erreur dise la vraie raison.
    crate::security::phone::require_phone_instance(&state, &instance_id).await?;
    // Token rafraîchi s'il expire bientôt — voir account::fresh_session pour
    // ce qui bloque (session révoquée) ou non (Microsoft injoignable).
    let session = crate::account::minecraft::refresh_active(&state)
        .await?
        .ok_or("Aucun compte Minecraft actif — ajoute ou sélectionne un compte")?;

    let extra = extra.unwrap_or(false);
    // La clé de la partie (`state::instance_of`) : l'instance elle-même si
    // elle est libre, sinon `<id>~2`, `<id>~3`… Sans `extra`, une instance qui
    // tourne déjà est refusée comme avant : un double clic sur « Jouer » ne
    // doit pas lancer deux jeux.
    let run_id = {
        let s = state.read().await;
        if !extra && s.is_instance_running(&instance_id) {
            return Err(format!("L'instance {} est déjà en cours", instance_id));
        }
        if !s.running_instances.contains(&instance_id) {
            instance_id.clone()
        } else {
            (2u32..).map(|n| format!("{instance_id}~{n}")).find(|k| !s.running_instances.contains(k)).unwrap_or_default()
        }
    };
    let is_extra = run_id != instance_id;

    if state.read().await.compat_running.contains(&instance_id) {
        return Err("Un essai de compatibilité tourne déjà sur cette instance".to_string());
    }

    // Propriétaire de la ligne de session de jeu ouverte plus bas — les
    // statistiques sont par compte YuyuFrame, 0 quand personne n'est connecté.
    let yuyu_user_id = {
        let s = state.read().await;
        s.current_yuyu_user_id().unwrap_or(0)
    };

    let LaunchConfig {
        instance,
        jvm_vendor,
        jvm_custom_path,
        gc_policy,
        jvm_extra_args,
        jvm_args_mode,
        ram_mb,
    } = resolve_launch_config(&state, &instance_id).await?;

    let game_dir = instance_dir(&instance_id);
    tokio::fs::create_dir_all(&game_dir).await.map_err(|e| e.to_string())?;

    crate::integrations::analytics::capture("launch_started", serde_json::json!({
        "instance_id": &instance_id,
        "mc_version": &instance.mc_version,
        "loader": &instance.loader,
        "p2p": p2p.unwrap_or(false),
        "launcher_agent": use_agent.unwrap_or(true),
        "avoid_beta_dependencies": avoid_beta.unwrap_or(true),
        "connect_server": connect_server.is_some(),
        // "offline" = compte hors ligne (crack), "microsoft" = compte authentifié
        // Mojang/Microsoft — voir mc_add_offline (access_token sentinelle "offline").
        "account_type": if session.access_token == "offline" { "offline" } else { "microsoft" },
    }));

    // Open or reopen the console window (label unique par instance) — sauf si
    // l'utilisateur a désactivé l'affichage de la console dans les réglages.
    // Le jeu se lance identiquement dans les deux cas (log_to_console tombe
    // simplement en broadcast si aucune fenêtre n'écoute, voir progress.rs).
    //
    // Fin de l'id (pas le début) : depuis que l'id est `<nom-slugifié>-<code>`
    // (voir crud.rs gen_id), deux instances au nom similaire partagent le même
    // début (ex: "modpack-" pour "Modpack 1" et "Modpack 2") — prendre les 8
    // premiers caractères aurait fait collisionner leurs labels de fenêtre.
    // La fin est toujours le suffixe aléatoire, garanti unique.
    let tail_len = 8.min(instance_id.len());
    // Une partie de plus a sa propre console (`…-2`), sans fermer celle de la première.
    let run_suffix = run_id.split_once('~').map(|(_, n)| format!("-{n}")).unwrap_or_default();
    let window_label = format!("mc-console-{}{run_suffix}", &instance_id[instance_id.len() - tail_len..]);
    let show_console = show_console.unwrap_or(true);
    let console_ready = if show_console {
        if let Some(existing) = app.get_webview_window(&window_label) {
            let _ = existing.close();
        }
        // Enregistré AVANT le build() de la fenêtre : garantit qu'aucun signal
        // console_ready (invoqué par Console.tsx dès que son listener game_log
        // est attaché) ne peut arriver avant que ce Notify n'existe déjà dans
        // le registre — voir launcher::register_console_waiter.
        let ready = launcher::register_console_waiter(&window_label);

        // Une fenêtre à part n'existe que sur ordinateur : un téléphone n'en
        // affiche qu'une, et la Console y est une fenêtre de bureau.
        #[cfg(desktop)]
        let _ = tauri::WebviewWindowBuilder::new(
            &app,
            &window_label,
            tauri::WebviewUrl::App(std::path::PathBuf::from("console")),
        )
        .title(format!("Console — {}", instance.name))
        .inner_size(960.0, 620.0)
        .decorations(false)
        .build();

        Some(ready)
    } else {
        None
    };

    let (cancel_tx, cancel_rx) = tokio::sync::watch::channel(false);
    {
        let mut s = state.write().await;
        s.running_instances.insert(run_id.clone());
        s.launch_cancel.insert(run_id.clone(), cancel_tx);
        crate::state::RUNNING_GAMES.store(s.running_instances.len(), std::sync::atomic::Ordering::Relaxed);
    }
    let _ = app.emit("game_state", serde_json::json!({
        "running": true,
        "instance_id": &instance_id,
    }));

    // Discord Rich Presence — bascule sur "en jeu" (voir integrations/discord.rs). Clonés
    // AVANT le move de `instance` dans le bloc async ci-dessous (sinon plus
    // accessible ici). spawn_blocking : set_activity fait de l'IPC bloquante
    // (écriture sur la pipe/socket Discord), jamais directement sur le
    // runtime async.
    {
        let instance_name = instance.name.clone();
        let mc_version = instance.mc_version.clone();
        let loader = instance.loader.clone();
        let server_ip = connect_server.clone();
        tokio::task::spawn_blocking(move || crate::integrations::discord::set_playing(instance_name, mc_version, server_ip, loader));
    }

    let state_clone = state.inner().clone();

    tokio::spawn(async move {
        // Attend que Console.tsx ait fini d'attacher son listener game_log
        // avant d'émettre le moindre log — sans ça, un lancement rapide (tout
        // en cache, ex: 1.8.9 vanilla) peut atteindre les premiers
        // log_to_console() avant que le webview n'ait fini son démarrage
        // React, perdant silencieusement ces lignes (aucun listener encore
        // attaché côté frontend). Timeout de sécurité : ne bloque jamais
        // indéfiniment si Console.tsx ne signale jamais (vieux build frontend
        // sans cet appel, ou fenêtre fermée avant d'avoir eu le temps).
        // Rien à attendre si la console est désactivée (pas de fenêtre créée).
        if let Some(console_ready) = console_ready {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(5), console_ready.notified()).await;
        }

        // Instantané avant de démarrer : c'est le moment où une sauvegarde
        // sert, et celui auquel personne ne pense. Bloquant volontairement —
        // sauvegarder pendant que le jeu écrit déjà dans le monde donnerait
        // une copie incohérente — mais jamais fatal : une erreur ici
        // n'empêche pas de jouer.
        // Pas pour une partie de plus : la première écrit déjà dans les mondes.
        if !is_extra {
            crate::backup::commands::before_launch(&state_clone, &instance.id, &instance.name).await;
            // Ce qui a été changé sur un autre appareil (le téléphone, par
            // exemple) avant que le jeu ne lise sa config. Rien si l'instance
            // n'a jamais été synchronisée ici ; jamais bloquant au-delà de 30 s.
            crate::sync::push_pull::auto(&state_clone, &app, &instance.id, crate::sync::merge::Prefer::Remote).await;
        }

        let started_at = chrono::Utc::now().timestamp();

        // Le plein écran se repose à chaque lancement : le jeu réécrit
        // `options.txt` en quittant, donc en sortir une fois annulerait sinon
        // définitivement ce que l'instance demande. Seulement quand elle impose
        // sa fenêtre — sans ça, on effacerait le choix fait en jeu.
        if instance.window_custom {
            crate::instances::settings::options::force_fullscreen(&instance.id, instance.window_fullscreen).await;
        }

        let session_id: Option<i64> = {
            let s = state_clone.read().await;
            let db = s.db.lock().await;
            // Vérifié AVANT session_start (qui insère la ligne courante) —
            // sinon le count inclurait déjà ce lancement et ne serait jamais 0.
            let is_first_launch = db::instance_session_count(&db, &instance.id).unwrap_or(1) == 0;
            if is_first_launch {
                crate::integrations::analytics::capture("instance_first_launch", serde_json::json!({
                    "instance_id": &instance.id,
                    "mc_version": &instance.mc_version,
                    "loader": &instance.loader,
                }));
            }
            db::session_start(
                &db,
                yuyu_user_id,
                &instance.id,
                &instance.name,
                &instance.mc_version,
                &instance.loader,
            )
            .ok()
        };

        // Preuve de propriété du compte Minecraft puis signal « je suis en
        // jeu », en tâche de fond : le jeu ne les attend pas et se lance même
        // s'ils échouent. Coupé dès que la partie se termine.
        // Le compte de la partie est suivi : il peut changer en jeu (voir `game_link`).
        let presence = super::presence::spawn(state_clone.clone(), super::game_link::track(&run_id, session.clone()));

        let window_size = instance
            .window_custom
            .then_some((instance.window_width, instance.window_height));

        // Horizon n'est pas le jeu Java : il a sa propre installation, sa
        // propre préparation et son propre client (`launcher::horizon`). Tout
        // le reste de cette fonction — console, statistiques, fin de partie —
        // vaut pour lui aussi.
        // Sur téléphone il n'y a pas de Java : seules les instances Horizon
        // s'y jouent.
        let launched = if cfg!(target_os = "android") && instance.loader != launcher::horizon::LOADER {
            Err(anyhow::anyhow!(
                "Sur téléphone, seules les instances Horizon (Minecraft {}) se lancent",
                launcher::horizon::GAME_VERSION
            ))
        } else if instance.loader == launcher::horizon::LOADER {
            launcher::horizon::launch(
                app.clone(),
                launcher::horizon::HorizonLaunch {
                    mc_version: &instance.mc_version,
                    session: &session,
                    game_dir: &game_dir,
                    console_label: &window_label,
                    instance_id: &instance_id,
                    session_id,
                    connect_server: connect_server.as_deref(),
                    window_size,
                    pinned: &instance.loader_version,
                },
                cancel_rx,
            )
            .await
            .map(|()| Vec::new())
        } else { launcher::download_and_launch(
            &instance.mc_version,
            Some(&instance.loader),
            &session,
            ram_mb,
            &game_dir,
            app.clone(),
            p2p.unwrap_or(false),
            use_agent.unwrap_or(true),
            avoid_beta.unwrap_or(true),
            &window_label,
            &instance_id,
            &run_id,
            &instance.name,
            session_id,
            connect_server.as_deref(),
            cancel_rx,
            &jvm_vendor,
            jvm_custom_path.as_deref(),
            &gc_policy,
            &jvm_extra_args,
            &jvm_args_mode,
            &instance.loader_version,
            window_size,
            // Pas de sonde : ceci est une vraie partie.
            None,
        )
        .await };
        presence.abort();
        super::game_link::untrack(&run_id);

        match launched {
            Ok(warnings) if !warnings.is_empty() => {
                // Lancement réussi mais avec des libs/dépendances manquantes
                // (voir orchestrator::LoaderSetup) — le jeu peut planter ou
                // manquer une fonctionnalité sans que rien n'ait "échoué" au
                // sens strict, donc pas d'événement launch_error ici, mais
                // l'utilisateur doit quand même le savoir.
                tracing::warn!("Lancement de {} avec avertissements : {:?}", instance_id, warnings);
                let _ = app.emit("launch_warning", serde_json::json!({
                    "instance_id": &instance_id,
                    "warnings": warnings,
                }));
            }
            Ok(_) => {}
            Err(e) if e.to_string() == launcher::LAUNCH_CANCELLED_MSG => {
                crate::integrations::analytics::capture("launch_cancelled", serde_json::json!({
                    "instance_id": &instance_id,
                }));
                let _ = app.emit("launch_cancelled", &instance_id);
            }
            Err(e) => {
                tracing::error!("Erreur de lancement: {}", e);
                crate::integrations::analytics::capture("launch_error", serde_json::json!({
                    "instance_id": &instance_id,
                    "message": e.to_string(),
                }));
                // L'id de l'instance accompagne le message : plusieurs lancements
                // peuvent être en cours, l'accueil doit réinitialiser le bon.
                let _ = app.emit("launch_error", serde_json::json!({
                    "instance_id": &instance_id,
                    "message": e.to_string(),
                }));
            }
        }

        // Filet, pas règle : la fin est normalement écrite par
        // l'orchestrateur, seul à savoir si la partie s'est terminée par un
        // plantage. Ici on ne rattrape que les lancements qui ont échoué avant
        // même que la JVM démarre — `session_end_if_open` n'écrase jamais une
        // fin déjà écrite.
        if let Some(sid) = session_id {
            let ended_at = chrono::Utc::now().timestamp();
            let s = state_clone.read().await;
            let db = s.db.lock().await;
            let _ = db::session_end_if_open(&db, sid, ended_at, ended_at - started_at);
        }

        // L'instance reste « en jeu » tant qu'une autre de ses parties tourne.
        let still_running = {
            let mut s = state_clone.write().await;
            s.running_instances.remove(&run_id);
            s.launch_cancel.remove(&run_id);
            crate::state::RUNNING_GAMES.store(s.running_instances.len(), std::sync::atomic::Ordering::Relaxed);
            // Les amis voient la fin de la partie au prochain signal, qui part maintenant.
            crate::friends::presence::poke();
            // Discord Rich Presence — retour "dans le launcher" SEULEMENT si
            // plus AUCUNE instance ne tourne (any_running(), voir state.rs) :
            // plusieurs instances peuvent tourner en parallèle
            // (running_instances est un Set), fermer l'une d'elles ne doit
            // pas repasser la présence en idle si une autre est encore active.
            if !s.any_running() {
                tokio::task::spawn_blocking(crate::integrations::discord::set_idle);
            }
            s.is_instance_running(&instance_id)
        };
        // Déposée si la fenêtre a été fermée au lancement : c'est cet
        // événement qui remet l'interface à zéro et déclenche la demande
        // d'avis, et il tombe exactement pendant le seul moment où plus
        // personne n'écoute (voir app::pending). Rien tant qu'une autre
        // partie de l'instance tourne : elle est toujours « en jeu ».
        if still_running {
            return;
        }
        crate::app::pending::emit_or_stash(&app, "game_state", serde_json::json!({
            "running": false,
            "instance_id": &instance_id,
        }));

        // Les réglages changés pendant la partie partent vers les autres
        // appareils, en tâche de fond.
        {
            let (state, app, id) = (state_clone.clone(), app.clone(), instance_id.clone());
            tauri::async_runtime::spawn(async move {
                crate::sync::push_pull::auto(&state, &app, &id, crate::sync::merge::Prefer::Local).await;
            });
        }

        // La fenêtre a pu être fermée ou réduite au lancement : la partie
        // finie, elle revient. Le veilleur d'arrière-plan n'avait de raison
        // d'être que le temps de la partie — il s'efface avec elle, icône de
        // notification comprise.
        crate::app::tray::restore_after_game(&app);
    });

    Ok(())
}

/// Les instances qui tournent en ce moment.
///
/// L'interface tient sa propre liste, alimentée par les événements
/// `game_state`. Elle vit en mémoire de la webview — donc elle disparaît avec
/// elle quand « masquer au lancement » la ferme. La fenêtre recréée repartait
/// alors d'une ardoise vide et proposait de relancer une instance déjà en
/// train de tourner.
///
/// Le Rust, lui, n'a rien oublié : c'est lui qui tient la vérité (voir
/// `AppState::running_instances`). L'interface vient la lui demander à son
/// montage plutôt que de la déduire d'événements qu'elle n'a pas entendus.
#[tauri::command]
pub async fn running_instances(state: tauri::State<'_, SharedState>) -> Result<Vec<String>, String> {
    // Des instances, pas des parties : plusieurs parties d'une même instance
    // ne la font apparaître qu'une fois.
    let s = state.read().await;
    let ids: std::collections::BTreeSet<String> = s.running_instances.iter().map(|run| crate::state::instance_of(run).to_string()).collect();
    Ok(ids.into_iter().collect())
}

/// Liste les serveurs multijoueur enregistrés dans `servers.dat` de
/// l'instance (voir `minecraft::launcher::servers`) — utilisé pour proposer
/// un lancement direct sur l'un d'eux via `launch_game(connect_server: ...)`.
/// Liste vide (pas d'erreur) si l'instance n'a encore aucun serveur enregistré.
#[tauri::command]
pub async fn list_saved_servers(instance_id: String) -> Result<Vec<launcher::SavedServer>, String> {
    let game_dir = instance_dir(&instance_id);
    launcher::read_saved_servers(&game_dir)
}

/// Server List Ping (voir `minecraft::server_ping`) — MOTD, joueurs en ligne,
/// favicon et latence, affichés sur les cartes serveur de l'accueil.
#[tauri::command]
pub async fn ping_server(address: String) -> Result<server_ping::ServerPingInfo, String> {
    server_ping::ping_server(&address).await
}

#[derive(serde::Serialize)]
pub struct JvmConfigPreview {
    pub java_path: String,
    pub java_major: u32,
    pub jvm_args: Vec<String>,
}

/// P1-6 (audit launcher, Phase 6) — bouton "Voir la configuration appliquée"
/// des paramètres avancés d'instance : résout la JVM et génère les flags
/// exactement comme un vrai lancement (voir `preview_jvm_config`), sans
/// spawner Minecraft.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn preview_jvm_config(
    app: tauri::AppHandle,
    instance_id: String,
    mc_version: String,
    ram_mb: u32,
    jvm_vendor: String,
    jvm_custom_path: Option<String>,
    gc_policy: String,
    jvm_extra_args: Option<String>,
    jvm_args_mode: Option<String>,
) -> Result<JvmConfigPreview, String> {
    let game_dir = instance_dir(&instance_id);
    let (java_path, java_major, jvm_args) = launcher::preview_jvm_config(
        &instance_id, &mc_version, ram_mb, &game_dir, app,
        &jvm_vendor, jvm_custom_path.as_deref(), &gc_policy,
        jvm_extra_args.as_deref().unwrap_or(""),
        jvm_args_mode.as_deref().unwrap_or("append"),
    ).await.map_err(|e| e.to_string())?;
    Ok(JvmConfigPreview { java_path, java_major, jvm_args })
}

/// Demande l'annulation d'un lancement en cours — best-effort : coupe le
/// téléchargement au prochain point de contrôle s'il est encore en cours, ou
/// tue la JVM si elle a déjà démarré (voir les points de contrôle dans
/// `download_and_launch` et le `tokio::select!` autour de `child.wait()`).
#[tauri::command]
pub async fn cancel_launch(
    state: tauri::State<'_, SharedState>,
    instance_id: String,
) -> Result<(), String> {
    let s = state.read().await;
    // La partie la plus récente de l'instance : pendant le lancement d'un
    // Minecraft de plus, « Annuler » arrête celui-là, jamais le premier qui
    // est déjà en jeu.
    let run_number = |run: &str| run.split_once('~').and_then(|(_, n)| n.parse::<u32>().ok()).unwrap_or(1);
    let tx = s
        .launch_cancel
        .iter()
        .filter(|(run, _)| crate::state::instance_of(run) == instance_id)
        .max_by_key(|(run, _)| run_number(run))
        .map(|(_, tx)| tx)
        .ok_or("Aucun lancement en cours pour cette instance")?;
    let _ = tx.send(true);
    Ok(())
}

/// Invoquée par Console.tsx dès que son listener `game_log` est attaché —
/// débloque l'attente posée dans `launch_game` (voir `register_console_waiter`)
/// pour que le lancement ne commence à émettre des logs qu'une fois le
/// frontend prêt à les recevoir.
#[tauri::command]
pub async fn console_ready(console_label: String) -> Result<(), String> {
    launcher::signal_console_ready(&console_label);
    Ok(())
}

#[tauri::command]
pub async fn reload_agent() -> Result<(), String> {
    let appdata = std::env::var("APPDATA").map_err(|_| "Variable APPDATA introuvable".to_string())?;
    let trigger = std::path::Path::new(&appdata)
        .join("YuyuFrame")
        .join("p2p")
        .join("reload.trigger");

    if let Some(parent) = trigger.parent() {
        tokio::fs::create_dir_all(parent).await.map_err(|e| e.to_string())?;
    }

    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
        .to_string();

    tokio::fs::write(&trigger, ts).await.map_err(|e| e.to_string())?;
    Ok(())
}

/// État du client intégré (LauncherAgent) pour une instance — ce que la
/// fenêtre de l'agent, sur l'accueil, a besoin de savoir pour ne pas mentir.
///
/// L'interface ne peut pas le déduire : la liste des versions tissables vit
/// dans le code de l'agent, et la contrainte de JVM dans le launcher. Elle
/// demande donc, et met des mots sur la réponse dans la langue de
/// l'utilisateur.
#[derive(serde::Serialize)]
pub struct AgentStatus {
    /// `true` si l'agent se chargera pour cette instance (sous réserve de la
    /// JVM réellement obtenue au lancement, inconnue d'ici — voir
    /// `agent_compat::blocked_by`).
    pub available: bool,
    /// Ce qui l'en empêche, `null` quand rien ne l'empêche.
    pub block: Option<launcher::AgentBlock>,
    /// Version de Java qu'exige l'agent, pour l'expliquer sans la coder en
    /// dur dans l'interface.
    pub min_java: u32,
}

#[tauri::command]
pub fn launcher_agent_status(mc_version: String, loader: Option<String>) -> AgentStatus {
    let block = launcher::agent_blocked_by(&mc_version, loader.as_deref());
    AgentStatus {
        available: block.is_none(),
        block,
        min_java: launcher::AGENT_MIN_JAVA,
    }
}
