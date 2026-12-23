# LocalGit — Service, MCP et bureau

## Installation en service Windows

Exécuter `npm run build`, `cargo build --locked --release` puis `windows\Package.ps1`. Extraire `target\LocalGit-Windows-x64.zip` et lancer `Install.ps1` dans PowerShell administrateur sous le compte cible. Le service LocalGit démarre automatiquement sous ce compte, qui doit disposer du droit « Ouvrir une session en tant que service ».

Les programmes sont dans `D:\Logiciels\LocalGit`. Si le catalogue portable existe, le fichier `use-portable-profile` indique aux programmes de continuer à utiliser ce catalogue. Si le serveur utilisateur est actif, redémarrer Windows pour prendre le relais. Pour Codex, utiliser `D:\Logiciels\LocalGit\localgit-mcp.exe` sans variable LOCALGIT_PORTABLE. Vérifier le service avec `Get-Service LocalGit`.

## Installation utilisateur facultative sans service

Après `build.cmd`, exécuter `powershell.exe -NoProfile -File windows\InstallUser.ps1`. Le programme vérifie la compilation et copie les exécutables dans `%LOCALAPPDATA%\Programs\LocalGit`. Le raccourci LocalGit dans `shell:startup` démarre le serveur et les notifications en arrière-plan à l’ouverture de session Windows. Ouvrir le bureau depuis le menu Démarrer. Cette installation ne crée aucun service système. Pour tester la reprise avec un profil temporaire, exécuter `node test-startup.mjs --installed`.

Dans PowerShell, depuis le dossier personnel, enregistrer le serveur dans Codex avec `codex mcp add localgit --env LOCALGIT_PORTABLE=1 -- "$env:LOCALAPPDATA\Programs\LocalGit\localgit-mcp.exe"`. Les consignes générales de push sont dans `~/.codex/AGENTS.md`. Ce projet utilise sa propre compilation via `.codex/config.toml`.

Avant le premier push, sélectionner le dépôt dans LocalGit, ouvrir le compte en haut à droite, associer le compte voulu, puis choisir **Associer ou publier** et confirmer la destination existante. Les branches main et master sont protégées par défaut. Ouvrir **Codex** pour examiner chaque demande. Seul l’état `completed` confirme la réussite.

La recette avec comptes réels, le service Windows au démarrage et les mesures de performance restent à valider (voir PLAN.md, section 8).

## Comptes GitHub et GitLab

La connexion s’effectue en console, dans le même profil que le service. Le jeton est stocké dans le Gestionnaire d’identifiants Windows (`LocalGit/<Fournisseur>:<id>`). SQLite ne conserve que le fournisseur, le login, le nom et l’adresse de commit.

- **OAuth (flux appareil)** — Créer une application OAuth avec le Device Flow activé, puis définir son identifiant public : `LOCALGIT_GITHUB_CLIENT_ID` ou `LOCALGIT_GITLAB_CLIENT_ID`. Portées demandées : GitHub `repo user:email admin:public_key`, GitLab `api read_user write_repository`. LocalGit affiche l’URL et le code, puis attend l’autorisation dans le navigateur.
- **PAT** — Saisie masquée dans la console.

Après lecture du profil, LocalGit affiche le compte et l’adresse de commit retenue, puis demande confirmation (`O`).

```powershell
$env:LOCALGIT_PROFILE = "$env:LOCALAPPDATA\LocalGit-Catalogue"
$env:LOCALGIT_GITHUB_CLIENT_ID = "<identifiant public>"
.\target\delivery\localgit-service.exe --connect GitHub oauth
.\target\delivery\localgit-service.exe --connect GitLab pat
```

Vérifier ensuite par MCP `account_list`, puis `remote_list` avec l’identité `GitHub:<id>`.

## Service et MCP du catalogue

Le profil Cargo `delivery` dérive de `dev` et garde les exécutables séparés des sessions debug ouvertes. Depuis la racine, avec Rust et Node disponibles et les dépendances npm installées, exécuter dans PowerShell

```powershell
cargo build --locked --profile delivery -p localgit-service -p localgit-mcp
cargo test --locked --profile delivery -p localgit-service
node test-repositories.mjs
```

Pour une session indépendante, démarrer le service dans une console utilisateur et arrêter par Ctrl+C. Choisir une racine existante réservée aux projets de confiance. Les commandes Git peuvent utiliser la configuration des dépôts. Les diffs peuvent contenir des données sensibles.

