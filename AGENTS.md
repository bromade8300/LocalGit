# LocalGit

Pour un dépôt enregistré, passer exclusivement par LocalGit MCP pour toute opération Git, lectures comprises. En cas d’indisponibilité, d’outil manquant ou d’échec, arrêter la séquence Git et signaler le blocage. Aucun repli sur Git direct, un autre client ou les API GitHub et GitLab. Les fichiers et les tests restent accessibles directement.

Seuls les push nécessitent une validation humaine dans LocalGit, distincte pour chaque envoi. Ne jamais approuver ses propres demandes. Lectures, clone, fetch, pull et création de branche passent par les outils MCP. Utiliser `request_operation` pour les commits et autres écritures, puis `request_status` pour vérifier le résultat. Les commits s’exécutent sans confirmation. Les opérations destructives sont immédiates et exigent une demande explicite de l’utilisateur.
