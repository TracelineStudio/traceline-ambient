# Les playlists — format 1

Un morceau ne finit jamais de lui-même, et l'arrêter coupe le son. Une
*playlist* dit quels morceaux sont joués, combien de temps chacun, et avec
quelle lenteur l'un cède la place au suivant. C'est un fichier texte, écrit
comme un morceau.

Les mots-clés du format sont en anglais et ne se traduisent pas.

English version: [`playlist.md`](playlist.md). Les morceaux eux-mêmes sont
décrits dans [`notation.fr.md`](notation.fr.md).

## Jouer une playlist

Préparez le [catalogue musical épinglé][catalog] avant de jouer ses playlists.

[catalog]: ../../../README.md#music-catalog

```bash
cargo run -p traceline-score --release --features playback --example play -- --playlist target/ambient/score-pack/playlists/evening.txt
```

Chaque entrée joue pendant ses minutes, puis la suivante arrive. À tout
moment vous pouvez avancer vous-même, en tapant :

| Ligne tapée | Ce qu'elle fait |
| --- | --- |
| `n` ou `next` | passe à l'entrée suivante |
| `p`, `prev` ou `back` | revient à la précédente |
| `go forest` ou `go 3` | va à l'entrée de ce nom, ou de ce numéro compté à partir de 1 |
| `forest` | la même chose, par le nom seul |

Un changement demandé pendant qu'un autre est en cours attend qu'il soit
fini ; demandé deux fois, seul le dernier est fait. Tout ce que le lecteur
comprend pour un morceau marche encore : le nom d'une atmosphère,
l'intensité, `d` et une densité, `v` et un volume. Ils agissent sur l'entrée
qui joue, et l'entrée suivante arrive avec les siens.

`--example render --playlist FICHIER --minutes M` écrit la playlist dans un
fichier WAV au lieu de la jouer, en avançant à l'horloge.

## Le fichier

```text
format 1
title An evening of writing
fade 45        # seconds one piece takes to give way to the next
minutes 8      # how long each plays, unless it says otherwise

[cloister]
piece ../pieces/cloister.txt

# The engine's own ambient style, by a fire.
[embers]
style ambient
atmosphere fireside
density 0.6

[attic]
piece ../pieces/attic.txt
minutes 5
fade 30
```

Avant la première entrée :

| Ligne | Sens | Si elle manque |
| --- | --- | --- |
| `format 1` | la version de ce format. À écrire en premier | lu comme du format 1 |
| `title Quelques mots` | le titre de la playlist | aucun |
| `fade 45` | les secondes que met un morceau à céder la place au suivant, de 0 à 600 | 30 |
| `minutes 8` | la durée de chaque entrée, de 0,1 à 1440 | 8 |
| `repeat no` | si la première entrée suit la dernière : `yes` ou `no` | `yes` |
| `vary no` | si une entrée est une autre musique à chaque passage : `yes` ou `no` | `yes` |

Une entrée commence par son nom entre crochets, libre et unique, et dit ce
qu'elle joue par une seule de ces lignes :

| Ligne | Sens |
| --- | --- |
| `piece ../pieces/shore.txt` | un fichier de morceau, par son chemin depuis le dossier de la playlist |
| `style ambient` | un des styles du moteur, `ambient`, `lofi`, `folk` ou `pulse`, sans fichier |

et peut régler :

| Ligne | Sens | Si elle manque |
| --- | --- | --- |
| `minutes 5` | la durée de cette entrée | celle de la playlist |
| `passes 2` | à la place de `minutes`, pour un morceau écrit : combien de fois il est joué en entier, de 1 à 64. L'entrée est alors quittée à la fin du morceau lui-même : voir plus bas | à l'horloge |
| `fade 30` | les secondes du fondu qui fait entrer *cette* entrée | celui de la playlist |
| `atmosphere forest` | l'ambiance dans laquelle elle est jouée : `neutral`, `noir`, `thriller`, `scifi`, `forest`, `cave`, `fireside`, `tavern` ou `action` | celle du lecteur |
| `intensity 0.7` | de 0 à 1 | celle du lecteur |
| `density 0.6` | son remplissage, de 0 à 1 | celui du lecteur |
| `seed 7` | la graine dont elle est tirée, la même à chaque passage de l'entrée | la graine du lecteur, la place de l'entrée et le nombre de ses passages : ni deux entrées, ni deux passages ne sont la même musique |

Un `#` ouvre un commentaire quand il commence un mot. Un fichier de morceau
absent ou faux est refusé à la lecture de la playlist, avec le nom de
l'entrée, avant que rien ne soit joué.

