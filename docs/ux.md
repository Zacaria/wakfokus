# UI/UX de WakFocus

Direction retenue le 19 décembre 2026 : **Stasis**. Elle est appliquée à toutes les fenêtres. Ce document décrit ce qu'elle fixe, les règles que chaque écran respecte et la commande qui les vérifie.

## La direction Stasis

Le Wakfu et la Stasis sont les deux énergies du jeu. Le turquoise porte ce que l'équipe produit (dégâts infligés), le violet ce qu'elle encaisse (dégâts reçus). Le vert porte les soins, le bleu les boucliers et le tour en cours.

- **Couleurs** : variables dans `apps/desktop/src/app.css` (`--dealt`, `--received`, `--healing`, `--shields`, `--turn`, `--panel`, `--line`…), exposées à Tailwind dans `tailwind.config.cjs`. Les couleurs des barres du Kikimeter lisent ces variables (`lib/kikimeter.ts`).
- **Polices** : Bricolage Grotesque (titres), Instrument Sans (texte), JetBrains Mono (chiffres). Elles sont embarquées (`@fontsource-variable/*`) : l'interface s'affiche hors ligne.
- **Trame** : dither de Bayer 4 × 4 dessiné dans un canvas (`lib/dither.ts`). Elle porte une information : le personnage dont c'est le tour, un bloc en attente. Jamais sur une jauge : les barres restent pleines pour que le chiffre se lise (retour du 20 décembre).
- **Barre de titre** : la trame s'efface 24 px avant les boutons Réduire et Fermer, qui prennent un fond au survol (rouge pour Fermer). La fenêtre est transparente : seul le cadre arrondi se dessine, aucun coin carré ne dépasse.
- **Menu Stasis du panneau Monstres** : texte et chevron seuls, sans cadre ; un fond léger n'apparaît qu'au survol ou menu ouvert.
- **Mouvement** : Motion (`lib/motion.ts`). Les animations jouent aussi sous « Réduire les animations », 1,6 fois plus lentes, sans pulsation ni flash.
- **Thèmes** : sombre par défaut, clair disponible dans Paramètres. Les fenêtres posées sur le jeu (Kikimeter, notification, pastille) restent sombres dans les deux thèmes.

## Surfaces

| Surface | Fichier | Taille de fenêtre |
| --- | --- | --- |
| Fenêtre principale, onglets Paramètres, Kikimeter, Statistiques, OCR (seulement avec la méthode OCR), Diagnostic, Journal | `apps/desktop/src/App.svelte` | 1040 × 720, minimum 820 × 620 |
| Mise en route, au premier lancement et depuis Diagnostic | `Setup.svelte` | dans la fenêtre principale |
| Kikimeter par-dessus le jeu | `Kikimeter.svelte`, `KikiHead.svelte` | 420 × 260, redimensionnable |
| Monstres et donjon (Stratfu) | `KikimeterStratfu.svelte` | dans le Kikimeter |
| Pastille de réouverture | `KikimeterHandle.svelte` | 30 × 30 |
| Notification de tour | `Overlay.svelte` | 420 × 180 |
| Calibrateur OCR | `CalibrationOverlay.svelte` | plein écran |

## Règles tenues par chaque écran

