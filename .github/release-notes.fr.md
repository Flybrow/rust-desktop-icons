## Nouveautés de Rust Desktop Icons 1.7.2

### Nouveautés

- **Nouveau type de zone pour vos photos :** une zone affiche une photo, plusieurs, ou tout un dossier en diaporama, dans un cadre en chêne, en noyer, en bois peint ou en verre, avec une marge blanche ou façon photo instantanée. Vos fichiers restent où ils sont, et un logo (PNG, SVG) garde son fond transparent.
- **Nouveau type de zone pour vos vidéos :** une zone lit vos vidéos, avec des commandes qui apparaissent sous la souris, et les reprend où elles en étaient. Un clic garde une vidéo au-dessus des autres fenêtres, aussi petite que vous voulez, ou la met en plein écran.
- **Nouveau type de zone pour les caméras et le direct :** une zone affiche une caméra IP (RTSP ou MJPEG) avec le moins de retard possible, un flux en direct, YouTube ou Twitch. Les identifiants d'une caméra sont enregistrés chiffrés sur votre PC.
- **Ouvrir une photo ou une vidéo dans une zone :** faites un clic droit sur le fichier dans l'Explorateur, puis Ouvrir avec Rust Desktop Icons. Le lien d'un flux s'ouvre de la même façon.
- **Photo de fond dans vos zones :** l'image de votre choix s'affiche derrière les icônes, aussi discrète que vous voulez. Elle se règle dans les paramètres, Apparence → Zones, ou dans Personnaliser… pour une seule zone.
- **Fonds d'écran animés pris en charge :** le thème Glass et la couleur d'après le fond d'écran suivent un fond qui bouge, comme ceux de Wallpaper Engine. Rien ne tourne quand les zones sont recouvertes, et une option de la page Animations ralentit ce suivi à une fois par minute.
- **Créer une zone d'un clic droit sur le Bureau :** icônes, dossier, note, photos, diaporama ou caméra, tous les types de zone s'y trouvent, comme dans le menu Nouveau de Windows, l'icône de la barre système et le menu d'une zone. Sur Windows 11, cette entrée se trouve dans Afficher plus d'options.
- **Créer une zone en traçant un carré :** tracez-le sur le Bureau avec le clic droit, puis cliquez sur Créer une zone : elle prend la place du carré, avec les icônes qui s'y trouvaient. La flèche à côté propose les cinq autres types, et une option de la page Bureau des paramètres désactive cette proposition.
- **Options pour masquer le programme :** dans les paramètres, page Général, l'une le retire des menus du clic droit de Windows, l'autre masque son icône de la barre système.

### Améliorations

- **Nommer une nouvelle zone tout de suite (1.7.2) :** le titre d'une zone d'icônes est sélectionné dès sa création, il n'y a plus qu'à taper. Entrée valide le nom, Échap garde celui par défaut.
- **Zones plus fluides :** une zone enroulée s'ouvre sans à-coup, quel que soit l'onglet, et reste bien plus régulière quand le PC est occupé. Au passage de la souris, seul ce qui change est redessiné, au moins cinq fois plus vite qu'avant.
- **Menu de la barre système plus clair :** chaque type de zone a son icône et une ligne qui dit à quoi il sert, et le menu ne garde que ce qui sert tous les jours.
- **Animations même si celles de Windows sont coupées :** les paramètres signalent que Windows les a désactivées, et chaque animation des zones peut quand même être activée séparément.
- **Nouvelle licence, GPL-3.0 :** Rust Desktop Icons reste gratuit, et tout programme fait à partir de lui doit maintenant rester libre lui aussi. Les versions jusqu'à la 1.6.1 restent sous licence MIT.

### Corrections

- **Menu clair en mode sombre corrigé (1.7.2) :** le menu Windows d'une icône est maintenant sombre quand le programme est en mode sombre, et clair quand il est en mode clair.
- **Zone photo vide à l'allumage du PC corrigée (1.7.1) :** une zone qui affiche une photo, un diaporama ou une vidéo pouvait rester vide à l'allumage du PC, au redémarrage de l'Explorateur ou quand les écrans changent, jusqu'à ce que le programme soit relancé. Vos fichiers n'ont jamais été touchés.
- **Zones en double à l'allumage du PC corrigées :** chaque zone pouvait s'ouvrir deux fois, une copie exactement sur l'autre, et une zone supprimée laissait alors à l'écran une copie impossible à déplacer ou à cliquer. Chaque zone ne s'ouvre plus qu'une fois.
- **Affichage du Bureau (Win+D) corrigé :** il fonctionne de nouveau après un clic dans une zone : le Bureau s'affiche même par-dessus une fenêtre en plein écran, un second Win+D ramène vos fenêtres, et toutes les zones reviennent avec le Bureau, plus seulement la première.
- **Zones trop sombres au bord de l'écran corrigées :** avec le thème Glass, une zone contre un bord n'est plus assombrie.
- **Ouvrir l'emplacement du fichier corrigé :** avec un autre gestionnaire de fichiers que l'Explorateur, il n'y a plus de faux message Dossier indisponible, et les zones ne se bloquent plus pendant que l'autre programme s'ouvre.
- **Utilisation sans l'Explorateur de Windows corrigée :** Choisir une autre application… ouvre une fenêtre entière au milieu de l'écran, et un double-clic sur le Bureau vide masque et réaffiche de nouveau les icônes.
- **Dossier resté ouvert dans une zone corrigé :** avec l'option Revenir au début en cliquant ailleurs, il se referme aussi quand vous passez des paramètres à un programme dont la fenêtre s'était ouverte en arrière-plan.
- **Nouvelle zone mal placée corrigée :** elle apparaît sous la souris et non juste au-dessus.
