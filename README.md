# Volcano

Jeu de plateau original pour 2 à 4 joueurs, dans le navigateur, sur un réseau local.
Un archipel, un volcan, et des clans qui négocient bambou, nacre, corail, taro et obsidienne.

Tout est écrit en Rust : règles, serveur, et client 3D compilé en Wasm.

## Jouer

Il faut Rust installé par [rustup](https://rustup.rs). Dans ce dossier :

```sh
cargo xtask run
```

La première compilation télécharge les bibliothèques et prend quelques minutes. Ouvre ensuite
`http://localhost:8080`. Les autres ordinateurs ouvrent l'adresse affichée dans le terminal,
puis saisissent le code de la table.

- macOS peut demander d'autoriser les connexions entrantes : accepte, sinon les autres ne verront pas la partie.
- Port déjà pris : `cargo xtask run --port 9000`.
- Pour garder un seul fichier : `cargo xtask build` produit `target/release/volcano`, qui contient aussi le site.

Souris : glisser pour tourner autour du plateau, molette pour zoomer, survol d'une carte pour l'animer.

Le panneau de droite se replie pour agrandir la vue du plateau. « Journal » y montre ou cache le fil de la
partie et les messages, « Tirages » la répartition des lancers de dés. Ces choix sont retenus d'une partie à l'autre.

## Pourquoi on ne peut pas tricher

- Le serveur lance les dés, mélange les présages et valide chaque coup. Le navigateur ne fait que proposer.
- Chaque joueur reçoit sa propre vue : la main des autres, la pioche et le hasard à venir ne lui sont jamais envoyés.
- Un siège est lié à un jeton secret. Un rechargement de page le retrouve, un autre joueur ne peut pas le prendre.

Le serveur tourne sur un ordinateur : c'est la personne qui le tient qui doit être digne de confiance.

## Architecture

| Crate | Rôle |
|---|---|
| `domain` | Les règles. Aucune dépendance, aucune entrée/sortie, hasard déterministe. |
| `bot` | L'adversaire. Il ne reçoit que la vue de son siège. |
| `application` | Salons, reconnexion, rythme des bots. Reçoit des messages et l'heure, rend des messages. |
| `server` | Adaptateur réseau (axum, WebSocket). Embarque le site. |
| `client` | Adaptateur navigateur (WebGL 2, interface). En solo, il fait tourner `application` sur place. |
| `xtask` | Construction : Wasm, puis serveur. |

`domain`, `bot` et `application` sont compilés à la fois en natif et en Wasm.

```sh
cargo test                                                   # règles, secrets, reconnexion, parties simulées
cargo test --release -p bot -- --nocapture                   # équilibrage sur 4 500 parties
```

Pour régler le jeu, les coûts et seuils sont en tête de `crates/domain/src/game.rs`. L'archipel change à
chaque partie : trois bras identiques autour du centre, puis le volcan sur l'un des hexagones. Les règles
qui écartent les formes injouables (portée, îlots pendants, emplacements à trois îlots, voisins du volcan)
sont en tête de `topology.rs`. Relance ensuite la simulation pour vérifier l'équilibre.

## Licences

Code : MIT. Police Bricolage Grotesque : SIL Open Font License (voir `web/bricolage-LICENSE.txt`).
