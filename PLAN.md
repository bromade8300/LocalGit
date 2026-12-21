# LocalGit — Plan de développement

Version de travail du 14 décembre 2026. Le nom LocalGit reprend celui du dossier du projet. GitLite était le premier nom envisagé.

## 1. Objectif et périmètre

**État de livraison au 14 décembre 2026.** Le service et MCP couvrent le catalogue local (création, scan, import, surveillance, espaces), les lectures Git, le clonage, fetch, pull en avance rapide, les branches et les demandes de commit, push, rebase et opérations destructives soumises à validation dans le bureau. La connexion GitHub et GitLab par OAuth appareil ou PAT stocke les jetons dans le coffre Windows. Les tests automatisés passent sur données fictives. Restent à valider avec de vrais comptes : OAuth, PAT, SSH, push et isolation multi-compte ; ainsi que l’installation du service Windows, le redémarrage, les notifications et les mesures de performance. Les critères de recette restent ouverts tant que ces essais manuels ne sont pas faits.

Créer un client Git de bureau inspiré de SourceTree, léger et rapide à utiliser. Un développeur doit pouvoir alterner entre ses projets personnels et professionnels sans changer manuellement d’identité Git.

| Version | Fonctionnalités |
|---|---|
| MVP | Connexion à GitHub.com et GitLab.com, plusieurs comptes par fournisseur, identité par dépôt |
| MVP | Création locale et distante, publication d’un projet existant, liste des dépôts accessibles, clonage et import |
| MVP | Sélection par bloc, Conventional Commits, diff, fetch, pull, push, branches, historique graphique et intégration MCP |
| 1.1 | Stash, résolution guidée des conflits, pull requests GitHub et merge requests GitLab |
| 1.2 | Statut, logs, relance et annulation des pipelines CI/CD et prise en charge de GitLab auto-hébergé |

## 2. Identité Git et authentification

Chaque dépôt est lié à un compte précis. Deux comptes du même fournisseur peuvent rester connectés simultanément.

La connexion à GitHub ou GitLab utilise OAuth par défaut ou un jeton d’accès personnel (PAT) saisi manuellement. Pour les échanges Git, chaque dépôt peut utiliser HTTPS ou SSH. LocalGit gère les clés SSH par compte. SSH couvre les échanges Git uniquement. Les appels aux API des fournisseurs utilisent OAuth ou un PAT.

LocalGit permet d’importer une clé SSH existante ou de générer une nouvelle paire pour un compte. Avant l’ajout, il affiche le fournisseur, le compte cible et l’empreinte de la clé. Après autorisation explicite, le service enregistre automatiquement la clé publique sur GitHub ou GitLab. La clé privée reste locale.

| Dépôt fictif | Compte associé | Adresse de commit |
|---|---|---|
| Projet personnel | GitHub personnel | Adresse privée GitHub |
| Projet client | GitLab professionnel | Adresse professionnelle vérifiée |
| Projet interne | GitHub professionnel | Adresse professionnelle vérifiée |

1. À la connexion, enregistrer le fournisseur, l’hôte et l’identifiant stable du compte. Récupérer le nom et les adresses de commit utilisables.
2. À la création, au clonage ou à l’import, privilégier le choix manuel par dépôt, puis la règle du dossier parent le plus proche, puis la détection par destination distante et droits d’accès. Le propriétaire peut être une organisation. Si les indices se contredisent ou si plusieurs comptes restent possibles, demander confirmation avant toute écriture ou tout transfert. Mémoriser le compte retenu. Un déplacement du dépôt ou une modification des règles ne doit jamais changer silencieusement le compte associé.
3. Afficher en permanence le compte actif. Avant un commit, afficher aussi le nom et l’adresse retenus. Utiliser une adresse vérifiée ou l’adresse privée fournie par la plateforme.
4. Pour chaque nouveau commit ordinaire, définir dans le processus Git les variables `GIT_AUTHOR_NAME`, `GIT_AUTHOR_EMAIL`, `GIT_COMMITTER_NAME` et `GIT_COMMITTER_EMAIL`. Ne jamais modifier la configuration Git globale.
5. Pour les échanges HTTPS, vérifier la destination effective et fournir uniquement les identifiants du compte associé. Empêcher tout repli automatique sur un autre compte. Si le remote change, revérifier l’association avant tout transfert.
6. En cas d’identité manquante ou ambiguë, bloquer l’écriture concernée et proposer de sélectionner un compte. Si le jeton expire, suspendre les opérations qui en dépendent. En SSH, vérifier la destination et utiliser uniquement la clé associée au compte retenu, sans repli sur une autre clé.
7. Hors ligne, autoriser les opérations locales avec une identité déjà validée et conservée localement. Indiquer que le compte n’a pas pu être revérifié.

