# 0021 : HealthKit sort du jalon 0

- Date : 24 décembre 2026
- Statut : accepté

## Contexte

Le jalon 0 avait un critère de sortie : « La demande d'autorisation HealthKit s'affiche encore
après la re-signature par SideStore. » Le [cadrage](../cadrage.md) comptait sur HealthKit pour
importer, au jalon 2, les séances de ski de l'Apple Watch.

Lire HealthKit demande le droit `com.apple.developer.healthkit`. Apple l'accorde à un compte
gratuit. Mais l'app n'est pas signée par Xcode : SideStore la signe sur le téléphone
([décision 0014](0014-couloir-ios.md)), et il ne garde pas ce droit.
- Pour un compte gratuit, SideStore n'active que deux capacités sur l'identifiant de l'app :
  App Groups et Inter-App Audio. HealthKit n'en fait pas partie.
- Il signe l'app avec les droits du profil qu'Apple rend pour cet identifiant, réduits à ceux
  que l'app porte déjà. Un droit absent du profil n'est jamais ajouté.
- Le droit HealthKit d'un `.ipa` est donc retiré sans erreur. L'app s'installe, et HealthKit
  refuse la demande d'autorisation : aucune fenêtre ne s'affiche.

Les deux premiers points sont lus le 24 décembre 2026 dans les sources de SideStore :
`Feature.freeFeatures` et `Entitlement.freeEntitlements` de sa bibliothèque de signature
(SideSign, commit `752d1ef` du 13 octobre 2026), son signataire (`CodeSignerAPI.swift`), et
`updateFeatures` dans `FetchProvisioningProfilesOperation.swift` (SideStore, branche
`develop`). Son ancienne bibliothèque, AltSign, fait de même
(`ALTFreeDeveloperCanUseEntitlement`). Le troisième point en découle : rien n'a été essayé sur
un téléphone.

## Choix

**HealthKit sort du jalon 0.** Son critère de sortie est retiré de la
[feuille de route](../roadmap.md), et le ticket #33 ne demande plus la demande d'autorisation.

**L'app iPhone ne porte toujours aucun droit.** La règle de la décision 0014 reste entière.

**L'import des séances de l'Apple Watch n'est plus acquis.** Il reste au jalon 2, où il se
décide avec ce que SideStore saura faire alors. Health Connect, sur Android, n'est pas touché.

## Raison

- Le critère existait pour lever ce risque tôt. Le code de SideStore y répond sans attendre un
  essai : construire un `.ipa` avec le droit, puis l'installer, coûterait une tranche de travail
  et un essai sur le téléphone pour un résultat déjà écrit.
- Un droit que SideStore retire ne sert à rien dans l'`.ipa`, et la décision 0014 n'en veut
  aucun sans raison.
- Rien d'autre dans le jalon 0 ne demande un droit. La position en arrière-plan et le
  baromètre passent par `Info.plist`. La protection des fichiers que la
  [spec](../specs/enregistrement.md) demande est celle qu'iOS applique par défaut (Apple,
  « Encrypting Your App's Files », lu le 24 décembre 2026).

## Conséquences

- `docs/roadmap.md`, `docs/cadrage.md`, `docs/architecture.md`, la décision 0014 et
  `docs/specs/enregistrement.md` ne comptent plus HealthKit dans le jalon 0.
- Ce qui rouvrirait cette décision : SideStore active HealthKit pour un compte gratuit (Apple
  le permet), ou l'app est signée autrement (un compte payant, Xcode sur un Mac).
- Deux pistes pour le jalon 2, sans rien décider ici : importer un fichier que la montre exporte
  (GPX, FIT), ou proposer le changement à SideStore.
