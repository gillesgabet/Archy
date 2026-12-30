# Plan des achievements et badges GitHub

> Revue documentaire : 30 décembre 2026
> Dépôt de référence pour les actions liées au projet : `gillesgabet/Archy`

## 1. Objectif

Obtenir les distinctions GitHub qui témoignent le mieux d'un travail réel : contributions acceptées, collaboration, entraide et impact d'un projet open source.

Ce plan privilégie **Pull Shark**, **Pair Extraordinaire**, **Galaxy Brain** et **Starstruck**. Il écarte le farm de badges, les pull requests artificielles, les échanges d'étoiles et les contournements de revue.

**Important :** GitHub indique que les achievements sont attribués automatiquement, que leurs critères précis ne sont intentionnellement pas publiés et que la fonction reste en aperçu public. Les seuils chiffrés ci-dessous sont donc des **repères rapportés par la communauté, non garantis**. Seul l'achievement affiché sur le profil fait foi.

## 2. Ne pas confondre les distinctions

| Catégorie | Exemples | Fonctionnement |
|---|---|---|
| **Achievements** | Pull Shark, Starstruck, Galaxy Brain, Pair Extraordinaire | Attribués automatiquement pour certaines activités ; visibles dans la barre latérale du profil. |
| **Badges de programme ou de statut** | Developer Program Member, Pro, Security Bug Bounty Hunter, GitHub Campus Expert, Security advisory credit | Liés à un programme, une souscription ou une reconnaissance particulière. |
| **Badges externes de README** | Shields.io, statistiques, streaks, trophées | Images générées par des services tiers. Ils ne débloquent aucun achievement GitHub et peuvent effectuer des requêtes vers un service externe. |
| **Anciens achievements** | Arctic Code Vault Contributor, Mars 2020 Helicopter Contributor | Liés à des événements terminés ; ils ne peuvent plus être obtenus. |

Par défaut, le graphe de contributions et les achievements ne reflètent que l'activité publique. Les contributions privées peuvent être incluses de manière anonymisée par un réglage du profil. Il est possible de masquer toute la section ou un achievement particulier.

## 3. Priorités recommandées

| Priorité | Distinction | Intérêt | Horizon |
|---|---|---|---|
| 1 | **Pull Shark** | Montre que des contributions ont réellement été acceptées et fusionnées. | Court à moyen terme |
| 2 | **Pair Extraordinaire** | Valorise la collaboration et le _pair programming_, pas seulement le volume de code. | Court à moyen terme |
| 3 | **Galaxy Brain** | Témoigne de réponses utiles validées par une communauté. | Moyen terme |
| 4 | **Starstruck** | Récompense l'audience d'un dépôt créé par son auteur ; les niveaux supérieurs sont très remarquables. | Long terme |
| 5 | **Security advisory credit** | Reconnaissance technique forte, mais opportuniste : elle suppose une vulnérabilité réelle et un signalement accepté. | Opportunité uniquement |
| Optionnel | **Public Sponsor** | Soutient financièrement l'open source ; ce n'est pas un indicateur de compétence. | Selon budget et envie |

Il n'existe pas de classement officiel de leur valeur. Cet ordre combine utilité du signal, rareté et possibilité d'agir sans dégrader les projets.

## 4. Repères communautaires et plan d'action

Les quatre valeurs sont données dans l'ordre **Initial / Bronze / Argent / Or**, selon la terminologie du catalogue communautaire. Elles ne constituent pas une spécification officielle.

### 4.1 Pull Shark — contributions fusionnées

**Repères communautaires :** 2 / 16 / 128 / 1024 pull requests ouvertes puis fusionnées.

**Plan :**

1. Choisir deux ou trois dépôts publics actifs, avec des consignes de contribution claires et des issues réellement utiles.
2. Commencer par des corrections de bugs, des tests, de la documentation technique ou des problèmes marqués `good first issue`.
3. Pour les thématiques d'Archy, cibler notamment Rust, `axum`, `sysinfo`, `enigo`, TOML et les contraintes d'un navigateur Android 6.
4. Faire une pull request par problème, avec reproduction, tests appropriés et réponse aux commentaires de revue.
5. Viser d'abord deux fusions réelles, puis progresser vers seize sans transformer ce repère en quota de PR artificielles.

**À éviter :** PR vides, découpage artificiel d'un même changement, corrections non demandées et auto-fusions répétitives dans des dépôts personnels.

### 4.2 Pair Extraordinaire — collaboration réelle

**Repères communautaires :** 1 / 10 / 24 / 48 pull requests fusionnées contenant des commits coauteurés.

**Plan :**

1. Organiser de vraies sessions de pair programming ou des corrections communes avec un mainteneur.
2. Lorsqu'une personne participe réellement à un commit, ajouter un trailer `Co-authored-by` avec son accord et l'adresse électronique associée à son compte GitHub.
3. Faire relire puis fusionner la pull request selon le processus du dépôt.
4. Consigner les collaborations utiles dans le tableau de suivi.