La garantie couvre les opérations lancées par LocalGit. Les autres clients Git et le terminal restent indépendants. Préserver les auteurs des commits existants. L’attribution d’un commit et sa signature cryptographique sont deux fonctions distinctes.

## 3. Créer ou publier un dépôt

Le formulaire **Nouveau dépôt** propose le mode local, GitHub ou GitLab, le compte, le propriétaire ou groupe, le nom, la description, le dossier et la branche principale. La visibilité distante est privée par défaut. Tout nouveau projet démarre vide, sans modèle ni génération de README, licence ou `.gitignore`.

- **Nouveau projet** — Initialiser un dépôt vide sans commit initial. En mode distant, vérifier les droits et la disponibilité du nom, créer le dépôt vide, associer le compte et configurer le remote.
- **Projet existant** — Détecter le dépôt Git, conserver son historique et vérifier les remotes. Présenter les fichiers à publier. Ne jamais écraser un remote existant sans choix explicite.
- **Dépôt local** — Permettre de travailler hors ligne avec une identité configurée et de publier plus tard.
- **Clonage** — Lister les dépôts accessibles au compte choisi, filtrer par nom et sélectionner le dossier de destination. Effectuer un clone classique avec historique complet. Permettre de choisir la branche à ouvrir, avec la branche par défaut présélectionnée.

Si le premier push échoue après création distante, conserver le travail local et proposer de reprendre à cette étape sans recréer le dépôt.

### 3.1. Découverte des dépôts locaux

LocalGit propose l’import manuel d’un dépôt, le scan ponctuel d’un dossier et de ses sous-dossiers, ainsi que la surveillance automatique de dossiers configurés par l’utilisateur. Le service détecte les nouveaux dépôts même lorsque le front est fermé. Les trois modes partagent la même liste de dépôts et évitent les doublons.

Chaque dossier surveillé possède une règle d’enregistrement des dépôts détectés. Pour des dossiers imbriqués, la règle du dossier le plus proche s’applique.

- **Automatique** — Enregistrer immédiatement le dépôt. Si le compte reste indéterminé, bloquer les opérations nécessitant une identité jusqu’à sa confirmation.
- **Manuel** — Notifier l’utilisateur et attendre sa validation avant l’enregistrement.
- **Intelligent** (valeur par défaut proposée) — Enregistrer automatiquement le dépôt si un seul compte est identifié sans ambiguïté. Sinon, le laisser en attente de confirmation.

#### Import manuel de plusieurs dépôts (à prévoir)

Dans **Ajouter → Importer**, afficher une case à cocher par dépôt détecté, un compteur et les actions **Tout sélectionner** et **Tout désélectionner**. Conserver les choix par chemin pendant le scan. « Tout sélectionner » coche uniquement les résultats déjà affichés.

Le champ Dossier reste utilisable pour un import individuel. Dès qu’une case est cochée, le bouton **Importer (N)** traite uniquement les dépôts cochés avec l’identité affichée. Le dossier de recherche n’est jamais ajouté implicitement.

