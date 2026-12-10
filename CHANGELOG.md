# Journal des versions

## 1.0.0 — 10 décembre 2026

Première version publiée.

- Fenêtre native (egui/eframe) sous Linux et Windows. Le navigateur ne s'ouvre
  pas.
- Détection des clés USB et des cartes SD avec `lsblk` et `blkid`. Le disque
  système est exclu.
- Écriture brute d'une image ISO, IMG, RAW ou VHD, avec barre de progression.
- Vérification après écriture par empreinte SHA-256, calculée sans dépendance.
- Formatage FAT32, exFAT, NTFS et ext4, table MBR ou GPT, nom du volume.
- Test des blocs défectueux avec `badblocks` (Linux).
- Demande du mot de passe une seule fois au lancement. Un assistant root reste
  actif ensuite et s'arrête avec la fenêtre.
- Double confirmation avant d'effacer une clé, et journal détaillé.
- Paquets : deb, rpm, AppImage, Flatpak, archive Linux, zip Windows.
- Compilation automatique Linux et Windows par GitHub Actions.