| Règle | Référence | Dans WakFocus |
| --- | --- | --- |
| Vue d'ensemble d'abord | Shneiderman, « The Eyes Have It » | Paramètres s'ouvre sur « Maintenant » : fenêtres Wakfu, à qui le tour, combat en cours, état du journal. Les réglages viennent dessous. |
| Explication visible | Nielsen Norman Group, help and documentation | Chaque réglage porte sa phrase d'aide visible. |
| Ce qui demande une action | NN/g, visibilité de l'état du système | Le bloc « En attente de vous » apparaît seulement quand l'app attend une action, depuis tous les onglets, avec un badge sur l'onglet concerné. |
| Clavier | W3C ARIA APG, Tabs | Flèches, Début et Fin changent d'onglet. Le focus est toujours visible. |
| États explicites | NN/g, heuristique 1 | Chargement, vide, erreur et succès ont chacun leur texte. Une valeur absente s'écrit « non mesuré », jamais 0. Un combat partiel le dit sur sa ligne. |
| Mots concrets, un mot par chose | NN/g, cohérence et standards | Kikimeter, notification, journal, premier plan, tolérance, fenêtre Wakfu. Le journal écrit des phrases (« C'est le tour de … », `lib/journal.ts`). |
| Annuler plutôt que confirmer | NN/g, contrôle et liberté | Supprimer et effacer agissent tout de suite, avec « Annuler » pendant 6 secondes (`lib/undo.ts`). Aucun `confirm()`. |
| Une adresse par vue | Nielsen, « URL as UI » | Chaque onglet a son adresse (`#onglet=statistiques`) et le retour arrière fonctionne (`lib/route.ts`). |
| Cibles de 44 px | Apple HIG ; WCAG 2.5.8 | Les contrôles principaux de la fenêtre principale restent à au moins 44 px. Les boutons de fenêtre de la barre de titre et les actions denses des personnages font 28 px, au-dessus du minimum WCAG 2.5.8 de 24 px : à 44 px le propriétaire les trouvait « trop gros » (20/12). Le Kikimeter posé sur le jeu garde des boutons de 26 px : à 44 px la poignée chevauchait « Combat suivant ». La poignée de hauteur du panneau Monstres est un trait de 2 px avec une zone de saisie invisible de 16 px sur toute la largeur (« trop épais » à 44 px) ; les flèches du clavier la remplacent. |
| Contraste AA | WCAG 2.2, 1.4.3 | Aucun texte sous 4,5:1, dans les deux thèmes. |
| Temps de réponse | NN/g, « Response Time Limits » | Non mesuré dans l'app native. |

À 1040 × 720, Paramètres, Kikimeter, Statistiques, Diagnostic et Journal tiennent sans défilement de page ; dans Statistiques, la liste et le graphique défilent chacun dans leur boîte et les totaux restent visibles.

## Vérifier

L'audit ouvre l'app servie par `pnpm dev` dans Chromium, avec un IPC Tauri simulé et des personnages fictifs. Il vérifie chaque onglet en sombre et en clair à 1280, 1040, 820 et 390 px (la fenêtre ne descend pas sous 820 ; 390 sert à relire sur téléphone), puis les fenêtres posées sur le jeu : cibles de 44 px (24 px pour le Kikimeter), contraste, vocabulaire, débordement, clavier, états, animations sous les deux réglages de mouvement, aucune requête réseau.

```sh
cd apps/desktop && pnpm dev                 # http://127.0.0.1:1420
node docs/ux/tools/audit.mjs <dossier de sortie> [--base http://127.0.0.1:1420] [--only main|overlays]
```

Le script cherche le paquet `playwright` ; `PW_MODULE=<chemin>/playwright/index.js` en désigne un déjà installé, `CHROMIUM` le navigateur. Il écrit une capture par écran et `report.json` dans le dossier de sortie, et sort en erreur s'il reste un écart.

Ce dépôt est public : les captures et les données de test ne contiennent que des personnages fictifs. Ne jamais y ajouter de noms de personnages, de combats ou de lignes de journal réels.
« Suivre le tour » utilise le journal du jeu et recherche pendant 3 secondes le titre de fenêtre du héros, qui peut changer après la ligne de début de tour. Choisir une archive `wakfu.log.N` sélectionne la racine `wakfu.log` de sa famille. La « Mise en route » (`lib/setup.ts`) guide un nouveau joueur jusqu'à la première bascule : chaque étape se coche d'après l'état réel, jamais d'après un clic. Paramètres l'ouvre sur l'étape de l’option Java ; aucun fichier du jeu n’est modifié.

« Méthode de détection » choisit entre « Journal du jeu » (par défaut) et « OCR ». Les réglages OCR, le calibrateur et la demande « Enregistrement de l'écran » n'apparaissent qu'avec OCR ; les instructions du lanceur n'apparaissent qu'avec le journal.