Réutiliser `repo_import` pour chaque chemin distinct, afficher la progression et désactiver la soumission pendant le traitement. Ignorer les dépôts déjà enregistrés et poursuivre après une erreur. Afficher le bilan des imports, doublons et échecs avec le motif par chemin. Permettre de relancer uniquement les échecs.

### 3.2. Organisation des dépôts

LocalGit propose une liste de dépôts, une arborescence des dossiers physiques et des espaces de travail personnalisés. Les espaces regroupent les dépôts indépendamment de leur emplacement sur le disque. Classer un dépôt dans un espace ne déplace aucun fichier et ne modifie pas le compte associé.

Un dépôt peut appartenir à plusieurs espaces sans duplication physique. Chaque espace combine les ajouts manuels et les règles de classement automatique par dossier, compte, organisation ou tag. Un dépôt qui remplit plusieurs critères dans un même espace n’y apparaît qu’une fois.

L’utilisateur peut retrouver ses dépôts grâce aux favoris, aux dépôts récents, à la recherche, aux filtres et aux tags.

### 3.3. Vue globale des dépôts

Sans ouvrir chaque dépôt, l’utilisateur peut choisir les colonnes visibles, trier et filtrer les dépôts. Des indicateurs visuels signalent les conflits et les échecs de pipeline.

| Groupe | Informations disponibles |
|---|---|
| Projet | Nom, branche active, compte associé, dernière activité |
| État Git | Fichiers modifiés, commits à pousser et à récupérer, conflits, nombre de stash |
| Plateforme | Pull requests ou merge requests ouvertes, état des pipelines CI/CD, issues ouvertes |

Le service actualise les données en arrière-plan à une fréquence configurable. Afficher la date de dernière actualisation et distinguer une donnée indisponible d’un compteur à zéro. Le calendrier de livraison des indicateurs liés aux versions 1.1 et 1.2 reste à préciser.

### 3.4. Synchronisation automatique

Chaque espace et chaque dépôt peuvent définir un mode de synchronisation et sa fréquence. Le mode manuel désactive la synchronisation automatique. Le mode fetch actualise les références distantes sans modifier les fichiers locaux. Le mode pull autorise uniquement une avance rapide sur une branche suivie, avec un arbre de travail et un index propres. Si ces conditions ne sont pas réunies, le service signale que la mise à jour nécessite une intervention. Aucun mode ne déclenche de push automatique.

Le réglage explicite du dépôt prime sur les règles des espaces. À défaut, le service retient le mode le plus restrictif parmi les espaces concernés, dans l’ordre suivant : manuel, fetch, puis pull. Pour un même mode automatique, il retient l’intervalle le plus long. Sans règle applicable, la valeur par défaut proposée est un fetch toutes les cinq minutes.

### 3.5. Notifications

Notifier les erreurs, les conflits, les validations requises, les nouveaux commits distants, les changements de branche et l’activité des PR/MR, des issues et des pipelines CI/CD.

LocalGit utilise uniquement les notifications natives Windows, sans centre de notifications intégré ni icône dans la zone de notification. Une demande de push de Codex déclenche une notification même lorsque le front est fermé. Un clic ouvre la demande dans le client graphique pour examiner le diff. Ni le clic ni la fermeture de la notification ne valent approbation. La demande reste accessible dans le client si Windows masque la notification.

## 4. Architecture proposée

Windows est la première cible. Le backend s’exécute dans un service Windows local indépendant. Le client graphique et l’adaptateur MCP sont deux clients distincts de son API locale versionnée. Ils se compilent et se lancent indépendamment. Le service ne dépend d’aucun composant graphique. Fermer le client graphique laisse le service actif.

L’installateur configure le service en démarrage automatique au démarrage de Windows, sans lancer le client graphique. Le service reste actif même en cas d’inactivité. Si le service est arrêté, Codex peut le relancer via MCP.