## Quitter un morceau à sa fin

À l'horloge, une entrée est quittée là où ses minutes s'achèvent, au milieu
d'une phrase si cela tombe ainsi, et la suivante entre en fondu par-dessus.
Cela convient à une musique sans début ni fin. Cela ne convient pas à des
morceaux écrits entendus l'un après l'autre, les parties d'un album : deux
parties de tempos différents sonnent ensemble pendant tout le fondu, et une
partie est coupée là où elle se trouve.

`passes` quitte un morceau écrit à sa propre fin. Le morceau est joué en
entier autant de fois que demandé, ses sections dans l'ordre une fois puis
ce qui suit son point de boucle à chaque fois, et le fondu vers l'entrée
suivante est réglé pour finir exactement quand le morceau finit. L'entrée
suivante entre donc sur la dernière section du morceau, et le morceau a
disparu avant de recommencer.

Donnez donc à un tel morceau une dernière section faite pour être quittée :
sans batterie, le vent qui monte. Donnez au suivant une première section
où l'on peut entrer, et gardez le `fade` plus court que les deux : une
douzaine de secondes, là où une playlist de morceaux d'ambiance en prend
quarante. `playlists/nebula.txt` est écrite ainsi.

**Une playlist qui finit.** Avec `repeat no`, une playlist dont la dernière
entrée compte en passages finit avec elle : le dernier morceau descend
jusqu'au silence en atteignant sa fin, sur la durée qu'il a mise à entrer,
et rien ne suit. Le lecteur dit alors que la playlist est finie et
s'arrête. Le programme de rendu l'écrit en entier, jusqu'à sa fin, sans
qu'on lui dise sa durée :

```text
cargo run -p traceline-score --release --example render -- \
    --playlist target/ambient/score-pack/playlists/nebula.txt --bits 16 \
    --out target/ambient/album/Nebula.wav
```

`--bits 16` écrit le fichier que tous les lecteurs lisent ; sans lui, le
fichier est en flottant 32 bits. Une playlist qui reboucle, ou dont la
dernière entrée est quittée à l'horloge, n'a pas de fin : elle est rendue
pendant les `--minutes` demandées.

Ajoutez `--finish` à un rendu destiné à être diffusé. L'ensemble est amené
au niveau auquel les services de streaming jouent tout, -14 LUFS, aucune
crête ne dépasse -1 décibel, et les passages les plus forts sont
légèrement retenus :

```text
cargo run -p traceline-score --release --example render -- \
    --playlist target/ambient/score-pack/playlists/nebula.txt --bits 16 --finish \
    --out target/ambient/album/Nebula.wav
```

`--loudness -16` vise un autre niveau, `--ceiling -2` abaisse encore les
crêtes, et `--glue` dit à quel point les passages forts sont retenus, de
`0`, pas du tout, à `1` ; c'est `0.5` par défaut. Le rendu est fait trois
fois, puisqu'il faut connaître le niveau de l'ensemble avant d'en écrire la
première note : il prend donc trois fois plus de temps. Un seul gain sert
pour tout le fichier : fini d'un bloc, un album garde ses morceaux calmes
plus bas que ses morceaux forts, alors que chaque morceau fini seul
sortirait aussi fort que les autres. La commande termine en disant ce
qu'elle a fait ; un limiteur descendu de plus de quelques décibels veut
dire que le niveau demandé est plus que ce que la musique peut donner sans
être écrasée. `--example analyze` mesure n'importe quel fichier WAV de la
même façon.

C'est sur une musique avec batterie, finie plus fort que cela, que le
limiteur descend le plus : il baisse tout le mixage à chaque coup de
batterie, et on entend la musique plonger sur chaque temps. `--clip 3`
écrête à la place jusqu'à trois décibels d'une crête, pendant les quelques
millisecondes qu'elle dure, et laisse au limiteur ce qui dépasse. C'est
`0`, rien d'écrêté, par défaut.

`--example play` accepte aussi `--finish` et `--loudness`, pour entendre un
morceau ou une playlist tels qu'ils seront diffusés. Il rend d'abord la
musique en silence pour en mesurer le niveau, en entier pour une playlist
qui a une fin, ce qui prend un moment ; le gain trouvé est gardé tant que
la musique joue, si bien qu'un changement fait au fichier d'un morceau
s'entend plus fort ou plus bas, comme il a été fait.

## La même entrée, une autre musique

