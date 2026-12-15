# 0003 : essais Android sur émulateur seulement

- Date : 15 décembre 2026
- Statut : accepté

## Contexte

Les critères de sortie du jalon 0 prévoyaient des essais sur appareil : GPS écran verrouillé,
baromètre, carte hors-ligne. L'utilisateur n'a pas de téléphone Android ; il a un iPhone.

## Choix

- Android se teste sur l'émulateur, sous Windows et dans la CI.
- Les essais de terrain (GPS écran verrouillé, baromètre, sur les pistes) se font sur l'iPhone.

## Raison

C'est le matériel disponible.

## Conséquences

- Sur Android, le GPS et le baromètre sont simulés : l'émulateur injecte des positions (par
  exemple une trace GPX de la fixture) et des valeurs de pression. Le service de premier plan et
  la carte hors-ligne se vérifient sur l'émulateur.
- Ce qui ne se vérifie pas sans appareil réel est dit à chaque jalon : la tenue du GPS écran
  verrouillé face aux économies d'énergie des constructeurs, et la précision du vrai baromètre.
- Si un téléphone Android devient disponible, ces essais s'ajoutent sans changer l'architecture.