| Composant | Choix envisagé |
|---|---|
| Application de bureau | Tauri 2 et WebView2 |
| Interface | Svelte et TypeScript |
| Service Windows | Rust, propriétaire du moteur Git, des comptes, du stockage et des validations |
| Communication locale | API REST versionnée pour les commandes et les consultations, WebSocket pour les événements en temps réel |
| Opérations Git | Git CLI, installé et détecté au démarrage |
| Préférences et associations dépôt-compte | SQLite |
| Connexion | OAuth par défaut ou PAT pour les API et HTTPS, clés SSH par compte pour Git |
| Jetons | Gestionnaire d’identifiants Windows, une entrée par compte |
| Services distants | API REST GitHub et GitLab |

Isoler le moteur Git, la gestion des identités et les adaptateurs GitHub et GitLab. Ne jamais enregistrer les jetons dans SQLite, les URL de remote, les arguments de commande ou les journaux. Prévoir une démo locale avec dépôts temporaires et fournisseurs simulés.

Le service écoute uniquement sur l’interface de bouclage. Il authentifie les clients REST et WebSocket et contrôle leurs droits par utilisateur et par action. Les événements signalent notamment la progression des clonages, les changements d’état des dépôts et les demandes de validation. À la reconnexion, le client récupère par REST l’état courant et les validations en attente.

### 4.1. Intégration Codex — mode obligatoire

Pour tout dépôt enregistré, Codex doit passer exclusivement par LocalGit pour toutes les opérations Git, y compris les lectures (`status`, `diff`, historique). Codex peut modifier les fichiers et lancer les tests directement. Seul le moteur LocalGit invoque Git CLI pour son compte.

Si LocalGit est indisponible, si un outil manque ou si une opération échoue, Codex arrête la séquence Git et indique le blocage. Aucun repli sur Git direct, un autre client ou les API des fournisseurs.

L’adaptateur MCP peut démarrer le service déjà installé à la demande de Codex, sans ouvrir le front. Si le service démarre déjà, attendre sa disponibilité. Vérifier que l’API répond avant de transmettre la requête. En cas de refus de démarrage ou de délai dépassé, signaler l’erreur sans repli. Documenter la règle dans les instructions de Codex. Les jetons restent côté service.

Le front et l’adaptateur MCP n’accèdent directement ni à Git, ni à SQLite, ni aux jetons. Valider en P0 les droits de démarrage et l’accès au coffre Windows dans le contexte utilisateur. Les commandes Git et les hooks doivent s’exécuter avec les droits de l’utilisateur concerné, sans privilèges système.

L’adaptateur MCP doit couvrir toutes les fonctionnalités de LocalGit à mesure de leur livraison, y compris les comptes, les espaces, les réglages, les conflits, les revues et la CI/CD. Pour une action réservée à l’utilisateur, Codex peut ouvrir une demande et suivre son état. Il ne peut ni récupérer les secrets ni approuver ses propres demandes.

### 4.2. Validation des opérations de Codex

Le service demande une validation humaine distincte avant chaque commit, chaque push et chaque opération destructive, même si une autre commande les déclenche. Pour un commit, présenter l’identité, la branche, les blocs sélectionnés et le message. Pour une action destructive, présenter les références et les modifications susceptibles d’être perdues. Tout changement du contenu approuvé invalide l’accord. Un refus arrête la séquence sans exécuter l’action refusée.

Chaque push demandé par Codex nécessite une approbation explicite dans LocalGit, même si la demande initiale mentionne le push. LocalGit affiche le dépôt, le compte, la destination, les branches source et cible, les commits à envoyer et leur diff cumulé. La validation porte sur cet envoi uniquement. Si son contenu ou sa destination change, LocalGit demande une nouvelle validation.

Le service conserve les demandes en attente même si le front est fermé. Seule une validation humaine depuis le client graphique autorise l’envoi. L’adaptateur MCP peut consulter le statut mais ne peut pas approuver. En cas de refus, Codex arrête la séquence et conserve les commits locaux.

### 4.3. Plateformes et mises à jour

