## Nouveautés de Rust Desktop Icons 1.6.1

### Nouveautés

- **Liste d'applis pour ouvrir un fichier (#11) :** dans le menu contextuel court, Ouvrir avec propose les applis qui ouvrent ce type de fichier, avec leurs icônes, et Choisir une autre application… ouvre la liste de Windows.
- **Animations des icônes, des onglets et des menus (#11) :** les icônes réagissent à la souris, l'onglet actif glisse et les menus apparaissent en fondu ; elles suivent le réglage d'animation de Windows.
- **Réglage de chaque animation :** une nouvelle page Animations dans les paramètres (Apparence) active ou coupe chacune d'elles, ou toutes à la fois, et règle la vitesse de déroulement.

### Améliorations

- **Mémoire mieux gérée :** l'appli rend la mémoire utilisée par les paramètres et les menus une fois qu'ils sont fermés, et ne charge les extensions du menu de Windows que lorsque la souris entre dans une zone.
- **Notes conservées à la désinstallation :** chaque note est enregistrée dans un fichier texte sur le Bureau, comme les fichiers des zones, même si un autre programme bloque un fichier.
- **Notes en arabe et en hébreu :** elles s'écrivent depuis la droite, et le curseur, la souris et la sélection suivent le texte.
- **Règles par nom avec plusieurs motifs :** une règle accepte toute une liste, comme `*.pdf;*.docx`, et active le rangement automatique s'il était coupé.
- **Fichiers glissés depuis une archive :** ils sont copiés dans la zone au lieu d'y laisser un raccourci vers un fichier temporaire.
- **Import plus sûr :** une configuration venant d'un autre PC demande votre accord avant de contacter les serveurs visés par ses portails.
- **Défilement au pavé tactile plus fluide :** un défilement lent à deux doigts fonctionne dans les zones, les paramètres, les menus et les listes.
- **Traductions relues :** des centaines de textes corrigés dans les 25 langues.

### Corrections

- **Programme déposé sur un autre programme corrigé :** il est rangé dans la zone au lieu de lancer le programme sous la souris. Un document déposé sur un programme s'ouvre toujours avec lui.
- **Sélection après un clic droit corrigée (#11) :** une icône ne reste plus sélectionnée une fois son menu fermé.
- **Icônes des commandes épinglées corrigées (#11) :** une commande épinglée au menu court garde l'icône qu'elle a dans le menu de Windows ; celles épinglées avec la 1.6.0 la retrouvent à leur première utilisation.
- **Zones placées à droite ou en bas corrigées :** elles restent contre leur bord quand les écrans, la barre des tâches ou l'échelle changent, retrouvent leur place exacte quand une barre ne s'affiche qu'un moment, et Dupliquer pose la copie à côté de la zone.
- **Souris et pavé tactile corrigés :** un toucher bref ou un appui long n'est plus pris pour un glissement, un clic droit vise l'icône sur laquelle il a été fait, une zone lâchée en plein mouvement reste où on l'a lâchée (une icône aussi, sur Windows 11), et un clic qui bouge à peine ne change plus le tri.
- **Portails corrigés :** un portail vers un disque branché après coup affiche à nouveau les changements de son dossier, comme un dossier supprimé puis recréé, garde l'ordre de ses icônes quand le disque est absent, et un partage réseau lent ne bloque plus les autres onglets de sa zone.
- **Rangement automatique corrigé :** il laisse en place un téléchargement en cours, un dossier affiché par un portail, un fichier OneDrive en ligne seulement et un fichier que le filtre de son onglet cacherait. Un dossier dont un fichier est ouvert est rangé une fois ce fichier fermé, et un fichier déplacé par une règle d'âge puis remis avec Ctrl+Z reste où vous l'avez remis. Il fonctionne aussi quand le Bureau, sur un partage réseau, n'est prêt qu'après l'ouverture de session.
- **Filtre d'un onglet corrigé :** Filtrer les fichiers s'applique aussi aux fichiers gardés sur le Bureau, et déplacer une icône garde l'ordre des fichiers cachés par le filtre.
- **Second écran corrigé :** le thème Glass et la couleur du fond d'écran suivent l'image affichée sur cet écran.
- **Zones enroulées corrigées :** une zone ouverte peut être réduite, reste ouverte pendant une sélection ou un redimensionnement, et ne saute plus si on la déplace pendant son animation.
- **Déplacement des zones groupées corrigé :** Échap remet tout le groupe à sa place.
- **Renommage corrigé :** changer d'onglet garde l'extension, et un message qui apparaît n'applique plus un nom à moitié tapé.
- **Icônes sorties d'une zone corrigées :** lâchée sur la Corbeille ou sur un dossier du Bureau, une icône y entre au lieu de se poser à côté, et elle est déplacée au lieu d'être copiée quand le Bureau est sur un autre disque.
- **Fichiers gardés sur le Bureau corrigés :** ils gardent leur place quand le dossier Bureau change de disque ou quand Office les réenregistre, et ceux qui sortent d'une zone, ou d'une zone supprimée, s'affichent aussitôt au lieu de rester cachés sous une autre.
- **Annulation (Ctrl+Z) corrigée :** elle suit les fichiers renommés plusieurs fois, vise la dernière action même quand un message est affiché, et signale un fichier impossible à remettre en place.
- **Disques et partages réseau déposés dans une zone corrigés :** leur raccourci porte le bon nom.
- **Notes corrigées :** Ctrl+Z annule par mots et non par lettres, un emoji s'efface d'un coup, et les numéros au-delà de 9 ne sont plus coupés dans les listes.
- **Clavier corrigé :** après un menu ou Ctrl+Z, les touches vont à la zone, et après l'aperçu du bureau, au programme d'avant. Un message qui s'ouvre ne prend plus les lettres que vous tapez, Alt+F4 annule un message ou une question, et un emoji peut être tapé dans le filtre et la recherche.
- **Plantage sur une longue liste de filtres corrigé :** la fenêtre des filtres ne ferme plus l'appli, et défile quand il y en a beaucoup.
- **Corrections diverses :** un fichier lâché vite va là où il est lâché, une icône système et des fichiers glissés ensemble bougent tous, supprimer un fichier ailleurs ne recharge plus toutes les zones, une mise à jour annulée n'est plus reproposée aussitôt, et une 11e disposition ne remplace plus la plus ancienne.
