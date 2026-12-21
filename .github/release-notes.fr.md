## Nouveautés de Rust Desktop Icons 1.6.0

### Nouveautés

- **Ouvrir d'un simple clic (issue #8) :** les icônes s'ouvrent d'un clic, d'un double clic, ou comme dans l'Explorateur de fichiers, au choix dans les paramètres.
- **Verrouiller les icônes (issue #9) :** les icônes d'une zone ne peuvent plus être déplacées, supprimées ni renommées par erreur, et les nouveaux fichiers y arrivent toujours.
- **Menu contextuel court (issue #10) :** un clic droit sur une icône ouvre un menu court et instantané, où vous épinglez les commandes Windows que vous utilisez (Maj+clic droit ouvre le menu complet).
- **Icônes personnalisées :** Changer d'icône… donne à un fichier, un dossier ou un raccourci l'icône de votre choix, et Restaurer l'icône la lui rend.
- **Espaces vides et séparateurs :** Insérer ▸ Espace vide ou Séparateur aère une zone, et ils se déplacent comme des icônes.
- **Personnaliser une seule zone :** Personnaliser… dans le menu d'une zone ouvre les paramètres d'apparence et de comportement de cette zone seulement (tous ses onglets), sans les réglages d'icônes pour une zone de notes.
- **Chaque coin arrondi à sa façon :** Paramètres ▸ Apparence ▸ Zones donne à chaque coin des zones son propre rayon, de carré à 16 px.
- **Recherche dès la frappe :** une option des paramètres (Comportement ▸ Ouverture) filtre la zone dès que vous tapez une lettre.
- **Barre hors de la zone :** une zone sans zone de titre montre sa barre au-dessus d'elle quand il y a la place, sans couvrir les icônes.
- **Bureau dans OneDrive :** si votre Bureau est synchronisé par OneDrive, l'appli propose une fois de garder les fichiers sur le Bureau.
- **Renommer d'un clic lent :** un second clic sur le nom d'une icône déjà sélectionnée la renomme, comme dans l'Explorateur.
- **Réorganiser les onglets :** Déplacer l'onglet à gauche ou à droite, dans le menu d'une zone, change l'ordre de ses onglets (vers le haut ou le bas pour une barre latérale).

### Améliorations

- **Les fichiers restent sur le Bureau par défaut** pour une nouvelle installation : une zone masque seulement leurs icônes, donc l'Explorateur, OneDrive et vos scripts les trouvent toujours (votre réglage actuel est conservé).
- **Paramètres réorganisés :** Général, Apparence (Zones, Icônes, Barre de titre), Comportement (Zones, Ouverture, Menu contextuel, Bureau, Règles de rangement), Raccourcis clavier et Confidentialité, dans une fenêtre plus large et plus aérée au nouveau style doux (cartes arrondies, icônes teintées) : sections dans le menu latéral, petits groupes de réglages, et un lien sous un réglage modifié pour le rétablir.
- **Un menu de zone plus clair :** le clic droit montre ce qu'on fait avec la zone, rangé par intention, dans un menu dessiné comme les paramètres ; l'apparence d'une zone passe par Personnaliser….
- **Un seul style partout :** messages, questions, fenêtre de mise à jour, recherche et menus de l'icône de la barre des tâches et d'une icône prennent le style doux des paramètres.
- **Des filtres plus clairs :** Filtrer les fichiers ouvre une fenêtre qui explique les filtres et liste ceux qui sont actifs, chacun retirable d'un ✕ ; les motifs de nom et les noms de disposition se saisissent dans la même fenêtre.
- **Les réglages s'ouvrent en liste déroulante** dans le même style, au clavier comme à la souris.
- **Réorganiser en direct :** en déplaçant une icône, un espace ou un séparateur, les autres glissent à leur nouvelle place pendant le glisser.
- **La sélection s'efface** quand une icône s'ouvre ou que vous cliquez ailleurs.
- **Ctrl + rectangle de sélection** ajoute les icônes à la sélection au lieu de la remplacer.
- **Les explications des paramètres s'affichent en entier** dans toutes les langues.
- **Un portail sur un partage réseau hors ligne ne fige plus l'appli :** il est relu toutes les 30 s en arrière-plan, sans recharger les autres onglets.
- **Plus léger pour le PC :** le texte se dessine plus vite, les vignettes sont réutilisées, la configuration n'est écrite que si elle change, le mode « garder les fichiers sur le Bureau » enregistre une seule fois par rangement et ne fait plus rien tant que rien ne change, glisser des milliers d'icônes reste fluide, et un dépôt depuis un dossier réseau n'attend plus le réseau.
- **Les paramètres défilent au clavier** (flèches, Page préc./suiv., Début/Fin).

### Corrections

- **Plus de gel sur un raccourci vers un dossier réseau hors ligne :** le clic droit ou l'ouverture n'attendent plus le partage.
- **Garder les fichiers sur le Bureau, activé juste avant une déconnexion,** se termine au démarrage suivant : chaque fichier déplacé reste dans sa zone.
- **Le rangement continue quand le Bureau public est illisible,** et Ranger maintenant le signale quand votre propre Bureau l'est.
- **Configuration plus sûre :** une sauvegarde verrouillée ne bloque plus l'enregistrement et n'est jamais remplacée par une configuration vide, une configuration perdue est signalée, un import n'épingle plus d'anciens fichiers du Bureau, un import depuis un autre PC garde dans une zone les fichiers conservés sur ce Bureau, et annuler après un changement d'écran garde les zones à l'écran.
- **Ouvrir l'emplacement et Changer l'icône** vont au programme d'un raccourci qui a des arguments.
- **Tout masquer ferme une case de renommage restée ouverte,** et Dupliquer pendant un aperçu montre la copie tout de suite.
- **Paramètres et menus plus fluides :** le survol ne redessine que la surbrillance ; les longs menus défilent, et les langues de droite à gauche ouvrent les menus vers la gauche.
- **Le clic droit sur les raccourcis et les programmes est aussi rapide que dans l'Explorateur** (il prenait jusqu'à 0,3 s de plus avec une carte NVIDIA).
- **Plus de plantage** en cliquant sur le nom d'une icône dans une zone très étroite, ni en sélectionnant du texte dans une petite note.
- **Trier maintenant ne ferme plus l'appli** sur un raccourci qui n'est pas un jeu.
- **Le rangement automatique est plus juste :** un fichier qui arrive pendant un rangement est rangé ensuite, un dossier encore en cours de copie attend la fin, et un fichier que vous coupez ou glissez d'une zone vers le Bureau, ou collez dans une zone qui montre le Bureau, y reste.
- **Ctrl+Z annule ce que vous attendez :** il n'annule plus une action plus ancienne après un déplacement fait par Windows ou un rangement automatique, garde l'onglet affiché, et rend le bon nom après un changement de majuscules. Un collage qui n'apporte rien et un message d'erreur pendant un glisser n'effacent plus l'historique.
- **Les fichiers sont mieux protégés :** un dossier en lecture seule ou personnalisé garde ses réglages quand il change de disque, un nom finissant par un point vise le bon fichier, et les copies interrompues sont nettoyées.
- **AltGr ne déclenche plus de raccourcis** (par exemple Ctrl+Z avec AltGr+Z sur un clavier polonais).
- **Maj+F10 et la touche Menu ouvrent le menu là où vous travaillez :** sur l'icône sélectionnée, ou le menu de la zone si rien n'est sélectionné, où que soit la souris.
- **Le mode confidentialité ne laisse plus rien voir :** les noms sont masqués à nouveau après un aperçu, l'image d'un glisser-déposer et la zone de renommage sont masquées elles aussi, et les Paramètres au premier plan ne révèlent rien.
- **Dans un dossier ouvert dans une zone,** « Ouvrir le dossier » ouvre ce dossier, et un dépôt sur la barre y arrive.
- **Une icône système déposée sur une note** reste là où elle était au lieu de disparaître.
- **Fermer la fenêtre de mise à jour pendant le téléchargement** annule bien l'installation.
- **Les icônes du Bureau réapparaissent** si l'appli s'arrête brutalement pendant « Tout masquer ».
- **Une zone ouverte au survol se referme** quand une fenêtre s'ouvre par-dessus.
- **Une zone sans zone de titre collée en haut de l'écran** ne laisse plus de vide quand sa barre disparaît.
- **Plus fiable :** une zone hors de tout écran revient à l'écran, un redémarrage de l'Explorateur, une déconnexion ou une mise à jour gardent « Tout masquer » et le nom en cours de saisie, un renommage refuse les noms réservés par Windows, la recherche ignore plus d'accents et trouve les fichiers d'une zone qui affiche un dossier.
- **Les messages tiennent dans l'écran à toutes les échelles d'affichage :** une longue liste d'erreurs ne pousse plus les boutons hors de l'écran, et les textes ne sont plus coupés de 125 à 175 %, dans les messages comme dans les Paramètres.
- **Les raccourcis du Bureau public restent en place** quand le mode « garder sur le Bureau » est désactivé, même quand Windows les reconnaît comme des jeux.
- **Personnaliser… garde une couleur sur sa zone** si le raccourci des Paramètres est pressé pendant que le sélecteur de couleur est ouvert.
- **Les questions répondent à la première lettre de leurs boutons** dans toutes les langues, et « Démarrer avec Windows » s'affiche désactivé quand Windows le refuse.