Livrer Windows en premier. Isoler la gestion du service, du coffre, des notifications et de l’installation derrière des interfaces pour permettre un futur portage Linux et macOS. Télécharger automatiquement les mises à jour et attendre la validation de l’utilisateur avant installation. Coordonner les versions du service, du client et de l’adaptateur MCP sans interrompre une opération Git en cours.

## 5. Interface et simplicité d’usage

- **Accueil** — Parcourir la liste, l’arborescence ou les espaces de travail, accéder aux favoris et aux dépôts récents, rechercher, filtrer par tag, créer, importer ou cloner.
- **Dépôt** — Afficher la branche, le compte, les changements, les différences et le graphe des commits. Donner un accès direct aux actions courantes.
- **Comptes** — Connecter plusieurs profils, vérifier leurs adresses et modifier les associations.

Prévoir les raccourcis clavier, les thèmes clair et sombre, le chargement progressif de l’historique et l’actualisation à la demande. Éviter les interrogations réseau permanentes.

Présenter trois prototypes interactifs haute fidélité avec captures Playwright. Attendre la validation graphique explicite avant d’implémenter l’interface cible. Comparer ensuite les captures de l’application à la référence retenue.

### 5.1. Travail sur le code

- **Commit** — Sélectionner les modifications par bloc de diff. Construire le message avec un formulaire Conventional Commits proposant type, portée facultative, description, corps et mention de rupture de compatibilité.
- **Branches** — Créer, changer, renommer et supprimer une branche. Proposer merge, rebase classique et interactif, cherry-pick, revert et reset. Appliquer les protections configurables côté service, y compris pour MCP.
- **Historique** — Afficher le graphe avec recherche et filtres avancés. Comparer deux commits, consulter l’historique d’un fichier et identifier le dernier commit ayant modifié chaque ligne avec blame.
- **Diff** — Proposer les vues unifiée et côte à côte, la coloration syntaxique, les différences mot à mot, la comparaison d’images et la détection des fichiers binaires.
- **Conflits** — Prévoir Codex comme intervenant habituel. Via MCP, lui donner accès à la base commune, aux deux versions et aux blocs en conflit. Permettre de soumettre la résolution, vérifier les conflits restants et présenter le diff avant validation du commit. Proposer aussi un éditeur intégré à trois panneaux, la résolution par bloc et un éditeur externe.

### 5.2. GitHub et GitLab

- **PR/MR** — Permettre la création sur demande, la consultation, la revue du code, les commentaires par ligne, le suivi des vérifications, l’approbation et la fusion. Un push seul ne crée aucune PR/MR. Le flux direct reste disponible selon les protections de branche.
- **CI/CD** — Afficher le statut et les logs des pipelines, permettre la relance et l’annulation. Reporter la gestion détaillée des jobs, les artefacts et le déclenchement de nouveaux pipelines jusqu’à l’expression d’un besoin.

## 6. Objectifs de performance

Ces seuils sont des hypothèses à valider sur un poste Windows de référence.

| Mesure | Cible |
|---|---:|
| Mémoire au repos, processus WebView2 inclus | < 100 Mo |
| Démarrage à froid jusqu’à l’accueil utilisable | < 2 s |
| Taille de l’installateur hors dépendances | < 20 Mo |
| CPU moyen au repos | < 1 % |
| Ouverture d’un dépôt courant jusqu’au premier affichage utilisable | < 500 ms |
| Création distante hors authentification, sur réseau de référence | < 30 s |

Documenter le poste, les versions, le réseau et la taille des dépôts. Répéter les mesures à froid et à chaud. Tester séparément un dépôt de plus de 100 000 commits. Revoir la pile technique si le prototype minimal dépasse déjà les budgets.

## 7. Planning prévisionnel

