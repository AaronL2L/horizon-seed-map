# Horizon Seed Map

Carte des biomes et des structures d'une seed Horizon, calculée sur ton PC sans lancer le jeu. Une seule fenêtre Windows, pas d'installation.

- **Trois dimensions** : Overworld (surface et grottes), Nether, End.
- **Carte infinie** : elle se calcule au fur et à mesure que tu te déplaces ou zoomes.
- **Tous les biomes d'Horizon**, y compris la Forêt mouchetée et les Grottes de soufre.
- **Structures** : villages, cités antiques, salles des épreuves, manoirs, monuments, forteresses, bastions, cités de l'End, etc.
- **Ton monde** : choisis une sauvegarde et la carte ajoute les zones déjà explorées et les structures déjà trouvées.
- **Recherche** : le biome le plus proche de ta position, les biomes rares, une coordonnée.

Il faut avoir lancé Horizon au moins une fois : l'appli lit les données de génération et les textures dans le cache du launcher (`%APPDATA%\horizon\.horizon-cache`). Aucune texture du jeu n'est fournie ici.

Sur un monde de test, 97 % des biomes de surface et 132 structures sur 133 correspondent au jeu. Les cités de l'End sont approximées : l'appli ne calcule pas la hauteur exacte des îles.

## Utilisation

Télécharge `horizon-seed-map.exe` dans les [releases](../../releases), lance-le, entre une seed ou choisis un monde.

- Glisser : déplacer. Molette : zoomer.
- Double-clic : placer ta position.
- Clic droit sur une structure : la marquer comme visitée.
- Ctrl+F : chercher un biome, une structure ou des coordonnées (`120 -340`).

## Compiler

Rust stable et WebView2 (présent sur Windows 10 et 11).

```
cargo build --release
```

L'exe se trouve dans `target/release/horizon-seed-map.exe`.

## Licence

MIT. Minecraft est une marque de Mojang ; ce projet n'est affilié ni à Mojang ni à l'équipe d'Horizon.