```powershell
$env:LOCALGIT_PROFILE = "$env:LOCALAPPDATA\LocalGit-Catalogue"
$env:LOCALGIT_ROOT = "$HOME\source\repos"
.\target\delivery\localgit-service.exe --console
```

Configurer le client stdio avec le chemin absolu de `target\delivery\localgit-mcp.exe` et le même `LOCALGIT_PROFILE`. Le profil dédié désactive le démarrage automatique. La configuration Codex du projet vise `target\delivery\localgit-mcp.exe`.

Le service authentifie POST /v1/repositories. SQLite conserve les chemins et libellés locaux dans preferences.sqlite. Sans LOCALGIT_ROOT au démarrage du service, le catalogue est indisponible.

| Outil MCP | Paramètres et effet |
|---|---|
| repo_scan | Dépôts et candidats dans les sous-dossiers de `folder` (relatif à la racine ou absolu, racine par défaut), sans inscription automatique. Les dossiers illisibles sont ignorés et le contenu d’un dépôt trouvé n’est pas parcouru. Limite de 20 000 dossiers. Les noms cachés commençant par un point, liens redirigés et worktrees avec fichier .git sont exclus. |
| repo_create | name relatif, identity obligatoire, branch facultative (main). Crée un nouveau dossier vide dans un parent existant. En cas d’échec après création, le dossier reste sur disque. |
| repo_import | name relatif et identity. Réutilise l’identifiant si le libellé correspond. Les composants acceptent lettres, chiffres, espaces, points internes, tirets et traits de soulignement. |
| repo_list | Dépôts enregistrés avec id, name et identity. |
| repo_init | Initialise un dossier existant avec name, identity et branch. Refuse un dépôt existant ou imbriqué. |
| repo_bind | Associe un projet propriétaire/nom à un dépôt par son id. La création d’un projet privé vide exige create_private=true. Aucun fichier envoyé. |
| repo_stage_all | Indexe les changements et fichiers non ignorés. Vérifier repo_context avant de demander le commit de l’index. |
| repo_status, repo_branches, repo_history, repo_timeline, repo_diff, repo_revision, repo_compare, repo_blame, repo_files, repo_changes, repo_summary | Lectures par id numérique. Sortie limitée à 2 Mo, historique par pages de 100. |
| account_list, remote_list | Comptes connectés sans secrets, projets accessibles au compte. |
| repo_clone, repo_fetch, repo_pull | Clone complet avec le compte choisi (HTTPS ou ssh=true), fetch, pull en avance rapide uniquement. |
| repo_branch_create | Crée une branche sans changer les fichiers. |
| watch_save, space_save, repo_settings | Dossiers surveillés (smart, automatic, manual, off), espaces, tags, favoris et synchronisation. |
| request_operation, request_status | Demande de commit, push, rebase, switch, rename, delete, merge, reset, cherry_pick ou revert. MCP ne peut qu’ouvrir et suivre la demande. |

Seul un push passe en attente de validation via request_operation. Seul le bureau peut l’autoriser et un changement de contenu invalide la demande. Les écritures locales, y compris les commits et les opérations destructives, s’exécutent immédiatement sous réserve des protections de branche. Les commits utilisent l’auteur du compte associé sans modifier la configuration globale.

## Bureau de démonstration

Double-cliquer sur **Bureau.cmd** après compilation. Le lanceur attend que l’API réponde avant d’ouvrir le bureau. Fermer le bureau laisse le service actif.

Le lanceur et MCP réutilisent le service actif ou demandent son démarrage à Windows. En debug uniquement, si Windows indique que le service est absent (1060), ils lancent `localgit-service.exe --console` en arrière-plan depuis le dossier de l’adaptateur. Aucun service Windows n’est installé. Les refus d’accès restent bloquants. Pour obtenir le PID, lancer `target\debug\localgit-mcp.exe --ensure`. Pour arrêter cette instance de développement, terminer le processus localgit-service.exe correspondant dans le Gestionnaire des tâches. Le prochain appel MCP pourra le relancer.

## Compilation et essais

Windows x64, MSVC avec SDK Windows, WebView2, Edge, Git, Rust stable MSVC et Node.js avec npm. Versions testées avec Rust 1.100.1, Node 26.12 et Git 2.55.0.windows.5. Le lanceur utilise aussi la chaîne Rust locale si elle existe dans .tools.

```powershell
.\build.cmd
npm test
# Sur une machine sans service LocalGit installé, avec un profil temporaire
node test-startup.mjs
.\Bureau.cmd
```