| Phase | Livrable et critère de sortie | Charge |
|---|---|---:|
| P0 | Cahier des charges, architecture et essai isolé de sélection d’identité avec deux comptes | 1 j |
| P1 | Trois prototypes, captures et choix graphique validé | 2 j |
| P2 | Service Windows autonome, API locale, adaptateur MCP, client Tauri séparé et premières mesures | À réestimer |
| P3 | Connexion aux deux fournisseurs et tests d’isolation des comptes | 4 j |
| P4 | Création, import, publication et clonage avec reprise après erreur | 2 j |
| P5 | Commit, synchronisation et branches sur dépôts de test | 4 j |
| P6 | Historique graphique progressif et visualisation des différences | 3 j |
| P7 | Tests de bout en bout, mesures, corrections, documentation et installateur Windows | 3 j |
| **MVP** | **Estimation initiale de 22 j à revoir avec le service et MCP** | **À réestimer** |

Les durées initiales restent indicatives. Réestimer les phases selon le périmètre validé, notamment les validations MCP, les opérations Git avancées et les mises à jour coordonnées. Conserver le découpage prévisionnel des versions 1.1 et 1.2 pour les conflits, les PR/MR et les pipelines.

## 8. Recette du MVP

- [ ] Créer un dépôt vide, puis cloner un dépôt existant sur une branche secondaire avec son historique complet.
- [ ] Sélectionner un bloc sur deux dans un même fichier. Vérifier le message Conventional Commits et la conservation du bloc non sélectionné.
- [ ] Via MCP, refuser séparément un commit, un push et un reset destructif. Vérifier que le service n’exécute pas l’action refusée. Vérifier la couverture MCP de chaque fonction livrée.
- [ ] Tester les protections de branche depuis le front et MCP, le rebase interactif, le graphe filtré, la comparaison, le blame et les deux vues du diff sur texte, images et binaires.
- [ ] Vérifier que le téléchargement d’une mise à jour ne déclenche aucune installation sans validation et qu’une opération Git en cours se termine avant le redémarrage.

- [ ] Front fermé, demander un push via Codex. Vérifier que la notification Windows ouvre la bonne demande sans autoriser le push. Fermer une autre notification et vérifier que la demande reste accessible et en attente.

- [ ] Associer un dépôt à deux espaces configurés en pull et en fetch. Vérifier que le fetch prévaut, puis que le mode manuel prévaut sur les deux. Vérifier que le réglage explicite du dépôt prime et qu’à mode égal, l’intervalle le plus long est retenu en l’absence de réglage du dépôt.

- [ ] Vérifier les fréquences par espace et par dépôt, la désactivation en mode manuel et la conservation des fichiers locaux en mode fetch. Tester le pull sur une branche propre en avance rapide, puis avec des modifications locales ou un historique divergent. Vérifier qu’aucun push automatique ne part.

- [ ] Vérifier le choix des colonnes, le tri et les filtres de la vue globale sur plusieurs dépôts. Couper le réseau et vérifier que les données distantes indisponibles ne sont pas présentées comme des compteurs à zéro.

- [ ] Ajouter manuellement un dépôt à un espace et le faire apparaître dans deux autres par des règles de compte et de tag. Vérifier qu’il reste unique sur disque et dans chaque espace, même si plusieurs règles correspondent.

- [ ] Regrouper deux dépôts de dossiers différents dans un espace. Vérifier que leurs chemins et comptes restent inchangés. Retrouver les dépôts par recherche, filtre, tag, favoris et historique récent après redémarrage.

- [ ] Tester les trois règles d’enregistrement dans des dossiers surveillés distincts et imbriqués, avec un compte identifié puis avec plusieurs comptes possibles. Vérifier quels dépôts sont enregistrés et lesquels restent en attente.

- [ ] Importer un dépôt manuellement, puis scanner son dossier parent. Vérifier que les autres dépôts sont découverts sans doublon. Front fermé, créer un dépôt dans un dossier surveillé et vérifier sa détection à la réouverture.

- [ ] Tester deux règles de dossiers imbriquées, un choix manuel par dépôt et une détection sans règle. Vérifier la demande de confirmation en cas de contradiction et la conservation du compte après déplacement du dépôt.

