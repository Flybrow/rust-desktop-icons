# Politique de confidentialité

[English](PRIVACY.md) · Mise à jour : 31 décembre 2026 · Valable pour Rust Desktop Icons 1.7 et les versions suivantes

**En bref :** pas de compte, pas de télémétrie, pas de publicité. Vos réglages et vos fichiers restent sur votre PC. L'application n'envoie rien sur vous ni sur vos fichiers à ses auteurs, qui n'ont aucun serveur.

## Ce qui est gardé sur votre PC

Tout est dans un seul dossier, `%LOCALAPPDATA%\RustDesktopIcons`, que seuls votre compte Windows et les administrateurs du PC peuvent normalement ouvrir.

| Quoi | Détails |
| --- | --- |
| Réglages | `config.json` : vos zones, leurs noms, leur apparence et leur place, les règles de rangement, le texte de vos notes, les chemins des fichiers, dossiers et photos affichés, les adresses des caméras, des directs et des vidéos du web |
| Copie de secours des réglages | La version d'avant le dernier changement (`config.json.bak`). Un texte que vous venez d'effacer peut y rester jusqu'au changement suivant. Un fichier de réglages abîmé est mis de côté, pas supprimé |
| Identifiants des caméras | Chiffrés par Windows pour votre compte. Ils ne sont jamais écrits dans les journaux ni dans un export |
| Images des vidéos et des caméras | La dernière image d'une vidéo ou d'une caméra, pour la montrer quand elle ne tourne pas (`media`). Elle n'est pas chiffrée. Elle est supprimée au démarrage suivant quand plus aucune zone n'affiche cette vidéo ou cette caméra |
| YouTube et Twitch | Les cookies et le cache de leurs lecteurs (`web`). Supprimés au démarrage suivant quand plus aucune zone ne les affiche |
| Vos fichiers | Seulement si **Garder les fichiers sur le Bureau** est désactivé : les fichiers mis dans une zone sont déplacés dans `fences` |
| Journaux | `errors.log` et `crash.log` : quand l'application démarre, se ferme ou échoue, avec sa version. Ils peuvent contenir des noms de fichiers et de dossiers et des adresses. Un journal repart de zéro à 1 Mo, et le précédent est gardé |
| Fichiers du programme | Les mises à jour téléchargées, le lecteur vidéo complet si vous l'avez accepté, le module qui masque les icônes dans l'Explorateur, les icônes des commandes épinglées |

L'historique qui sert à **Annuler** (20 actions au plus) est seulement en mémoire. Il disparaît quand l'application se ferme.

L'application ajoute aussi ses entrées dans le registre Windows de votre compte (menus du clic droit) et une tâche qui la lance avec Windows, si vous gardez ces options.

## Ce qu'elle lit

Pour fonctionner, l'application regarde votre Bureau, les dossiers et les fichiers affichés dans les zones, le fond d'écran, la liste des jeux tenue par Windows, l'emplacement de votre dossier OneDrive et la fenêtre qui est devant. Elle suit les clics de la souris seulement pour reconnaître un double-clic ou un carré tracé sur le bureau. Elle n'enregistre pas ce que vous tapez ou cliquez dans les autres programmes. Rien de tout cela ne quitte votre PC.

## Ce qu'elle contacte

| Quoi | Quand, et ce que voit l'autre côté |
| --- | --- |
| GitHub, pour les mises à jour | 30 secondes après le démarrage, puis toutes les 6 heures. GitHub voit votre adresse IP et la version de l'application. À couper dans **Paramètres → Général**. Une mise à jour n'est téléchargée que si vous cliquez sur **Installer** |
| GitHub, pour le lecteur vidéo complet (mpv) | Une fois, seulement si vous l'acceptez pour une vidéo que Windows ne sait pas lire. GitHub voit la même chose |
| Un dossier réseau | Tant qu'une zone l'affiche. L'autre PC voit ce que Windows envoie pour ouvrir n'importe quel dossier partagé |
| Une caméra ou un direct | Tant qu'une zone l'affiche. La caméra ou le site voit votre adresse IP, et l'identifiant que vous avez tapé pour cette caméra. La liaison est aussi protégée que la caméra le permet : beaucoup ne la chiffrent pas |
| YouTube et Twitch | Tant qu'une zone affiche une de leurs vidéos. Ils voient la même chose que dans une page web : votre adresse IP et leurs cookies |

Les mises à jour et le lecteur vidéo complet sont téléchargés en HTTPS et vérifiés par leur empreinte SHA-256.

YouTube et Twitch s'affichent dans leur propre lecteur, à l'intérieur de Microsoft Edge WebView2, une partie de Windows qui peut échanger des données avec Microsoft. Leurs règles s'appliquent : [conditions de YouTube](https://www.youtube.com/t/terms), [confidentialité de Google](https://policies.google.com/privacy), [confidentialité de Twitch](https://legal.twitch.com/legal/privacy-notice/), [confidentialité de Microsoft](https://www.microsoft.com/privacy/privacystatement). Pour les téléchargements : [confidentialité de GitHub](https://docs.github.com/site-policy/privacy-policies/github-general-privacy-statement).

## Ce que deviennent vos fichiers

- **Garder les fichiers sur le Bureau** est activé pour les nouvelles installations : vos fichiers ne bougent pas, seules leurs icônes sont masquées sur le bureau.
- Sans cette option, les fichiers du Bureau sont déplacés dans le dossier de l'application. Un fichier venu d'un autre dossier reste à sa place : la zone reçoit un raccourci.
- Les règles de rangement déplacent des fichiers seulement du Bureau vers vos zones, et d'une zone à une autre. C'est vous qui les choisissez.
- Un fichier déposé dans une zone qui affiche un dossier va dans ce dossier, même sur le réseau.
- **Suppr** envoie à la Corbeille. **Maj+Suppr** supprime définitivement, après la confirmation de Windows.
- Supprimer une zone remet ses fichiers sur le Bureau.

Un export de la configuration (**Paramètres → Général**) contient vos réglages, vos notes, les chemins et les adresses, et un code calculé à partir d'un identifiant de votre PC, qui sert seulement à reconnaître un export du même PC. Il ne contient aucun identifiant de caméra ni aucun de vos fichiers. Relisez-le avant de le partager : certaines adresses de direct contiennent une clé privée.

## Tout effacer

Désinstallez l'application depuis les paramètres de Windows. Les fichiers gardés dans son dossier retournent sur le Bureau, les notes y sont enregistrées en fichiers texte, puis le dossier et ses entrées dans le registre sont supprimés. Si un fichier ne peut pas être remis en place, le dossier est gardé et l'application vous le dit. Un module encore utilisé par l'Explorateur peut rester dans le dossier temporaire de Windows. Les exports enregistrés ailleurs sont à supprimer vous-même.

## Questions et changements

Posez vos questions sur [GitHub](https://github.com/Flybrow/rust-desktop-icons/issues). Les signalements sont publics : n'y mettez rien de privé, et relisez un journal avant de le joindre.

Si l'application se met à garder ou à envoyer autre chose, cette page change avec cette version. Toutes ses versions sont dans son [historique](https://github.com/Flybrow/rust-desktop-icons/commits/main/PRIVACY.fr.md).