Le test lance les exécutables debug sur un profil temporaire, utilise le SDK MCP en stdio, contrôle REST et WebSocket et pilote WebView2 avec Playwright. Le port de diagnostic est réservé à cet essai. Les captures dans `captures/` comparent Bureau à gauche et le client à droite. Pour le serveur seul, utiliser `cargo build -p localgit-service` puis `target/debug/localgit-service.exe --console`. Pour MCP, utiliser `cargo build -p localgit-mcp`. Pour le bureau, lancer `npm run build` puis `cargo build -p localgit-desktop` depuis la racine.

## Contrat et limites de la démo P2 initiale

- Le service Rust détecte Git au lancement. Seul le thème est persisté dans SQLite. Le bureau Svelte/TypeScript gère l’en-tête, la connexion et le thème. Le reste de Bureau utilise encore le JavaScript de démonstration extrait de la référence. Dépôts, comptes, validations et commandes Git sont fictifs. Ne saisir aucun secret.
- REST sur 127.0.0.1 à port dynamique. GET /v1/state fournit le mode, la version de Git, le thème et une liste vide de validations. PUT /v1/theme attend un objet avec un booléen dark. WebSocket /v1/events signale settings.changed. Le bureau relit l’état après chaque connexion et événement.
- Le fichier session dans %LOCALAPPDATA%\LocalGit contient le port et une clé de session aléatoire renouvelée à chaque démarrage. Ne pas le partager. L’isolation repose sur les droits du profil Windows. Le service et ses clients doivent utiliser le même profil. LOCALGIT_PROFILE réserve un répertoire isolé aux tests et désactive la relance SCM depuis MCP.
- Le binaire sans argument cible le gestionnaire de services Windows, nom LocalGit. L’enregistrement et le démarrage automatique restent prévus avec l’installateur. Ne pas utiliser LocalSystem. Les droits de démarrage, le profil du compte de service et le coffre Windows restent à valider avant tout usage réel.
- MCP expose app_status, set_theme et les outils du catalogue ci-dessus. En cas d’indisponibilité il tente de démarrer le service installé et attend l’API. Configuration projet dans .codex/config.toml (binaire delivery, mode portable).
- Avant les données réelles, remplacer les gestionnaires HTML de simulation, supprimer la dérogation CSP script-src-attr, tester les droits par action et réaliser l’essai multi-compte P0.

## Premières mesures

Windows, 1440 × 900, build debug, données fictives, boucle locale, WebView2 avec diagnostic. Recherche disponible en 1,19 à 1,24 s sur deux essais après chauffe, 2,66 s au premier essai. La mesure inclut le raccordement Playwright. Environ 208 Mo privés cumulés pour le service, le bureau et WebView2 après interactions. Ce relevé dépasse la cible de 100 Mo. Refaire en release au repos sans diagnostic, avec mesure CPU, avant validation des budgets.

### Stash via MCP

`repo_stash_list` prend l’identifiant du dépôt et renvoie `stashes` avec `sha`, `selector` et `message`. Pour consulter le diff, appeler `repo_stash_show` avec `id` et la valeur complète de `sha` dans `target`.

Les écritures passent par `request_operation` avec `id`, puis par `request_status` avec le numéro de demande.

- `stash_push` accepte un `message` facultatif et `include_untracked: true` pour inclure les fichiers non suivis hors fichiers ignorés.
- `stash_apply` applique le stash indiqué par `target` et le conserve.
- `stash_pop` applique le stash indiqué par `target` et le supprime en cas de succès. En cas de conflit, vérifier les fichiers avant toute nouvelle tentative.
- `stash_drop` supprime immédiatement le stash indiqué par `target`. Une demande explicite est requise.

Pour apply et pop, `restore_index: true` tente aussi de rétablir l’index. Utiliser une empreinte complète et unique pour chaque cible. Ces opérations nécessitent une branche active.

### Création de PR et de MR

Sur demande explicite, appeler `repo_pr_create` avec le dépôt enregistré et deux branches déjà publiées sur le même projet. LocalGit utilise le compte associé et vérifie la destination configurée. La publication est immédiate, sans push ni fusion automatique.

```json
{"id": 42, "source": "feature/export", "target": "main", "title": "Ajouter l’export CSV", "body": "Ajoute un export depuis la liste des projets.", "draft": true}
```

`body` et `draft` sont facultatifs. Par défaut, la demande est prête pour revue. Le résultat contient `number` et `url`. En cas de coupure pendant la création, vérifier les demandes existantes avant de relancer.