**À éviter :** ajouter des coauteurs fictifs ou des trailers sans participation effective.

### 4.3 Galaxy Brain — entraide validée

**Repères communautaires :** 2 / 8 / 16 / 32 réponses marquées comme acceptées dans Discussions.

**Plan :**

1. Répondre dans les Discussions de dépôts que l'on utilise et comprend réellement.
2. Privilégier les questions Rust, Git, CI ou architecture pour lesquelles une réponse testable peut être fournie.
3. Donner une réponse reproductible : cause probable, exemple minimal, commande de vérification et limites éventuelles.
4. Laisser l'auteur ou le mainteneur valider la réponse ; ne pas demander des validations échangées.

**Exception officielle :** depuis le 6 février 2024, les achievements ne peuvent plus être obtenus dans les Discussions de `github.com/orgs/community`, en raison de spam. Cette restriction ne concerne pas les Discussions des autres dépôts.

### 4.4 Starstruck — impact d'un dépôt créé

**Repères communautaires :** 16 / 128 / 512 / 4096 étoiles sur un dépôt créé par son auteur.

**Plan appliqué à Archy :**

1. Clarifier dans le README le problème résolu, le public concerné et la valeur du hub local.
2. Ajouter dès que possible une capture ou une courte démonstration réelle de l'interface.
3. Soigner le démarrage rapide, la configuration, la sécurité, la feuille de route et les prérequis matériels et logiciels.
4. Ajouter une licence, un guide de contribution, des modèles d'issues et une CI visible pour rendre le projet accueillant.
5. Publier des versions stables et présenter le projet dans des communautés réellement intéressées par Rust, l'auto-hébergement local ou les interfaces légères.
6. Laisser les étoiles progresser naturellement ; ne jamais les acheter ni organiser d'échanges.

Le premier repère de 16 étoiles est un objectif de diffusion du projet, pas une promesse d'obtention du badge.

### 4.5 Security advisory credit — reconnaissance exceptionnelle

**Condition officielle :** un avis de sécurité soumis à la GitHub Advisory Database est accepté.

**Plan :** uniquement en cas de découverte réelle, sur une cible autorisée, suivre une divulgation coordonnée avec le mainteneur et demander le crédit approprié. Ne jamais analyser ou tester un système sans autorisation dans le but d'obtenir un badge.

Le badge **Security Bug Bounty Hunter** dépend séparément du programme GitHub Security ; il ne s'obtient pas par du farming.

## 5. Distinctions à ne pas poursuivre activement

| Distinction | Repère connu | Décision |
|---|---|---|
| **Quickdraw** | Fermer une issue ou PR dans les cinq minutes suivant son ouverture. | Ne pas créer puis fermer des éléments artificiellement. |
| **YOLO** | Fusionner sa propre PR sans revue. | À exclure : cela encourage le contournement de la revue et des contrôles qualité. |
| **Public Sponsor** | Sponsoriser un contributeur via GitHub Sponsors. | Optionnel, payant et à faire uniquement pour soutenir un travail utilisé. |
| **Finishing Touch** | PR fusionnées améliorant la qualité de l'interface de GitHub ; seuils communautaires 1 / 4 / 16 / 32. | Disponibilité et éligibilité externe peu claires ; ne cibler que des contributions réelles à des dépôts qualifiés. |
| **Heart On Your Sleeve** | Réactions cœur, observées dans des expérimentations. | Non annoncé comme disponible publiquement ; aucun plan d'action. |
| **Open Sourcerer** | PR fusionnées dans plusieurs dépôts publics ; principe observé dans des expérimentations. | Non annoncé comme disponible publiquement ; aucun plan d'action. |
| **Arctic Code Vault Contributor** | Contribution à l'archive de février 2020. | Événement terminé. |
| **Mars 2020 Helicopter Contributor** | Contribution à des versions précises utilisées par la mission. | Événement terminé, confirmé par la documentation GitHub. |

## 6. Badges de programme à connaître

| Badge | Comment l'envisager |
|---|---|
| **Developer Program Member** | S'inscrire au GitHub Developer Program si l'activité correspond réellement, par exemple le développement d'une application utilisant l'API GitHub. |
| **Pro** | Badge lié à l'abonnement payant GitHub Pro ; ce n'est pas un achievement de contribution. |
| **Security Bug Bounty Hunter** | Participer légitimement au programme GitHub Security ; aucune action générique ne garantit ce badge. |
| **GitHub Campus Expert** | Candidater et participer au GitHub Campus Program si les conditions d'éligibilité sont remplies. |
| **Security advisory credit** | Faire accepter un avis de sécurité pertinent dans la GitHub Advisory Database, dans le cadre d'une divulgation responsable. |

