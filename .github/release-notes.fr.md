## Nouveautés de Rust Desktop Icons 1.5.1

### Améliorations

- **Les mises à jour attendent la fin de votre partie :** quand une nouvelle version sort pendant que vous jouez ou présentez en plein écran, la proposition attend que vous ayez fini.
- **Les mises à jour qui échouent sont signalées :** si une mise à jour ne peut pas s'installer, l'application le dit à son prochain démarrage.

### Corrections

- **Win+D affiche de nouveau le bureau par-dessus les jeux en plein écran** et les autres fenêtres plein écran (issue #7).
- **Les fichiers déplacés vers un autre disque sont mieux protégés :** une copie interrompue ne laisse plus de fichier tronqué sous le vrai nom.
- **Le tri automatique attend les fichiers encore utilisés,** comme une copie en cours ou un enregistrement, au lieu d'afficher une erreur, et ne déplace plus un nouveau dossier pendant que vous le nommez.
- **Annuler (Ctrl+Z) annule la bonne action :** après une suppression ou un collage de fichiers, il n'annule plus une action plus ancienne, une note garde le texte tapé, et un fichier renommé à son arrivée retrouve son nom.
- **Les documents et dossiers d'un dossier Jeux** ne sont plus rangés comme des jeux.
- **Les règles par ancienneté ne renvoient plus les fichiers** d'un onglet à l'autre en boucle.
- **Une nouvelle zone ne prend plus la place d'une zone supprimée** quand vous restaurez une disposition enregistrée.
- **Les dossiers hors ligne restent signalés comme indisponibles** quand vous changez d'onglet, et l'onglet affiché se charge en premier.
- **Les zones gardent leur taille** quand vous changez l'échelle d'affichage.
- **Plus fiable :** coller du texte dans une note, le filtre après l'ajout d'un onglet, la saisie d'un raccourci dans les Paramètres, le changement de langue et le double-clic sur le bureau après une mise en veille.