- [ ] Importer une clé et générer une autre paire. Vérifier qu’un refus empêche l’ajout distant et qu’après autorisation, seule la clé publique est envoyée au compte choisi.

- [ ] Tester OAuth et PAT sur chaque fournisseur. Avec deux comptes SSH du même fournisseur, vérifier le compte utilisé pour chaque push et l’absence de repli si la clé sélectionnée est refusée.

- [ ] Couper la connexion WebSocket du front, demander un push via MCP, puis reconnecter le front. Vérifier que la demande apparaît une seule fois et reste bloquée jusqu’à validation. Vérifier le refus des accès REST et WebSocket non authentifiés.

- [ ] Redémarrer Windows et vérifier que le service démarre sans intervention, avant toute ouverture du front ou requête de Codex.

- [ ] Front fermé et service arrêté, demander le statut à Codex. Vérifier le démarrage du service sans interface, puis tester un démarrage refusé. Vérifier que fermer le front laisse le service disponible et qu’un push reste bloqué jusqu’à validation humaine.

- [ ] Demander à Codex de pousser un commit avec un espace de travail propre. Vérifier que le diff du commit apparaît avant tout envoi. Tester le refus, l’approbation et l’invalidation après ajout d’un commit.

- [ ] Sur un dépôt enregistré, vérifier que Codex effectue les lectures, le commit et le push via LocalGit. Simuler une indisponibilité du serveur et un refus de push. Vérifier l’arrêt sans contournement.

- [ ] Connecter deux comptes GitHub et un compte GitLab. Alterner entre les trois sans reconnexion tant que les sessions restent valides.
- [ ] Configurer volontairement une identité Git globale différente. Vérifier l’auteur et le committer de chaque nouveau commit avec `git log -1 --format="%an <%ae> | %cn <%ce>"`.
- [ ] Vérifier séparément le compte ayant effectué chaque push. Tester un compte sans droits et confirmer qu’aucun autre compte ne prend le relais.
- [ ] Tester un changement de remote, une adresse ambiguë, un jeton expiré et une perte réseau pendant la publication.
- [ ] Créer un dépôt privé sur chaque fournisseur, le cloner, créer une branche, modifier un fichier, inspecter le diff, committer et pousser.
- [ ] Publier un projet existant sans perdre son historique. Vérifier la reprise après échec du premier push.
- [ ] Vérifier le fonctionnement local hors connexion et l’absence de jetons en clair dans les fichiers et journaux.
- [ ] Mesurer les performances, contrôler la navigation sur un grand historique et tester l’installation sur un poste propre.

## 9. Recette des versions suivantes

- [ ] Cocher deux dépôts pendant un scan, vérifier la sélection à la fin du scan et importer uniquement ces deux dépôts avec l’identité choisie. Tester aussi la sélection globale, la désélection et l’import individuel.
- [ ] Importer ensemble un dépôt valide, un dépôt déjà enregistré et un dossier devenu inaccessible. Vérifier le bilan puis relancer uniquement l’échec après correction.

- [ ] Résoudre un conflit via Codex, puis tester les résolutions intégrée et externe. Vérifier que le commit reste soumis à validation.
- [ ] Vérifier qu’un push ne crée aucune PR/MR. Sur demande, créer une revue, commenter une ligne, suivre les vérifications, approuver et fusionner.
- [ ] Consulter les logs, relancer et annuler un pipeline. Vérifier les notifications Windows pour les PR/MR, les issues et les pipelines.

## Références techniques

- [Git — auteur et committer](https://git-scm.com/docs/git-commit)
- [GitHub — adresse de commit](https://docs.github.com/en/account-and-profile/how-tos/email-preferences/setting-your-commit-email-address) et [API des dépôts](https://docs.github.com/en/rest/repos/repos)
- [GitLab — profil et adresse de commit](https://docs.gitlab.com/user/profile/) et [API des projets](https://docs.gitlab.com/api/projects/)