## 7. Feuille de route sur 90 jours

### Jours 1 à 7 — diagnostic

- Relever les achievements déjà visibles et leur niveau sur le profil GitHub.
- Vérifier les réglages de visibilité des achievements et des contributions privées.
- Vérifier que l'adresse `git config user.email` est associée au compte GitHub.
- Choisir deux dépôts externes et deux issues utiles, sans créer de travail pour remplir un quota.
- Améliorer les éléments de présentation les plus visibles d'Archy : README, licence, contribution et CI.

### Jours 8 à 30 — premières contributions

- Soumettre deux contributions complètes et solliciter une revue.
- Réaliser au moins une vraie session de collaboration avec attribution correcte des coauteurs.
- Répondre aux Discussions uniquement lorsque la réponse est maîtrisée et vérifiable.
- Publier une démonstration ou une version d'Archy seulement si le produit est prêt.

### Jours 31 à 60 — régularité

- Continuer les corrections et revues sur les dépôts choisis.
- Suivre les PR jusqu'à leur fusion plutôt que multiplier les ouvertures.
- Apporter deux réponses détaillées et testées dans des Discussions de dépôts tiers.
- Partager les progrès d'Archy dans un canal pertinent, sans sollicitation artificielle d'étoiles.

### Jours 61 à 90 — bilan

- Comparer le profil au diagnostic initial et enregistrer les URL publiques des événements.
- Constater les niveaux obtenus sans présumer qu'une action précise les a déclenchés.
- Conserver uniquement les objectifs utiles : Pull Shark initial, première collaboration et premières réponses acceptées.
- Reporter les niveaux Bronze/Argent/Or à des horizons de 6 à 12 mois ou plus, selon l'activité naturelle.

## 8. Tableau de suivi à remplir

Ne consigner que des informations publiques et non sensibles.

| Distinction | Niveau actuel | Prochain repère communautaire | Preuve publique | Date | Prochaine action utile |
|---|---|---|---|---|---|
| Pull Shark | À renseigner | 2 PR fusionnées |  |  |  |
| Pair Extraordinaire | À renseigner | 1 PR coauteurée fusionnée |  |  |  |
| Galaxy Brain | À renseigner | 2 réponses acceptées |  |  |  |
| Starstruck — Archy | À renseigner | 16 étoiles organiques |  |  |  |
| Security advisory credit | À renseigner | Opportunité réelle uniquement |  |  |  |
| Public Sponsor | À renseigner | Facultatif |  |  |  |

## 9. Contrôle qualité et éthique

Avant chaque contribution :

- [ ] Le changement répond à un besoin réel et reste limité à un sujet.
- [ ] Les tests et les consignes du dépôt sont respectés.
- [ ] Une revue humaine est demandée lorsque le projet le prévoit.
- [ ] Les coauteurs ont réellement participé et accepté l'attribution.
- [ ] Aucune donnée privée, aucun jeton et aucune information sensible ne sont publiés.
- [ ] Aucune action n'est répétée uniquement pour débloquer un badge.

Si un achievement n'apparaît pas, vérifier la visibilité du profil, le caractère public de l'activité, l'adresse e-mail associée aux commits et les liens d'événements dans le détail du badge. Laisser un délai de synchronisation. GitHub précise que son support ne peut pas attribuer ou ajuster manuellement un achievement.

## 10. Sources

### Sources officielles GitHub

- [Référence du profil — badges, achievements et absence de critères publics](https://docs.github.com/en/account-and-profile/reference/profile-reference)
- [Contributions sur le profil — activité publique et privée](https://docs.github.com/en/account-and-profile/concepts/contributions-on-your-profile)
- [Gérer la visibilité des contributions privées et des achievements](https://docs.github.com/en/account-and-profile/how-tos/contribution-settings/manage-visibility-settings-for-private-contributions-and-achievements)
- [Référence des contributions — e-mail, branches et dépôts](https://docs.github.com/en/account-and-profile/reference/profile-contributions-reference)
- [Créer un commit avec plusieurs auteurs](https://docs.github.com/en/pull-requests/committing-changes-to-your-project/creating-and-editing-commits/creating-a-commit-with-multiple-authors)
- [Annonce du staff : fin des achievements dans GitHub Community, 6 février 2024](https://github.com/orgs/community/discussions/106536)
- [Annonce initiale des Achievements, juin 2022](https://github.blog/news-insights/product-news/introducing-achievements-recognizing-the-many-stages-of-a-developers-coding-journey/)

### Sources communautaires, à utiliser avec prudence

- [Catalogue non officiel des achievements, niveaux et statuts](https://github.com/christianalberto/github-profile-achievements)
- [Guide communautaire des achievements et de leur visibilité](https://github.com/orgs/community/discussions/176080)

Ces sources communautaires servent uniquement à dégager des pistes. En cas de contradiction, la documentation et le profil GitHub priment.