Une musique générée n'a pas à se répéter, et une playlist qui reboucle ne se
répète pas : à chaque passage, une entrée est tirée d'une autre graine. Un
morceau de boucles est alors dans une autre tonalité, avec d'autres boucles
et d'autres phrases ; un morceau écrit garde ses notes et varie par les
choix qu'il laisse ouverts, ses versions et ses sections tirées au sort ; le
style lofi prend un autre tempo et d'autres accords. Le premier tour est
toujours le même pour une graine de lecteur donnée.

Une entrée qui nomme sa `seed` est la même musique à chaque fois, et
`vary no` en tête fige toutes les entrées d'un coup. C'est ce que demandent
des lieux dans un jeu de rôle : revenir à la taverne, c'est retrouver sa
musique.

## Comment un changement passe inaperçu

Les deux morceaux se chevauchent pendant la durée du fondu, et ils
n'échangent pas leurs places : celui qui arrive est là avant que celui qui
part ne soit parti. Les minutes d'une entrée se comptent du moment où elle
commence à entrer au moment où la suivante le fait : le fondu appartient
donc aux deux.

- **Le morceau qui arrive entre déjà en train de jouer.** Il a tourné sans
  être entendu pendant un moment : ses boucles sont lancées et sa pièce est
  pleine. Vingt-cinq secondes pour un morceau de boucles, qui met du temps
  à se rassembler, trois pour un morceau dont le début mérite d'être
  entendu. Il monte sur une courbe en S, trop lentement d'abord pour être
  remarqué, et il est à son niveau aux six dixièmes du fondu.
- **Le morceau qui part descend à vitesse constante**, en décibels, du
  cinquième du fondu jusqu'à sa fin : moins d'un décibel par seconde pour un
  fondu de quarante-cinq secondes. Un fond continu, du vent ou un feu, est
  ce que l'oreille suit dans un fondu. Descendu régulièrement, et sous une
  musique déjà arrivée, il s'éloigne sans instant où il cède et laisse un
  vide.
- **Le morceau qui part s'éclaircit** : ses boucles sont priées de se taire
  l'une après l'autre, si bien qu'aux six dixièmes du fondu il ne commence
  plus aucune note. Deux harmonies ne s'entendent donc jamais pleinement
  ensemble. Un morceau écrit n'a pas de boucles à éclaircir : il se contente
  de descendre.
- **Les deux ne sont jamais trop forts ensemble.** Pendant un moment ils
  sont tous deux près de leur niveau ; s'ils montent trop haut, ils sont
  retenus aussitôt, puis relâchés lentement.

Quarante-cinq secondes est une bonne durée : elle laisse aux deux morceaux
le temps de s'accorder. Un fondu court, d'une douzaine de secondes,
s'entend comme un changement.

## Pour un jeu de rôle

Une playlist est aussi un ensemble de scènes. Donnez à chaque entrée le nom
d'un lieu ou d'un moment, de longues `minutes` pour que rien ne change tout
seul, `repeat no`, et `vary no` pour que chaque lieu garde sa musique : le meneur tape un nom et la musique suit la table.
[`playlists/adventure.txt`](https://github.com/TracelineStudio/traceline-score-music/blob/c3cc3eac0d56b634d95b11770dda4d815e846df8/playlists/adventure.txt) est écrite ainsi.

## Ce que les playlists ne savent pas encore faire

- Deux morceaux de tonalités différentes se chevauchent pendant le fondu.
  L'éclaircissement en cache l'essentiel ; rien ne fait prendre au morceau
  qui arrive la tonalité de celui qui part.
- Les tempos ne sont pas accordés non plus : deux morceaux à pulsation
  glissent l'un contre l'autre tant qu'on entend les deux.
- Un changement n'attend rien de musical : il commence quand on le demande,
  pas à la fin d'une phrase ou d'une section.
- Pas d'ordre aléatoire, et pas d'entrée plus rare qu'une autre.
- Un fondu n'a qu'une forme ; on ne peut pas le rendre droit, ni le tenir à
  mi-chemin.
- Deux morceaux de niveaux très différents ne sont pas égalisés : passer
  d'un morceau fort à un morceau doux s'entend encore comme une baisse,
  seulement lente.
- Les touches du lecteur sont la seule entrée : rien d'autre ne peut encore
  demander un changement, comme un jeu ou l'application.
- Le fichier de playlist n'est pas rechargé pendant la lecture.
- Chaque entrée est jouée depuis son début : revenir dans un lieu ne le
  reprend pas là où on l'avait laissé.
