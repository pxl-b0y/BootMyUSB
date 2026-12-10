# Contributing to BootMyUSB

[Français](#en-français)

Thanks for your interest. This is a small project and the rules are simple.

## Report a problem

Open an issue and give:

- your distribution and its version (`lsb_release -a`) or your Windows version;
- the BootMyUSB version (`bootmyusb --version`);
- the package you used: deb, rpm, AppImage, Flatpak, archive or your own build;
- what you did, what you expected, what happened;
- the log shown in the window, and the messages from the terminal.

Never paste a password, a token or a full serial number.

## Send a change

1. Create a branch: `git switch -c my-change`.
2. Change the code, then run `make build` and `make test`.
3. Check that the window opens and that drive detection works.
4. Open a pull request with one sentence that explains the **why**.

## Code style

- Stable Rust, run `cargo fmt` before you send.
- No new dependency without a clear reason. The project has one graphical
  dependency only (`eframe`).
- User text goes through `src/i18n.rs`. Every message needs a French and an
  English version. English is the default.
- Short sentences. Comments explain why, not how.

## Manual tests

The automatic tests do not cover a real write. If you change the writing, the
formatting or the rights, try it on an empty drive and say so in the pull
request: drive model, size, system, and whether the PC booted from it.

## Contribution license

By sending a contribution, you agree that it is published under
GPL-3.0-or-later, the license of the project.

## En français

Merci de ton intérêt. Ce projet est petit et les règles sont simples.

Pour signaler un problème, ouvre une « issue » et donne ta distribution ou ta
version de Windows, la version de BootMyUSB, le paquet utilisé, ce que tu as
fait, ce que tu attendais, ce qui s'est passé, et le journal affiché. Ne colle
jamais de mot de passe ni de jeton.

Pour proposer une modification, crée une branche, lance `make build` et
`make test`, vérifie que la fenêtre s'ouvre et que les clés sont détectées, puis
envoie une « pull request » avec une phrase qui explique le **pourquoi**.

Style : Rust stable, `cargo fmt`, pas de nouvelle dépendance sans raison claire.
Les textes visibles passent par `src/i18n.rs` : chaque message a une version
française et une version anglaise. L'anglais est la langue par défaut.

Les tests automatiques ne couvrent pas l'écriture réelle. Si tu changes
l'écriture, le formatage ou les droits, essaie sur une clé vide et dis-le.

En envoyant une contribution, tu acceptes qu'elle soit publiée sous
GPL-3.0-or-later, la licence du projet.
