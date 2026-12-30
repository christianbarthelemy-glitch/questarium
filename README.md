# Questarium

Jeu de rôle pour une seule personne, qui dirige un groupe d'un à quatre personnages dans un monde à explorer : villes, lieux sauvages, quêtes et donjons tirés au hasard.

## Où en est le projet

Version 0.1 : le moteur, **sans IA**, avec un écran pour Linux.

- Un thème : médiéval fantastique. Sept tonalités et cinq difficultés (Tranquille, Facile, Normal, Difficile, Surhumain).
- Six caractéristiques et des compétences à cinq niveaux. Chaque action se joue au dé de pourcentage, avec quatre issues : réussite exceptionnelle, réussite, échec, échec critique.
- Des contrées, des habitants, des quêtes, des donjons dont le plan se dévoile, des combats au tour par tour.
- Une mort définitive réglable par partie.
- Une sauvegarde continue et des retours en arrière.

Pas encore faits : le récit et les dialogues par IA (locale ou en ligne), les images dessinées par l'IA, les versions iPad, Android et Windows. Les actions libres (« Tenter autre chose ») sont tirées au dé et racontées, mais n'ont pas encore d'effet sur le monde. La tonalité ne change pas encore le texte : pour l'instant, elle joue seulement sur la mort (personne ne meurt en cosy).

## Principe

Le programme lance les dés, applique les règles et garde l'état du monde. L'IA, quand elle sera ajoutée, racontera et fera parler les personnages, sans décider des résultats.

## Les dossiers

- `noyau/` : les règles, le monde, les combats et les sauvegardes (Rust). Les thèmes sont dans `noyau/themes/`.
- `rust/` et `rust_builder/` : le lien entre le noyau et l'écran (flutter_rust_bridge).
- `lib/` : les écrans (Flutter).
- `outils/paquet-deb.sh` : fabrique le paquet Ubuntu.

## Construire

Il faut Flutter 3.50.3, Rust, et sous Ubuntu : `clang cmake ninja-build pkg-config libgtk-3-dev liblzma-dev`.

```sh
cargo test --release --manifest-path noyau/Cargo.toml   # les règles et l'équilibrage
flutter test integration_test -d linux                  # une partie jouée de bout en bout
flutter build linux --release
outils/paquet-deb.sh 0.1.0
```

Les parties sont enregistrées dans `~/Documents/Questarium`. La variable `QUESTARIUM_DOSSIER` permet d'en choisir un autre.

## Licence

GPL v3, voir [LICENSE](LICENSE).
