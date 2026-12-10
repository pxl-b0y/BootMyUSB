# Contribuer à BootMyUSB

Merci de ton intérêt. Ce projet est petit et les règles sont simples.

## Signaler un problème

Ouvre une « issue » et donne :

- la distribution et sa version (`lsb_release -a`) ou la version de Windows ;
- la version de BootMyUSB (`bootmyusb --version`) ;
- le paquet utilisé : deb, rpm, AppImage, Flatpak, archive ou compilation ;
- ce que tu as fait, ce que tu attendais, ce qui s'est passé ;
- le journal affiché dans la fenêtre, et les messages du terminal.

Ne colle jamais de mot de passe, de jeton ou de numéro de série complet.

## Proposer une modification

1. Crée une branche : `git switch -c ma-modification`.
2. Modifie le code, puis lance `make build` et `make test`.
3. Vérifie que la fenêtre s'ouvre et que la détection des clés marche.
4. Envoie une « pull request » avec une phrase qui explique le **pourquoi**.

## Style de code

- Rust stable, `cargo fmt` avant d'envoyer.
- Pas de nouvelle dépendance sans raison claire. Le projet tient en une seule
  dépendance graphique (`eframe`).
- Textes visibles en français, phrases courtes.
- Les commentaires expliquent pourquoi, pas comment.

## Essais à faire à la main

Les tests automatiques ne couvrent pas l'écriture réelle. Si tu changes
l'écriture, le formatage ou les droits, essaie sur une clé vide et dis-le dans
la « pull request » : modèle de clé, taille, système, et si le PC a démarré
dessus.

## Licence des contributions

En envoyant une contribution, tu acceptes qu'elle soit publiée sous
GPL-3.0-or-later, la licence du projet.
