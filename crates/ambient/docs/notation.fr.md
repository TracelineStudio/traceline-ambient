# La notation des morceaux — format 1

Un *morceau* est une musique écrite note par note, dans un fichier texte, et
rejouée telle quelle par le moteur sur des synthétiseurs modélisés à la
manière des années 1970. Ce document décrit tout le format : il doit suffire
à une personne, ou à un modèle de langage à qui on le donne comme consigne,
pour écrire un morceau que le moteur accepte.

Il existe deux autres sortes de morceau, sans aucune note écrite : voir
[Les morceaux générés](#les-morceaux-générés) pour des boucles à la manière
de l'ambient, et [Un groove](#un-groove--le-style-lofi) pour un groupe lofi.

Les mots-clés de la notation sont en anglais et ne se traduisent pas.

English version: [`notation.md`](notation.md).

Le [moteur de lecture](reading.md) reçoit la scène, le style, l’intensité,
la graine, le silence et les événements hors de la notation. Ces commandes
n’ajoutent aucun mot-clé et ne changent pas la lecture des partitions.
Le [pont Android](../../android-bridge/README.md) accepte ces mêmes
commandes.

- [Jouer un morceau](#jouer-un-morceau)
- [Un premier morceau](#un-premier-morceau)
- [Le fichier](#le-fichier)
- [Le temps](#le-temps)
- [Les notes](#les-notes)
- [Les sections](#les-sections)
- [Les pistes](#les-pistes)
- [L'arpégiateur](#larpégiateur)
- [Un morceau qui ne se répète pas](#un-morceau-qui-ne-se-répète-pas)
- [Les motifs](#les-motifs)
- [Les sons](#les-sons)
- [Les courbes](#les-courbes)
- [Les morceaux générés](#les-morceaux-générés)
- [Un groove : le style lofi](#un-groove--le-style-lofi)
- [Comment c'est joué](#comment-cest-joué)
- [Limites](#limites)
- [Erreurs](#erreurs)
- [Ce que le format ne sait pas encore faire](#ce-que-le-format-ne-sait-pas-encore-faire)

## Jouer un morceau

Préparez le [catalogue musical épinglé][catalog] avant de jouer ses exemples.

[catalog]: ../../../README.md#music-catalog

```bash
cargo run -p traceline-score --release --features playback --example play -- --piece target/ambient/score-pack/pieces/nebula-1.txt
```

Le lecteur relit le fichier à chaque enregistrement, sans couper le son :
changez une note ou un réglage, enregistrez, écoutez. Il garde sa place dans
le morceau. Si le nouveau texte est faux, il affiche l'erreur et continue
avec la dernière version correcte.

Pour travailler un endroit ou un son du morceau plutôt que de l'écouter
d'un bout à l'autre, tapez une ligne pendant la lecture, ou lancez le
lecteur avec l'option du même nom :

| Tapé | Option | Ce que cela fait |
| --- | --- | --- |
| `from theme` | `--from theme` | Va tout de suite à une section : son premier pas est le prochain joué |
| `from 1:35` | `--from 1:35` | Va à un instant : le morceau exactement tel qu'il est alors, ce qui demande un moment de calcul, environ une seconde par demi-minute franchie |
| `loop`, `loop theme`, `loop off` | `--loop theme` | Rejoue sans fin la section en cours ; va à une section et y reste ; repart. Aller à un instant fait repartir aussi |
| `solo lead bass` | `--solo lead,bass` | Ne laisse entendre que ces sons |
| `mute drums` | `--mute drums` | Retire un son de ce qui s'entend |
| `all` | | Fait revenir tous les sons |
| `where` | | Dit où en est la musique : l'instant, la section et la mesure |

Un son est une machine (`strings`, `pad`, `sequence`, `sequence2`, `bass`,
`lead`, `lead2`, `drums`, `wind`), une ligne que le morceau déclare ou
une partie générée par son nom, `drone`, un joueur du groupe lofi ou
`place` ; `solo` tout seul donne la liste de ceux du morceau. Les joueurs du groupe sont `keys`, son piano, qui joue
les accords et la mélodie, `bass`, et `drums` avec les charlestons ;
`band` désigne les trois. `bass` et `drums` sont la basse et la batterie,
que ce soit le groupe ou une machine qui les joue. Les tambours vont
ensemble, tous les six, et l'arpégiateur est la `sequence`. Un joueur du
groupe est écarté avant la bande : entendu seul, il a la bande pour lui,
et le souffle comme les craquements restent tant qu'un des trois est
entendu. Un son écarté continue de jouer sans être entendu, et son écho comme sa
part de réverbération partent avec lui : rappelé, il est là où il aurait
été.

Avec `--loop`, une section tourne pendant qu'on modifie son fichier et
qu'on l'enregistre : c'est ainsi qu'on en écrit une. Ce `loop` est celui du
lecteur et dure tant qu'on le demande ; la ligne `loop` d'un morceau dit où
le morceau revient après sa dernière section.

`--example render`, avec le même `--piece FICHIER`, écrit un fichier WAV au
lieu de jouer, et accepte aussi `--from INSTANT`, `--solo` et `--mute` : un
passage, ou un seul son du morceau, dans un fichier à lui. `--stems DOSSIER`
écrit d'un coup tous les sons du morceau, chacun dans son fichier dans ce
dossier, faits de sorte que les fichiers superposés redonnent le morceau.
Dans le code,
`Piece::parse(texte)` lit un morceau, `AmbientEngine::with_piece` le joue,
et `replace_piece` en met un autre à sa place pendant la lecture ;
`start_from`, `go_to`, `stay` et `set_heard` sont ce qu'appellent les
lignes ci-dessus.

## Un premier morceau

Le plus petit morceau est une section qui contient un accord :

```piece
format 1
tempo 90

[only]
bars 2
strings: [c3 g3 e4]:32
```

Il joue deux mesures d'un accord de do majeur aux cordes, indéfiniment.

## Le fichier

Enregistrez un nouveau morceau sous `mon-morceau.tlscore` dans votre
éditeur de texte. Ce fichier texte UTF-8 au `format 1` s'ouvre depuis
le Finder ou Fichiers dans le lecteur installé. L'extension ne change
ni la notation ni la musique, et le lecteur attend la commande de lecture.
Les morceaux `.tlambient` et `.txt` s'ouvrent toujours manuellement. Le dialogue Open du lecteur de bureau et
les outils en ligne de commande acceptent toute extension. Gardez les noms
fournis et les références aux albums inchangés. Renommer ou déplacer un
morceau le sépare de ses notes d'écoute dans le lecteur de bureau. Les
playlists, albums compagnons, styles, recettes de banques et fichiers de
récupération des notes gardent `.txt`.

Le Finder et l'ouverture de fichiers externes sur iPhone limitent la
quantité de notes et de sections que la notation peut développer. Si un
morceau est trop complexe, le message indique où le simplifier ou le
scinder. Le bouton **Open…** du lecteur de bureau et les outils en ligne
de commande conservent leurs limites actuelles.

Utilisez **Ouvrir** ou **Ouvrir avec** dans votre éditeur de texte pour
modifier un morceau. Vous pouvez associer `*.tlscore` et `*.tlambient`
au texte brut dans les réglages du projet de votre éditeur.
Par exemple, ajoutez cette entrée au réglage `files.associations` d'un
espace de travail VS Code (pas aux réglages globaux pour `.tla`, également
utilisé par TLA+) :

```json
"files.associations": {
  "*.tlscore": "plaintext",
  "*.tlambient": "plaintext"
}
```

Le lecteur ne crée ni n'enregistre de morceaux.

Un morceau se lit ligne par ligne. Chaque ligne est l'une de celles-ci :

| Ligne | Sens |
| --- | --- |
| `# texte` | Un commentaire. Un `#` ouvre aussi un commentaire en milieu de ligne, quand il commence un mot |
| `format 1` | La version de cette notation. À écrire en premier |
| `title Quelques mots` | Le titre du morceau |
| `tempo 96` | Battements par minute, pour toute section qui ne donne pas le sien |
| `level 1.2` | Le niveau du morceau dans son ensemble, de 0,25 à 4 ; 1 le laisse tel qu'il est écrit. Pour des morceaux entendus l'un après l'autre, afin qu'un morceau calme ne se perde pas à côté d'un morceau fort. Il agit avant le limiteur, qui garde sous le plafond un morceau qu'on a monté |
| `clip 4` | Le nombre de décibels d'une crête qui sont écrêtés au lieu de faire baisser tout le mixage, de 0 à 9 ; 0, la valeur par défaut, n'écrête rien. Pour un morceau avec batterie qu'on a monté : sans cela le limiteur baisse tout à chaque coup de batterie et relâche en une demi-seconde, et on entend la musique plonger sur chaque temps. Une crête écrêtée pendant les quelques millisecondes qu'elle dure ne s'entend pas comme une distorsion ; 3 ou 4 suffisent à la plupart des morceaux, et au-delà de 6 la batterie elle-même commence à sonner écrasée. Un morceau qui l'utilise est aussi fort à ses crêtes qu'un morceau qui s'en passe |
| `wind-profile breeze` | Une couleur de vent pour un morceau avec sections : `classic` (par défaut), `breeze`, `gusts` ou `whistle`. Une seule ligne dans l’en-tête, avant tout bloc |
| `air 0.3` | La part du lit d'air posé sous le morceau, de 0, aucun, à 1, la valeur par défaut. L'air est un bruit léger entre 400 Hz et 8 kHz, qui évite aux notes tenues de sonner trop propres. Sous des instruments doux et sombres, les échantillonnés surtout, rien d'autre n'occupe cette zone et on l'entend comme un souffle : le baisser |
| `rise 0` | Le nombre de secondes que le morceau met à monter du silence quand il commence, de 0 à 30 ; 4 est la valeur par défaut. Une musique qui s'installe veut la valeur par défaut. Un morceau dont la première note est frappée, un piano seul ou un tambour, veut `rise 0` : il commence alors d'emblée, et sa première note est aussi forte que la suivante. Cela ne concerne que le début du morceau : une section demandée par son nom arrive déjà d'emblée |
| `shimmer 0.5` | La part de la queue de la réverbération qui monte d'une octave et repasse par elle, de 0 à 1 ; 0, la valeur par défaut, n'en met pas. La queue s'éclaircit alors en mourant au lieu de s'assombrir : le halo au-dessus d'un accord lent. Ce qui est sous 250 Hz ne monte pas. Le réglage vaut pour tout le morceau, et sert mieux des notes rares et lentes : sur un passage chargé, c'est une brume |
| `walls 1` | La part des premiers échos de la salle, ceux des murs les plus proches du son, de 0 à 2 ; 0, la valeur par défaut, n'en met pas. La réverbération répond à un son un dixième de seconde après lui, sans rien avant : une longue queue derrière un instrument qui n'est nulle part. Les murs répondent entre les deux, et l'instrument s'entend alors posé dans la salle, quelques pas en arrière. Chaque son en reçoit selon sa part de `reverb`. Le réglage vaut pour tout le morceau |
| `room even` | La salle qu'est la réverbération : `deep`, la valeur par défaut, ou `even`. La salle habituelle rend une note tenue selon ce que sa hauteur y trouve, de 6 à 24 dB plus fort qu'elle n'a été envoyée, demi-ton par demi-ton : une seule longue note de nappe peut dépasser de loin le morceau tant qu'elle dure, et cette note change avec la graine. La salle égale rend toutes les notes tenues pareil, à 3 dB près, avec une queue aussi longue et, dans l'ensemble, aussi forte. Sa queue n'est pas faite de la même façon et commence aussitôt au lieu d'un dixième de seconde plus tard : c'est une autre salle, à choisir à l'oreille. Le réglage vaut pour tout le morceau |
| `dip 0` | Ce que le morceau garde du creux que le moteur taille dans le bas-médium du mixage, environ 5 dB autour de 450 Hz : de 0, rien, à 1, tout. Les synthétiseurs tenus s'y accumulent, et ce creux laisse la basse sonner profonde sous eux ; sans rien dire, un morceau l'a en entier, et un morceau avec un groupe pas du tout, son piano enregistré vivant là. Les instruments enregistrés, violoncelles, pupitre de cordes, y ont aussi leur corps : un morceau écrit pour eux peut en demander moins |
| `key a minor` | La tonalité, pour un morceau qui a des parties générées ou un groupe : voir [Les morceaux générés](#les-morceaux-générés) |
| `album fichier.txt` | Le fichier avec lequel ce morceau partage ses motifs et ses sons, à côté de lui : voir [Un album](#un-album) |
| `tuning just d` | La place des douze notes, et la note sur laquelle l'accord est bâti. Sans cette ligne, les pas égaux du clavier : voir [L'accord](#laccord) |
| `swing 0.2` | Le retard de chaque seconde double croche, en part de pas : voir [Un groove](#un-groove--le-style-lofi) |
| `late snare 0.12` | Le retard de toutes les notes d'une piste, en part de pas : un musicien qui traîne. Une ligne par piste : voir [Un groove](#un-groove--le-style-lofi) |
| `loose 0.05` | De combien une note peut tomber plus tard encore, au hasard, en part de pas : des mains, pas une machine. Pour toutes les pistes, ou pour celle qu'on nomme, comme dans `loose hat 0.1` |
| `uneven 0.15` | De quelle part de sa force écrite une note peut être frappée plus fort ou plus doucement, au hasard : une main, qui ne frappe jamais deux fois pareil. Pour toutes les pistes, ou pour celle qu'on nomme, comme dans `uneven hat 0.3` |
| `play a b*2 c|d` | L'ordre dans lequel les sections sont jouées. Sans cette ligne, chacune est jouée une fois, dans l'ordre d'écriture |
| `loop nom` | La section où revenir après la dernière. Sans cette ligne, le morceau revient à sa première section |
| `repeat no` | Le morceau finit après sa dernière section, et ce qui sonne s'éteint : voir [Un long morceau](#un-long-morceau). `repeat yes` est ce que fait un morceau si on ne lui dit rien |
| `[nom]` | Ouvre une section |
| `[sound machine]` | Ouvre les réglages d'une machine |
| `[motif nom]` | Ouvre un motif, une figure nommée pour être rejouée : voir [Les motifs](#les-motifs) |
| `[backing nom]` | Ouvre un accompagnement, une section écrite pour être reprise et jamais jouée : voir [Reprendre une autre section](#reprendre-une-autre-section) |
| `[part nom]`, `[drone]` | Ouvrent une partie générée, et le bourdon : voir [Les morceaux générés](#les-morceaux-générés) |
| `[lofi]`, `[lofi chords]`, … | Ouvrent un bloc des règles d'un groove : voir [Un groove](#un-groove--le-style-lofi) |
| `clé valeur` | Un réglage de la section ou du son qui vient d'être ouvert |
| `piste: …` | Une piste de la section qui vient d'être ouverte |
| `machine.réglage: a > b` | Une courbe : un réglage qui bouge pendant la section qui vient d'être ouverte |

Les lignes vides sont ignorées. Les mots-clés et les noms de pistes sont en
minuscules. `format`, `title`, `tempo`, `swing`, `late`, `loose`, `uneven`,
`key`, `tuning`, `play` et `loop` se placent avant la première section. Un
morceau a au moins une section, ou une partie, ou un groove.

Un fichier sans ligne `format` est lu comme du format 1. Un fichier qui nomme
un autre format est refusé : écrivez donc toujours cette ligne, c'est elle
qui permettra à un moteur futur de distinguer un ancien morceau d'un nouveau.

## Le temps

Le temps se compte en **pas**. Un pas est une double croche, une **mesure**
compte seize pas et un temps en compte quatre. La musique est à quatre
temps.

Une durée s'écrit après un deux-points : `a4:4` dure quatre pas, soit une
noire. Sans deux-points, une note dure un pas.

| Écrit | Dure |
| --- | --- |
| `a4` ou `a4:1` | Une double croche |
| `a4:2` | Une croche |
| `a4:4` | Une noire |
| `a4:8` | Une blanche |
| `a4:16` | Une mesure |
| `a4:32` | Deux mesures |

Un silence s'écrit `-`, avec une durée comme une note : `-:4` est un soupir.

**Plus court qu'un pas, et trois par temps.** Une durée peut être une part
de pas, écrite comme une fraction : `a4:1/2` dure un demi-pas, soit une
triple croche, et `a4:4/3` le tiers de quatre pas, si bien que trois
d'entre elles remplissent un temps : un triolet. Un pas se coupe en 2, 3,
4, 6 ou 12.

| Écrit | Dure |
| --- | --- |
| `a4:1/2` | Une triple croche : deux par pas |
| `a4:1/4` | Une quadruple croche |
| `a4:3/2` | Une double croche pointée |
| `a4:4/3` | Une croche de triolet : trois par temps |
| `a4:2/3` | Une double croche de triolet : six par temps |
| `a4:8/3` | Une noire de triolet : trois par demi-mesure |

```text
sequence2: a2:1/2 a2:1/2 a2:1/2 a2:1/2 a2:2! a2:12 | a2:4/3 a2:4/3 a2:4/3 a2:12 |
```

Un silence peut être une part de pas lui aussi, `-:1/2`, et une mesure doit
toujours faire seize pas. Le pas reste ce qu'il est, une double croche :
un `echo`, un `swing`, une grille de batterie et tout ce qui se compte en
pas ne changent pas parce qu'une ligne écrit plus court. Une suite de notes
courtes sur une même hauteur, un roulement, s'écrit une fois comme motif et
se joue `faster` : voir [Les motifs](#les-motifs).

La barre de mesure `|` est facultative et elle est vérifiée : tout ce qui est
écrit avant elle sur la piste doit remplir des mesures entières, sinon le
morceau est refusé. Utilisez-la : elle attrape la plupart des erreurs de
compte.

## Les notes

Les notes s'écrivent à l'anglaise : une lettre de `a` à `g`, un `#` (dièse)
ou un `b` (bémol) facultatif, et un numéro d'octave. `c4` est le do du milieu
du clavier et `a4` le la à 440 Hz. Majuscules et minuscules sont acceptées.

| Lettre | `c` | `d` | `e` | `f` | `g` | `a` | `b` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Note | do | ré | mi | fa | sol | la | si |

| Écrit | Note |
| --- | --- |
| `c4` | Le do du milieu |
| `f#3` | Le fa dièse en dessous |
| `bb3` | Le si bémol en dessous |
| `b3` | Le si bécarre en dessous |
| `a1` | Un la grave de basse, 55 Hz |

Une note peut porter des marques :

| Marque | Où | Sens |
| --- | --- | --- |
| `!` | Après la note et sa durée : `a4:4!` | Accentuée |
| `?` | Après la note et sa durée : `a4:4?` | Douce |
| `~` | Avant la note : `~a4:4` | La hauteur glisse vers cette note depuis la précédente |

Il y a trois forces en tout : douce, normale, accentuée. Un glissé et une
force se combinent : `~a4:4!`.

Un glissé dure `glide` secondes, un réglage du son (voir
[Les sons](#les-sons)). Il lui faut une note de départ : après un silence, ou
sur la première note d'une ligne, `~` reste sans effet. Utilisez-le avec
parcimonie, comme le ferait un instrumentiste : sur un saut, ou vers la note
où une phrase se pose. `~` ne se place ni devant un silence ni devant un
accord.

### L'accord

Un clavier découpe l'octave en douze pas égaux. Aucun de ses intervalles,
sauf l'octave, n'est un rapport simple, si bien que tout accord bat un
peu : sa tierce majeure est plus large de quatorze cents que le 5 pour 4
sur lequel deux voix se posent d'oreille. Une ligne `tuning` place les
douze notes sur des rapports. Les accords proches de la note sur laquelle
l'accord est bâti se tiennent alors immobiles, et ceux qui en sont loin le
paient : une quinte peut y être assez étroite pour sonner aigre. Cela
s'entend surtout dans une musique lente et tenue, sous un son immobile, et
très peu sous un `detune` large, qui le cache.

```piece
format 1
tempo 60
tuning just d

[only]
bars 4
pad: [d3 a3 d4 f#4]:64
```

| Écrit | Les douze notes | Ce que cela donne |
| --- | --- | --- |
| `equal` | les pas égaux du clavier : le défaut | tous les accords pareils, dans toutes les tonalités |
| `just` | des tierces de 5 pour 4 et des quintes de 3 pour 2 | des accords au repos sur les premier, quatrième et cinquième degrés, en majeur comme en mineur ; les quintes au-dessus du deuxième degré et de la septième mineure sont étroites d'un cinquième de demi-ton |
| `pythagorean` | des quintes de 3 pour 2 et rien d'autre | des quintes et des quartes à vide au repos partout sauf une ; des tierces plus larges et plus dures que celles du clavier |
| `septimal` | `just`, avec une tierce mineure de 7 pour 6 et une septième mineure de 7 pour 4 | un accord mineur septième qui est une seule série harmonique : les deux notes un tiers de demi-ton plus bas, étranges et immobiles |

La note qui suit le nom est celle sur laquelle l'accord est bâti, sans
octave. On peut l'omettre dans un morceau qui a une ligne `key` : c'est
alors sa tonique. Cette note reste où le clavier la met, si bien qu'un
morceau est à la même hauteur avec un accord que sans : seules les notes
autour d'elle bougent.

Les synthétiseurs, les cordes, la nappe, les instruments frappés, les
parties générées et le bourdon, le piano et la basse du groupe le suivent
tous. Un instrument échantillonné, non : une banque joue ses notes là où
elle les a enregistrées, et ce qui le remplace sans banque reste aussi sur
le clavier, pour qu'un morceau ait le même accord avec une banque et sans.
Le `piano` non plus : ses cordes sont là où elles ont été mesurées. Un
accord enregistré dans un fichier qui joue est pris par la note suivante
des machines et du groupe ; les boucles gardent celui dans lequel elles ont
été tirées jusqu'à ce que le morceau soit relancé.

## Les sections

Un morceau est une suite de sections, jouées dans l'ordre où elles sont
écrites. Après la dernière, il revient à la section nommée par `loop` et ne
s'arrête donc jamais, sauf s'il dit `repeat no`. Les sections placées avant ce point de retour ne
s'entendent qu'une fois : elles servent d'introduction.

```piece
format 1
title Two sections
tempo 96
loop main

[sound lead]
glide 0.1
vibrato 0.008

[intro]
bars 4
wind 0.9
strings: [e3 b3 e4 g4]:64

[main]
bars 4
wind 0.2
strings: [e3 b3 e4 g4]:32 [c3 g3 c4 e4]:32
lead: b4:8 e5:4 d5:4 | b4:12 -:4 | c5:8 e5:4! ~g5:4 | e5:16? |
```

Le nom d'une section est libre, sans crochets, et unique. Il ne peut pas
commencer par le mot `sound`, `motif`, `part` ou `lofi`, ni être `drone`. Ses réglages sont :

| Réglage | Sens | Bornes | S'il manque |
| --- | --- | --- | --- |
| `bars 8` | La longueur de la section. Obligatoire | 1 à 4096 | refus |
| `minutes 9` | La longueur de la section en minutes, à la place de `bars` : elle est arrondie à un nombre entier de mesures au tempo de la section, qui doit alors rester fixe. Voir [Un long morceau](#un-long-morceau) | 0,05 à 600, et 4096 mesures au plus | son `bars` |
| `tempo 110` | Battements par minute pour cette section | 20 à 300 | le `tempo` du morceau, ou 100 |
| `tempo: 104 > 80` | Le tempo bouge pendant la section, en ralentissant ou en pressant : voir [Un tempo qui bouge](#un-tempo-qui-bouge) | 20 à 300 | le tempo reste fixe |
| `wind 0.6` | Niveau du vent. `wind: 0.9 > 0.2` le fait bouger : voir [Les courbes](#les-courbes) | 0 à 1 | 0 |
| `echo 3` | Durée de l'écho à bande, en pas | 0,25 à 16 | 3 |
| `higher 2` | La section sonne autant de demi-tons au-dessus de là où elle est écrite, et avec `lower 7` autant en dessous : voir [Une autre tonalité pour un passage](#une-autre-tonalité-pour-un-passage) | 1 à 24 | là où elle est écrite |
| `key a minor` | La tonalité de ce que le moteur invente ici, les boucles, le bourdon et le groupe : voir [Un long morceau](#un-long-morceau). La note seule, `key a`, tient la tonique et laisse le mode dériver. La ligne vient avant les pistes de la section | une note et une gamme, ou une note | la tonalité du morceau |
| `atmosphere cave` | L'humeur dans laquelle on entre dans la section : `neutral`, `noir`, `thriller`, `scifi`, `forest`, `cave`, `fireside`, `tavern` ou `action` | | comme elle était |
| `intensity 0.7` | À quel point elle penche vers le sombre, réglé à l'entrée dans la section. `intensity: 0.3 > 0.8` la fait bouger | 0 à 1 | comme elle était |
| `density 0.4` | À quel point elle est pleine, réglé à l'entrée dans la section. `density: 0.2 > 0.7` la fait bouger | 0 à 1 | comme elle était |

`tavern` mêle un feu bas à un air filtré et mouvant, sans voix enregistrées.
`action` assombrit les modes et étoffe le fond. Le rythme propre à Action
ne s'ajoute qu'à l'ambient généré. Les styles `folk` et `pulse` se
choisissent sans partition, via `Style` en Rust, `--style` dans les outils
ou `style` dans une liste de lecture. Ils ne sont pas de nouveaux blocs de
partition et ne changent pas le format 1.

L’en-tête choisit la couleur, pas le niveau. `classic`, ou l’absence de
ligne `wind-profile`, garde exactement le vent balayé d’origine. `breeze`
est large, clair et stable ; `gusts` est plus grave, avec des poussées et
des accalmies irrégulières ; `whistle` est une résonance étroite qui dérive
dans le bruit, pas une note accordée. Le lit d’air et les ambiances de
lieu sont distincts et ne changent pas.

Un profil ne peut être répété, écrit dans un bloc ni utilisé dans un
morceau sans sections. Les niveaux et les courbes des sections règlent
toujours le même vent, avec son solo, sa coupure, son placement et sa
réverbération. Enregistrer un profil modifié dans un lecteur qui recharge
déjà le morceau fait passer au nouveau timbre en un quart de seconde,
sans reprendre le morceau au début. Les points de courbe ne relancent pas
cette transition.

Trois passages identiques dans `sketches/wind-breeze.txt`,
`wind-gusts.txt` et `wind-whistle.txt` ne diffèrent que par leur profil.
Les comparer dans le mixage, puis ajouter `--solo wind` pour le vent seul :

```bash
cargo run -p traceline-score --release --features playback \
    --example play -- \
    --piece target/ambient/score-pack/sketches/wind-breeze.txt
```

Au début d'une section, le vent monte ou descend vers son nouveau niveau en
cinq secondes environ. Un écho de 3 pas, soit une croche pointée, est le
réglage classique ; 6 est plus lent et plus ample.

Les nombres s'écrivent avec un point, pas une virgule : `wind 0.6`.

### Reprendre une autre section

Les sections d'un morceau ont souvent le même accompagnement : les mêmes
accords, la même basse, la même batterie, sous une mélodie qui change. Une
section le dit plutôt que de les réécrire.

`like` reprend une section entière, et ce que la section écrit ensuite
change ce qui a été repris :

```text
[dawn]
bars 8
strings: [a2 e3 a3]:64 [f2 c3 f3]:64
bass: a1:64 f1:64
kick: x... .... x... ....

[day]
like dawn
lead: a4:16 c5:16 e5:32 | f5:32 e5:32
bass: a1:32 a1:32 f1:32 f1:32
```

`[day]` a la longueur de dawn, ses cordes et sa grosse caisse ; sa basse est
la sienne, et elle ajoute un lead.

| Écrit | Ce que ça fait |
| --- | --- |
| `like dawn` | La section commence comme une copie de `dawn` : sa longueur, son tempo, son vent et son écho, ses pistes, ses courbes et les réglages de son arpégiateur. C'est la première ligne de la section |
| `like dawn without kick hat` | La même chose, sans les pistes nommées |
| une piste ou une courbe écrite après | Remplace celle qui a été reprise, en entier. On n'ajoute jamais à une piste reprise |
| `bass: as dawn` | Cette piste seule est la basse de `dawn`, avec ses versions `or:`. La ligne vient en premier pour cette piste ; les lignes suivantes ajoutent à la piste, comme d'habitude |

Une section ne reprend que ce qui est écrit **au-dessus** d'elle dans le
fichier. Une piste reprise doit encore tenir dans la section : une basse de
4 mesures reprise dans une section de 2 mesures est refusée, et dans une
section plus longue elle se répète.

Un motif joué `varied` est varié de nouveau là où il est repris : les deux
sections ne font pas les mêmes choix.

**Un accompagnement** (`backing`) est une section qui n'est jamais jouée,
écrite pour être reprise :

```text
[backing floor]
bars 8
strings: [a2 e3 a3]:64 [f2 c3 f3]:64
kick: x... .... x... ....
```

Il contient tout ce que contient une section, se reprend par `like floor`
ou `kick: as floor`, et ne peut pas être nommé dans une ligne `play`. Un
accompagnement et une section ne peuvent pas porter le même nom. Un
[album](#un-album) peut contenir des accompagnements : c'est ainsi que les
parties d'un album partagent leurs accords et leur batterie.

### Une autre tonalité pour un passage

Une section peut sonner plus haut ou plus bas qu'elle n'est écrite.
`higher 2` déplace tout ce qu'elle joue de deux demi-tons vers le haut, un
ton, et `lower 7` de sept vers le bas, une quinte. Avec `like`, un thème
est haussé la dernière fois qu'il revient en deux lignes :

```text
[last]
like theme
higher 2
```

Chaque hauteur de la section est déplacée : ses notes et ses motifs, ses
accords, sa basse, et les accords que lit son arpégiateur. La batterie ne
l'est pas, et le mode non plus : une section en ré mineur déplacée de deux
demi-tons vers le haut est en mi mineur. Le nombre compte des demi-tons,
de 1 à 24, et une section le dit une fois.

| Écrit | Où sonne la section |
| --- | --- |
| `higher 2` | Un ton au-dessus de là où elle est écrite |
| `lower 7` | Une quinte en dessous |
| `like dawn`, quand `dawn` dit `higher 2` | Là où sonne `dawn` : une section reprise par `like` vient avec son déplacement |
| `like dawn` puis `higher 3` | Trois demi-tons au-dessus de là où sonne `dawn`, cinq au-dessus de là où elle est écrite |
| `like dawn` puis `lower 2` | Là où `dawn` est écrite |
| `bass: as dawn` | Comme `dawn` écrit sa basse : une piste reprise seule n'est pas déplacée avec la section d'où elle vient, et la section qui la reprend dit où elle sonne |

La ligne se place n'importe où dans sa section après `like` : ce qui est
écrit avant elle et ce qui est écrit après sont déplacés de la même façon.
Un accompagnement peut être déplacé, et toute section qui le reprend part
de là.

Une note déplacée hors de l'étendue c0 à c9 est refusée. L'est aussi une
section déplacée qui laisserait derrière elle ce que le moteur invente en
jouant, qui reste dans la tonalité du morceau : avec des
[parties](#des-boucles-à-côté-de-sections-écrites), un bourdon ou un
[groupe](#un-groupe-sous-des-sections-écrites), la section dit
`parts none`, `drone 0` ou `band none`. Un `tuning` reste construit sur la
note qu'il nomme.

## Les pistes

Une piste est un nom, un deux-points, puis ce qu'elle joue. Treize pistes
sont jouées telles qu'elles sont écrites :

| Piste | Joue | S'écrit en |
| --- | --- | --- |
| `strings` | Des accords, à l'ensemble de cordes | Accords |
| `pad` | Des accords, sur un synthétiseur à lui | Accords, ou notes |
| `sequence` | Un synthétiseur pincé, avec écho | Notes |
| `bass` | Un synthétiseur de basse | Notes |
| `lead` | Un synthétiseur chantant, avec écho | Notes |
| `sequence2` | Une seconde séquence, en face de la première | Notes |
| `lead2` | Un second soliste, en face du premier | Notes |
| `kick` | La grosse caisse de la boîte à rythmes | Grille |
| `snare` | Sa caisse claire | Grille |
| `hat` | Son charleston | Grille |
| `clap` | Son clap | Grille |
| `open` | Son charleston frappé ouvert, jusqu'à ce que `hat` le referme | Grille |
| `crash` | Sa cymbale | Grille |

Un morceau peut déclarer d'autres lignes de notes, chacune sous un nom à
elle : voir [Des lignes propres au morceau](#des-lignes-propres-au-morceau).

Deux autres servent à [l'arpégiateur](#larpégiateur), qui en tire ses
notes : `arp`, son motif, et `chords`, une harmonie qu'il lit.
Et une ne porte aucune note : `pedal`, la pédale de ce qui en a une, écrite
en tenues : voir [La pédale](#la-pédale).

Trois règles valent pour toutes les pistes :

- **Une piste courte se répète.** Une piste plus courte que sa section
  reprend à son début jusqu'à la fin de la section. Une séquence d'une mesure
  s'écrit une seule fois. Si elle ne tombe pas juste, sa dernière reprise est
  coupée.
- **Une piste trop longue est refusée.** Une piste ne peut pas dépasser sa
  section.
- **Une piste peut tenir sur plusieurs lignes.** Réécrire `lead:` dans la
  même section prolonge la même piste ; cela n'en ouvre pas une seconde.

### Notes : `sequence`, `bass`, `lead`

Des notes et des silences, à la suite. Chacune de ces machines joue une note
à la fois. Une ligne à qui l'on donne un instrument peut aussi écrire des
accords : voir [Des accords sur une ligne](#des-accords-sur-une-ligne).

`sequence2` et `lead2` sont une seconde séquence et un second soliste,
écrits de la même façon, avec motifs et glissés comme les premiers. Ils
servent à deux lignes d'une même sorte : une figure répartie entre deux
séquences, un soliste qui répond à un autre, une ligne à la tierce sous la
mélodie.

```text
lead:  a4:8 c5:8 | -:16 |
lead2: -:16 | e5:8 c5:8 |
```

Chaque second se tient en face de son premier, le second soliste à gauche
et la seconde séquence à droite, pour que l'oreille distingue les deux
lignes. C'est un synthétiseur à part entière : ses notes ne coupent pas
celles du premier.

```text
sequence: d4:2! a4:2 d5:2 a4:2 f4:2 a4:2 d5:2 a4:2
lead: a4:6 d5:2 f5:4 e5:4 | ~d5:12 -:4 |
```

### Des lignes propres au morceau

Les pistes ci-dessus sont une distribution fixe : deux séquences, deux
solistes, une basse. Un morceau qui a besoin d'une autre ligne la déclare,
sous le nom qu'il choisit, dans un bloc à elle avant ses sections. C'est
alors une piste de plus, écrite en notes :

```piece
format 1
tempo 100
key a minor

[line low]
like bass

[line weave]
like sequence
pan -0.6
cutoff 1400

[line hook]
pan 0.5
echo 0.6

[only]
bars 2
low: a1:8 a1:8 | f1:8 g1:8 |
weave: a3:2 c4:2 e4:2 a4:2 a3:2 c4:2 e4:2 a4:2 |
weave: f3:2 a3:2 c4:2 f4:2 g3:2 b3:2 d4:2 g4:2 |
hook: e5:6 d5:2 c5:8 | a4:8 b4:8 |
```

Trois synthétiseurs, dont aucun n'est l'un des cinq, chacun à sa place.

- **Son nom** est un mot de lettres sans accents, de chiffres et de
  tirets, 24 au plus, qui ne commence pas par un chiffre et n'est pas
  déjà une piste, une machine ou un son du moteur. Un morceau en déclare
  jusqu'à huit, et une section peut les écrire toutes à côté des treize
  pistes de la distribution.
- **`like`** dit comme quel synthétiseur la ligne est faite : `sequence`,
  `bass`, `lead` ou `pad`, un soliste si rien n'est dit. Il vient en
  premier dans le bloc. La ligne part des réglages habituels de cette
  machine, et non de ce que le morceau en fait dans un bloc
  `[sound …]`, elle a sa longueur de note, et elle est aussi forte
  qu'elle avec les mêmes notes. Une ligne `like pad` est une seconde
  nappe : ses accords enflent et meurent lentement, elle cède sous la
  grosse caisse sauf mention contraire, et elle a le `grind` de la
  nappe, qui sature son accord comme un seul son. Elle se tient à un
  seul endroit, celui que dit son `pan`, là où la nappe répartit ses
  notes sur les deux côtés. Pour une seconde machine à cordes, donner à
  une ligne `instrument ensemble`.
- **Le reste du bloc** est ce que prend le
  [bloc `[sound …]`](#les-sons) d'un synthétiseur : le filtre, l'onde,
  les enveloppes, l'oscillateur lent, `drive`, `crush`, `downsample`, le
  chorus, un `cloud`, `level`, `echo`, `reverb`, `still`. Son `pan` est
  le milieu, `0`, tant que le bloc ne dit pas où elle se tient. Un
  `instrument` donne la ligne à un instrument, comme à
  [l'une des cinq](#un-instrument-à-la-place-du-synthétiseur) : elle est
  alors hors de l'écho, et se tient là où l'instrument la met tant que
  le bloc ne dit pas de `pan`, qui la déplace d'un côté : ce que ses
  deux côtés ont en commun y va, et ce qui les distingue se resserre en
  chemin. Deux lignes sur un même instrument, une de chaque côté, sont
  une partie jouée deux fois, comme une guitare rythmique.
- **Sa place dans le mixage** se règle comme celle d'une machine : `eq`
  et `eq_gain` sont son égaliseur, et `pump` est la part qu'elle prend
  de ce que demande le `pump` de `[sound drums]`. Une ligne `like bass`
  le prend entier sauf mention contraire, comme la basse et la nappe, et
  les deux autres n'en prennent rien. Les deux valent aussi quand un instrument
  joue la ligne. Un `delay` lui donne un écho à son propre temps,
  compté en pas comme celui d'une machine, entendu avec les autres
  échos et fermé avec eux.
- **Une courbe** déplace n'importe lequel, écrite avec le nom de la
  ligne : `hook.cutoff: 400 > 1600`. Et la ligne s'écoute seule ou se
  laisse de côté sous ce nom : `solo hook`.
- **Elle a quelques notes à elle**, là où une machine en a une. Une
  note sonne encore pendant sa retombée sous la suivante, et la ligne
  peut écrire un [accord](#des-accords-sur-une-ligne) de quatre notes au
  plus ; une cinquième prend la place de la première. Une ligne
  `like pad` en a huit, pour qu'un accord de six garde une note chacune
  pendant que l'accord d'avant s'éteint.
- **Un glissé**, `~`, porte la note d'avant jusqu'à la suivante, dans
  les secondes que dit son `glide` : cette note-là voyage, comme celle
  d'une machine, et les autres que la ligne laisse sonner restent
  telles quelles. Une ligne `like lead` glisse sauf mention contraire ;
  les deux autres frappent la note tant qu'on ne leur donne pas de
  `glide`.
- **Au casque**, une ligne sur un synthétiseur à elle a une place autour
  de l'auditeur, comme une machine : là où son `pan` la met, le milieu
  droit devant et `1` à hauteur de l'oreille droite, et une courbe sur
  son `pan` la fait tourner. Elle y est aussi forte qu'entre les deux
  côtés. Une ligne `like pad` s'entend elle aussi de ce seul endroit, là
  où la nappe est large, et le nuage d'une ligne reste entre les deux
  côtés. Une ligne à qui l'on donne un instrument n'est pas placée,
  comme [l'une des cinq](#un-instrument-à-la-place-du-synthétiseur) ne
  l'est pas.
- **Une voix enregistrée**, que nomme `spoken recording`, est une voix
  [à travers laquelle](#une-ligne-à-travers-une-voix-enregistrée) la
  ligne s'entend comme l'une des cinq, pour la part que dit son
  `vocoder`, avec ses `bands`, son `follow` et ses `consonants`. Une
  ligne `like pad` dit alors ses accords, ce qu'aucune machine ne peut.
  Une ligne à qui l'on donne un instrument ne s'entend pas à travers
  une voix.

Ce qu'une telle ligne n'a pas encore : un `turn` ne reçoit pas les pas,
et son oscillateur lent garde son `rate` ; et `late`, `loose` et
`uneven` ne peuvent pas la nommer.

### Accords : `strings`

Un accord s'écrit avec ses notes entre crochets, puis sa durée. Un accord
contient six notes au plus.

```text
strings: [d3 a3 d4 f4]:32 [bb2 f3 bb3 d4]:32
```

Un silence `-` fait taire les cordes. Sans silence, chaque accord est tenu
jusqu'au début du suivant.

### Accords sur un synthétiseur : `pad`

La nappe s'écrit comme les cordes, en accords de six notes au plus, et
accepte aussi une note seule :

```text
pad: [a2 e3 a3 c4 e4]:32 [f2 c3 f3 a3 c4]:24 a4:8
```

Ce ne sont pas les cordes avec un autre son. Les cordes sont une machine à
une seule couleur, un ensemble de cordes. La nappe est un synthétiseur
comme le soliste, réglé dans un bloc `[sound pad]` avec tous les réglages
du soliste, et chaque note d'un accord est un synthétiseur entier : ses
oscillateurs, son filtre. Un accord de quatre notes sur une nappe à trois
oscillateurs, ce sont douze dents de scie qui ne sont jamais tout à fait
d'accord, et c'est cela, une nappe.

Trois choses la distinguent des cordes :

- Un accord sonne pendant sa durée écrite, puis il est relâché. Avec un
  `release` long il s'éteint sous l'accord suivant, et un instant on entend
  les deux. Un silence est un silence : il ne coupe rien.
- Une note commune à deux accords est rejouée là où elle est, sans être
  doublée.
- La piste peut avoir plusieurs versions, avec `or:`.

La nappe fait entendre jusqu'à douze notes à la fois, celles qui
s'éteignent comprises.

### Grilles : `kick`, `snare`, `hat`

Six pistes sont des grilles : ces trois-là, et `clap`, `open` et `crash`,
qui viennent [après elles](#trois-tambours-de-plus--clap-open-crash). Un
caractère par pas :

| Caractère | Sens |
| --- | --- |
| `x` | Un coup |
| `X` | Un coup accentué |
| `o` | Un coup doux |
| `.` ou `-` | Rien |

Les espaces et les `|` sont ignorés dans une grille : groupez les pas comme
vous voulez. Les barres de mesure ne sont **pas** vérifiées dans une grille :
comptez seize caractères par mesure.

```piece
format 1
title Pulse
tempo 110

[groove]
bars 4
echo 3
strings: [a2 e3 a3 c4]:32 [f2 c3 f3 a3]:32
sequence: a3 e4 a4 e4 c4 e4 a4 e4
bass: a1:8 a1:4 e2:4 | a1:8 a1:4 a2:4 | f1:8 f1:4 c2:4 | f1:8 f1:4 f2:4 |
kick:  x... .... x... ....
snare: .... x... .... x...
hat:   x.x. x.x. x.x. x.X.
```

**Un roulement, et trois par temps.** Un groupe de caractères entre
accolades prend la place de quatre d'entre eux, un temps, et ses coups se
partagent ce temps, quel que soit leur nombre. Trois font trois par temps ;
huit, un temps de coups d'un demi-pas. Un `.` dans un groupe est une place
laissée muette : un roulement qui termine un temps s'écrit donc avec les
premières places du temps vides :

```piece
format 1
title Fill
tempo 100

[turn]
bars 1
hat:   {xxx}{xxx}{xxx}{xxx}
snare: .... X... .... {x...xxxx}
kick:  x... ..x. x... ....
```

Ce charleston joue trois par temps d'un bout à l'autre de la mesure, et la
caisse claire la termine par un coup et quatre autres, deux fois plus
rapides que la grille. Un groupe tient 2, 3, 4, 6, 8, 12, 16, 24 ou 48
places : ce en quoi un temps se divise, un pas se coupant en 2, 3, 4, 6 ou
12. `X` et `o` y veulent dire ce qu'ils veulent dire en dehors. Un groupe
s'ouvre et se ferme sur une même ligne, et aucune barre de mesure ne
s'écrit dedans. Là où une piste traîne, avec `late` ou `loose`, un coup
plus court qu'un pas n'est jamais aussi en retard qu'il est long : le
suivant prendrait sa place.

**Un roulement qui monte, ou qui descend.** Un `<` dans un groupe fait
monter les coups qui le suivent, régulièrement, d'un coup doux à un coup
accentué ; un `>` les fait descendre, d'un coup accentué à un coup doux.
Un roulement qui mène à un temps fort monte vers lui ; un roulement qui
suit un accent s'en éloigne en retombant, comme rebondit une baguette ; un
roulement écrit sans l'un ni l'autre est égal, comme le joue une machine.

```piece
format 1
title Swell
tempo 100

[turn]
bars 1
hat:   {>xxxxxx} x.x. x.x. x.x.
snare: .... X... .... {X...<xxxx}
kick:  x... ..x. x... ....
```

Ce charleston ouvre la mesure sur six coups qui s'éteignent. La caisse
claire est frappée sur son dernier temps comme elle est écrite, et les
quatre coups après le signe montent vers la mesure suivante. À partir du
signe, un coup prend sa force de sa place dans le roulement, quoi qu'on
ait écrit : `x`, `X` et `o` y sont tous un coup, et un `.` reste muet, et
n'est pas compté. Un groupe a un signe au plus, suivi de deux coups ou
davantage. Sur la boîte à rythmes un coup plus fort est plus fort et rien
d'autre ; sur la batterie enregistrée c'est un autre enregistrement, plus
clair aussi.

### Trois tambours de plus : `clap`, `open`, `crash`

Ils s'écrivent comme les trois autres, en grilles, avec leurs groupes.

- `clap`, ce sont des mains qui ne tombent pas ensemble : quelques
  éclats à un centième de seconde d'écart, puis une seule queue. Il
  double une caisse claire, ou prend sa place.
- `open` est le charleston frappé ouvert. Il sonne jusqu'à ce que `hat`
  soit frappé, ce qui le referme aussitôt : un charleston est ouvert ou
  fermé, pas les deux. Écrivez l'ouvert sur un demi-temps et le fermé
  juste après, et la mesure respire.
- `crash` est une cymbale, frappée une fois et laissée à sonner des
  secondes. Elle ouvre une section. Une cymbale qui doit sonner aussi
  longtemps qu'elle est écrite, jouer plus fin qu'un pas ou avoir sa
  propre salle est l'instrument `cymbal`, sur une ligne de notes : voir
  [Les morceaux générés](#les-morceaux-générés).

```piece
format 1
title Three more
tempo 100

[turn]
bars 2
kick:  x... ..x. x... .... x... ..x. x... ....
snare: .... x... .... x... .... x... .... x...
clap:  .... x... .... x... .... x... .... x...
hat:   x.x. x.x. x.x. x... x.x. x.x. x.x. x...
open:  .... .... .... ..x. .... .... .... ..x.
crash: x... .... .... .... .... .... .... ....
```

Ces trois-là sont ceux d'une boîte à rythmes. Chacune des trois boîtes a
les siens, longs et graves, coupés court, ou habituels ; la batterie
enregistrée et le tambour à main n'en ont pas, et un morceau qui leur
demande un clap reçoit celui de la boîte habituelle. Ils se placent,
traînent et se frappent inégalement comme les autres, avec `late`, `loose`
et `uneven`, et vont où va la batterie : dans son `drive`, son `crush`,
son écho et sa salle, à son niveau.

## L'arpégiateur

Un arpège est un accord joué note après note. Écrit en toutes notes, c'est
la même figure recopiée sous chaque accord du morceau. L'arpégiateur la tire
de deux lignes seulement, les accords et la figure, et calcule les notes :

```piece
format 1
title Arpeggio
tempo 96

[sound sequence]
cutoff 620
release 0.16

[only]
bars 8
echo 3
strings: [a2 e3 a3 c4]:32? [f2 c3 f3 a3]:32? [d3 a3 d4 f4]:32? [e3 b3 e4 g#4]:32?
arp: 1! 3 4 5 6 4 5 3 1 3 5 6 7 6 5 3
arp.octave 1
arp.vary 0.15
```

Ici, tout l'arpège tient dans la ligne `arp`. Il joue sur le même
synthétiseur que la piste `sequence` : une section a l'un ou l'autre, pas les
deux.

**Le motif.** La ligne `arp` s'écrit comme une ligne de notes, avec des
nombres à la place des noms de notes. Un nombre est un *rang* dans l'accord :
1 est sa note la plus grave, 2 la suivante en montant, et ainsi de suite.
Au-delà du haut de l'accord, les rangs continuent à l'octave suivante : sur
un accord de trois notes différentes, 4 est la note la plus grave une octave
plus haut, et 7 la même deux octaves plus haut. Tout le reste est comme pour
les notes : `:2` pour une durée, `-` pour un silence, `!` et `?` pour la
force, `~` pour un glissé, `|` pour une barre de mesure vérifiée. Un motif
plus court que sa section se répète.

Les notes doublées dans un accord comptent une fois, et l'accord est pris en
position serrée à partir de sa note la plus grave. Sur `[a2 e3 a3 c4]`, les
rangs sont la2, do3, mi3, puis la3, do4, mi4, et ainsi de suite.

**Les accords.** L'arpégiateur lit les accords de la piste `strings` : il
joue l'accord que tiennent les cordes à cet instant. Pour lui donner des
accords que les cordes ne jouent pas, ou l'utiliser dans une section sans
cordes, écrivez-les sur une piste `chords`. Elle s'écrit comme `strings`, ne
produit aucun son par elle-même, et passe avant les cordes pour
l'arpégiateur. Pendant un silence des accords, l'arpégiateur se tait aussi.

**Ses réglages** s'écrivent dans la section :

| Réglage | Sens | Bornes | S'il manque |
| --- | --- | --- | --- |
| `arp.octave 1` | De combien d'octaves l'arpégiateur joue au-dessus de ses accords. Négatif, c'est en dessous | -3 à 4 | 0 |
| `arp.turn 0.3` | La chance, à chaque retour du motif, qu'il soit retourné : joué tête en bas, ou un rang plus haut ou plus bas | 0 à 1 | 0 |
| `arp.fill 0.5` | La part du motif qui sonne ; `arp.fill: 0.2 > 1` la fait voyager au long de la section | 0 à 1 | 1 |
| `arp.vary 0.15` | La chance, pour chaque note, de tomber un rang au-dessus ou en dessous de celui qui est écrit | 0 à 1 | 0 |

Les accords de cordes sont en général écrits dans le grave : `arp.octave 1`
est donc le réglage courant.

Avec `arp.vary` au-dessus de 0, l'arpège ne revient plus deux fois de la même
façon, ce qui permet à un morceau court de jouer longtemps sans se répéter.
Deux choses ne varient jamais, parce que c'est à elles que l'oreille se
raccroche : la première note du motif, et toute note marquée d'un `!`. Une
note variée reste toujours une note de l'accord. Les notes qui varient sont
décidées par la graine avec laquelle le morceau est joué : la même graine
joue donc les mêmes variations. Entre 0.1 et 0.2, la figure reste
reconnaissable ; bien au-delà de 0.4, elle se dissout.

`arp.turn` change la figure entière au lieu d'une note. À chaque retour du
motif, il peut être joué tête en bas, de sorte que ce qui montait descend,
ou avec chaque note un rang plus haut ou plus bas, ce qui le déplace le
long de l'accord. La première note et les accents restent où ils sont
écrits, et une section s'ouvre toujours sur le motif tel qu'il est écrit.

`arp.fill` dit quelle part du motif sonne. À 1 il est entier. En dessous,
les notes les plus faibles sont laissées de côté d'abord : celles entre
deux demi-temps, puis celles entre deux temps, puis celles sur un temps ;
la première note et les accents jouent toujours. L'ordre est fixe : un
motif qui se remplit pousse depuis son ossature et ne clignote jamais.
Écrit en courbe, `arp.fill: 0.2 > 1`, il voyage au long de la section :
quelques notes d'abord, puis la figure entière, ou l'inverse pour
s'éclaircir sous une mélodie.

Le son de l'arpégiateur est le bloc `[sound sequence]`, et une courbe comme
`sequence.cutoff: 300 > 900` le fait bouger comme elle le ferait pour une
séquence écrite.

## Un morceau qui ne se répète pas

Un morceau joue indéfiniment, mais écrit une seule fois il revient identique
à chaque tour. Deux choses lui permettent de changer d'un passage à l'autre :
l'ordre de ses sections, et plusieurs versions d'une piste. Avec le
`arp.vary` de l'arpégiateur, c'est ce qui fait durer vingt minutes quelques
lignes de texte.

```piece
format 1
title Never twice
tempo 100
play intro main*2 main|rest
loop main

[intro]
bars 2
strings: [d3 a3 d4 f4]:32

[main]
bars 4
strings: [d3 a3 d4 f4]:32 [bb2 f3 bb3 d4]:32
lead: a4:8 d5:8 | f5:12 -:4 |
or: d5:8 f5:8 | a5:12 -:4 |
or: -:16
kick: x... .... x... ....
or:   x... .... x.x. ....

[rest]
bars 4
wind 0.5
strings: [g2 d3 g3 bb3]:32 [a2 e3 a3 c#4]:32
```

**L'ordre des sections.** La ligne `play` donne les sections dans l'ordre où
elles sont jouées, séparées par des espaces ou des virgules :

- `main*2` joue une section deux fois de suite, ou autant de fois que le dit
  le nombre, jusqu'à 64.
- `main|rest` est un choix : chaque fois que le morceau arrive à cet endroit,
  l'une des deux est jouée. Un choix peut en proposer plus de deux, et se
  répéter : `a|b|c*4`.
- `loop` nomme la section où le morceau revient après le dernier endroit de
  la ligne : le premier endroit qui peut la jouer.

Toute section doit figurer dans la ligne `play` : une section jamais jouée
est refusée, parce que c'est plus souvent une étourderie qu'un brouillon.
Sans ligne `play`, chaque section est jouée une fois dans l'ordre d'écriture,
comme avant.

**Les versions d'une piste.** Une ligne `or:` sous une piste en donne une
autre version. Chaque fois que la section commence, une version de chaque
piste est choisie et jouée pendant tout ce passage :

- Une piste peut avoir autant de versions qu'on veut, chacune écrite comme la
  piste elle-même. Elles n'ont pas à être de la même longueur.
- Une version faite d'un silence, `or: -:16`, laisse la piste se taire le
  temps d'un passage. C'est la façon la plus simple d'alléger une section de
  temps en temps.
- Pour continuer une version sur une deuxième ligne, réécrivez le nom de la
  piste : il prolonge la version en cours d'écriture.
- `sequence`, `bass`, `lead`, les six sons de batterie et `arp` peuvent
  avoir des versions. `strings` et `chords` en ont une seule : pour changer
  l'harmonie, écrivez une autre section et laissez la ligne `play` choisir.

**Ce qui décide.** Chaque choix est fait par la graine avec laquelle le
morceau est joué. La même graine fait les mêmes choix dans le même ordre :
une exécution peut donc se réentendre, et une autre graine en donne une
autre. Un morceau qui n'offre ni choix, ni version, ni `arp.vary` joue de la
même façon quelle que soit la graine.

Les choix sont équilibrés et indépendants : avec deux versions, chacune a une
chance sur deux à chaque fois, et la même peut très bien revenir deux fois de
suite.

## Les motifs

Un *motif* est une figure écrite une fois, nommée, et jouée partout où on la
veut : telle quelle, ou transformée. C'est ainsi qu'un morceau revient à une
idée sans la recopier, et que cette idée se réentend autrement : plus lente,
plus haute, renversée, ou réduite à ses deux premières notes.

```piece
format 1
title A theme and its echoes
tempo 100
key d minor

# The theme, written once.
[motif theme]
a4:6 d5:2 f5:4 e5:4 | ~d5:12 -:4 |

# A bar of the sequence, in degrees of the scale: 1 is the tonic.
[motif pulse]
1:2! 5:2 1':2 5:2 3:2 5:2 1':2 5:2 |

[statement]
bars 4
strings: [d3 a3 d4 f4]:32 [bb2 f3 bb3 d4]:32
sequence: pulse pulse pulse down 2 pulse down 2
lead: theme theme up 2

[echo]
bars 8
strings: [d3 a3 d4 f4]:32 [bb2 f3 bb3 d4]:32
sequence: theme faster theme faster down 2
lead: theme slower
lead: theme mirror up 7 slower
```

Un motif est un bloc `[motif NOM]` dont les lignes sont des notes, écrites
comme sur n'importe quelle piste de notes : durées, silences, `!` et `?`,
`~`, et barres de mesure, qui sont vérifiées. Son nom est un mot fait de
lettres ; il ne peut être ni une note comme `a4`, ni l'un des mots
ci-dessous. Un motif se nomme avant la première section qui le joue.

Sur une piste `sequence`, `bass` ou `lead`, le nom d'un motif tient lieu de
ses notes. Il prend sa place dans la ligne comme une note : d'autres notes,
et d'autres motifs, peuvent le précéder et le suivre. Les mots qui suivent
son nom changent la façon dont il est joué, dans l'ordre où ils sont écrits :

| Mots | Ce qu'ils font |
| --- | --- |
| `up 2`, `down 2` | le déplacent d'autant de degrés de la gamme : `up 7` est une octave. Pas en demi-tons : une tierce reste une tierce de la tonalité, majeure ou mineure selon elle |
| `mirror` | le renversent autour de sa première note : ce qui montait d'une quarte descend d'une quarte |
| `reversed` | le jouent à l'envers, la dernière note d'abord, avec les durées dans cet ordre. Les glissés sont abandonnés |
| `slower` | doublent chaque durée |
| `faster` | divisent chaque durée par deux : une double croche devient une triple croche, un demi-pas. Refusé seulement là où la moitié d'une note serait plus fine que ce en quoi un pas se coupe, soit 2, 3, 4, 6 ou 12 |
| `first 2`, `last 2` | n'en gardent que ce nombre de notes, depuis le début ou depuis la fin |
| `plain` | jouent chaque note à sa force normale : les `!` et les `?` avec lesquels il est écrit sont laissés de côté. Pour un motif marqué là où il est chanté tel quel, et joué ailleurs renversé, à l'envers ou par un autre son |
| `varied 0.3` | le jouent un peu différemment chaque fois que la section revient ; voir plus bas |
| `busy 0.8` | après `varied` : s'écarter en ajoutant des notes (vers 1) ou en en retirant (vers 0) |
| `in major` | le jouent dans une autre gamme, sur la tonique du morceau : ses degrés restent, les notes sont celles de cette gamme ; voir plus bas |

**Varié.** Un motif suivi de `varied` et d'un nombre n'est pas joué deux
fois de la même façon. Le nombre, de `0` à `1`, dit de combien il peut
s'éloigner : c'est à peu près la part de ses notes qui change, si bien que
`0.2` est un musicien qui connaît la ligne et y glisse une note, et `0.8`
presque une improvisation dessus. `0` le joue tel qu'il est écrit.

Ce qui change est ce qu'un musicien fait d'une ligne qu'il sait par cœur :

- **des ornements** : une note de passage entre deux notes éloignées, une
  appoggiature qui s'appuie sur une note depuis sa voisine, une note d'un
  temps ou plus frappée deux fois, une broderie vers la voisine et retour.
  Aucune note n'est jamais redite plus vite qu'un demi-temps : dans une
  ligne rapide, c'est un bégaiement et non un ornement ;
- **le rythme** : une note placée entre deux temps, en avance ou en retard
  d'un pas, deux notes liées en une, une note faible omise ;
- **la fin** : la dernière note, déplacée sur une autre note de l'accord
  qui sonne là, lu sur la piste `chords` ou `strings` de la section, avec
  une note brève avant elle ramenée à côté ;
- **l'octave** : à partir de `0.5`, de temps en temps toute la phrase à
  l'octave. Jamais une note seule, qui s'entend comme une ligne cassée en
  deux.

Certaines choses ne changent jamais : la première note, à laquelle on
reconnaît le motif ; sa longueur, au pas près ; la gamme, puisque toute
note ajoutée en est un degré, ce pour quoi le morceau doit nommer sa
tonalité ; et les notes écrites hors de la gamme, qui ont été choisies.
Une note écrite sur un temps est jouée sur ce temps : un ornement prend sa
durée à la note d'avant, et une phrase n'arrive jamais en avance ni en
retard sur sa dernière note. Un glissé reste entre les deux notes où il a été écrit, si bien qu'une fin
atteinte par un glissé est gardée. Et une note n'est ajoutée à côté d'une
autre que si elles sont à un ton au plus : une gamme comme le mineur
harmonique a un pas plus large, qui sonne faux quand une ligne le
parcourt.

Une figure qui court, comme la pulsation qu'une séquence joue sous une
mélodie (des notes toutes plus courtes qu'un temps et sans silence,
qu'elles soient de même longueur ou suivent un dessin comme trois, trois,
deux), est tenue de plus près : aucune de ses notes ne bouge dans
le temps, aucune n'est frappée deux fois, et elle finit comme elle est
écrite. Elle s'habille de notes de passage, de silences et de liaisons.

`busy` et un nombre, après la quantité, disent dans quel sens le motif
s'écarte. `pulse varied 0.3 busy 0.9` ajoute surtout des notes, dont des
notes de l'accord glissées après une note de la figure ; `busy 0.1` en
retire surtout, par un silence ou une liaison ; à 1 rien n'est jamais
retiré, à 0 rien n'est jamais ajouté. Omis, il vaut 0.5 : l'un aussi
volontiers que l'autre. La quantité dit toujours combien de notes sont
touchées : un fond bavard, c'est un `busy` élevé avec une quantité à
l'avenant.

`varied` vient après les autres mots, qui s'appliquent d'abord :
`theme up 2 varied 0.3` est le thème une tierce plus haut, varié. La piste
a alors huit *prises* de la ligne, dont celle qui est écrite, et l'une
d'elles est choisie à chaque passage, comme pour une ligne `or:`. Les
prises appartiennent au morceau : ce sont les mêmes à chaque lecture, et
la graine ne fait que choisir parmi elles ; une entrée de playlist avec
`vary no` joue donc les mêmes prises dans le même ordre. Elles sont tirées
du nom de la section et de celui de la piste, pas de l'endroit où elles
sont écrites : ajouter un commentaire ou déplacer une section ne change
rien, renommer la section lui donne d'autres prises.

**Les degrés.** Un motif peut s'écrire en degrés de la gamme plutôt qu'en
notes : `1` est la tonique, `5` la quinte, jusqu'à `7`. Un `'` après le
nombre le monte d'une octave et un `,` le descend, autant de fois qu'on
veut ; un `+` ou un `-` le monte ou le baisse d'un demi-ton, pour une note
étrangère à la gamme : `7+` est la sensible d'une tonalité mineure. Le degré
1 est la tonique dans l'octave du do central : en ré mineur, `1` est `d4`.
Une gamme de cinq notes a cinq degrés, une de six en a six : `6` est refusé
dans une tonalité pentatonique, `1'` reste l'octave, et `up 5` y est ce que
`up 7` est ailleurs.

Un tel motif n'appartient à aucune tonalité : il est joué dans celle du
morceau. La même figure dans un morceau en fa majeur en est la version
claire. C'est aussi ce qui fait de `pulse down 2` la même figure sur un
autre accord de la tonalité, sans avoir à la réécrire.

Un morceau qui emploie des degrés, ou qui déplace un motif par `up`, `down`
ou `mirror`, ou le joue dans une autre gamme par `in`, **doit nommer sa
tonalité**, par une ligne `key` placée avant que le motif soit joué. Un
motif écrit en notes peut être ralenti, pressé, renversé dans le temps ou
raccourci sans elle.

**Dans une autre gamme.** Une figure déplacée par degrés reste dans la
tonalité, et certains accords n'y sont pas. L'accord sur le cinquième degré
d'une tonalité mineure est le cas ordinaire : il est majeur, et sa tierce
est la sensible, que le mineur naturel n'a pas. `in` et le nom d'une gamme
jouent le motif dans cette gamme, sur la tonique du morceau, pour cet
endroit seulement :

```text
key d minor

[motif pulse]
1:2! 5:2 1':2 5:2 3:2 5:2 1':2 5:2 |

[turn]
bars 2
strings: [d3 a3 d4 f4]:16 [a2 e3 a3 c#4]:16
sequence: pulse pulse down 3 in harmonic-minor
```

La seconde mesure est la pulsation sur la, avec un do dièse, là où
`down 3` seul jouerait un do naturel contre l'accord. Les degrés sont les
mêmes et la tonique est la même ; seule change la gamme dans laquelle on
les compte, si bien que `in` peut se placer n'importe où parmi les mots. Le
même mot retourne une figure de l'autre côté : `theme in major` dans un
morceau mineur est le thème avec ses tierces haussées, et
`theme in phrygian` l'assombrit. Les gammes sont celles que nomme une ligne
`key`. Celle qu'on demande doit avoir autant de notes que celle de la
tonalité, puisque le cinquième degré de cinq notes n'est pas une quinte :
un motif d'une tonalité de sept notes ne se joue pas `in pentatonic`. Un
motif joué `varied` s'écarte à l'intérieur de la gamme où il est joué.

**Un roulement.** Des notes plus courtes qu'un pas sont fastidieuses à
écrire une à une, et `faster` coupe une double croche en deux. Un roulement
de timbales est alors un motif de doubles croches sur une seule note, joué
`faster` : ici une demi-mesure de doubles croches fait un temps de triples
croches, deux fois.

```text
key d minor

[motif roll]
5,,? 5,,? 5,,? 5,,? 5,, 5,, 5,, 5,,

[turn]
bars 1
sequence2: a2:4 a2:4 roll faster roll faster |
```

Une note du clavier étrangère à la gamme est gardée comme le degré juste en
dessous, haussé. Elle garde son dièse en se déplaçant, ce qui est rarement
voulu loin de son point de départ : écrivez un tel passage en entier.

### Un album

Des morceaux qui vont ensemble, les parties d'un album, partagent leurs
motifs et leurs sons par un fichier. Ce fichier contient des blocs
`[motif …]`, `[sound …]`, `[line …]` et `[backing …]` et rien d'autre :
il n'a pas de sections, et ce n'est pas un morceau.

```text
# album.txt
format 1

[motif theme]
a4:6 d5:2 f5:4 e5:4 | ~d5:12 -:4 |

[sound lead]
cutoff 1700
glide 0.09
```

Un morceau le nomme par une ligne `album`, avant son premier bloc. Pour
un morceau ouvert depuis le Finder, indiquez seulement le nom du fichier
compagnon. Le fichier doit se trouver à côté du morceau :

```text
format 1
title Part two
key d minor
album album.txt

[sound lead]
cutoff 1200          # le lead de cette partie est plus sombre ; son glissé est celui de l'album

[a]
bars 4
lead: theme theme up 2
```

L'album est lu là où le morceau le nomme, comme si ses lignes y étaient
écrites. Le morceau joue alors ses motifs comme les siens, et peut
retoucher un son pour lui seul : ce que son propre bloc `[sound …]` ne
mentionne pas reste comme l'album l'a réglé. Un motif ne peut pas être
écrit dans les deux. Un morceau nomme un seul album, et un album n'en nomme
aucun.

[Une ligne que l'album déclare](#des-lignes-propres-au-morceau) est à
chacun de ses morceaux, et un accompagnement de l'album peut l'écrire
comme le fait un morceau. Elle compte parmi les douze qu'a un morceau,
qu'il l'écrive ou non. Un morceau la retouche dans un bloc `[line …]`
du même nom : ce que le bloc ne mentionne pas reste comme l'album l'a
réglé, et il ne peut pas redire `like`, l'album ayant dit ce qu'est la
ligne.

Un motif de l'album n'est dans aucune tonalité : chaque morceau le joue
dans la sienne. Le même thème, monté d'une tierce dans un morceau au
relatif majeur, en est la version majeure ; `pieces/nebula-3.txt` fait
exactement cela avec le thème de `pieces/nebula-1.txt`, tous deux lisant
`pieces/nebula-album.txt`.

Une erreur dans l'album est signalée à la ligne `album` du morceau, avec
la ligne de l'album où elle se trouve. Le lecteur de bureau surveille
l'album autant que le morceau : enregistrez l'un ou l'autre et le
changement s'entend. Sur iPhone, le lecteur peut lire les compagnons des
morceaux fournis, mais pas ceux des morceaux ouverts depuis Fichiers ou
**Open…**. Choisissez un morceau autonome pour ces ouvertures.

## Les sons

Un bloc `[sound …]` règle une machine pour tout le morceau. Les machines sont
`sequence`, `bass`, `lead`, `sequence2`, `lead2`, `pad`, `strings` et
`drums`, et chaque tambour a un bloc à lui, au nom de sa piste. Il se place
n'importe où en dehors d'une section. Ce qu'il ne mentionne pas garde sa
valeur par défaut.

Les trois synthétiseurs, `[sound sequence]`, `[sound bass]` et
`[sound lead]`, ont les mêmes réglages. Chacun est une onde en dents de scie
passée dans un filtre qui s'ouvre au début de la note et se referme à mesure
qu'elle s'éteint.

| Réglage | Sens | Bornes | sequence | bass | lead |
| --- | --- | --- | --- | --- | --- |
| `cutoff` | Position de repos du filtre, en hertz. Plus haut, c'est plus brillant | 40 à 12000 | 650 | 210 | 1500 |
| `opening` | De combien de fois le filtre s'ouvre au-dessus de `cutoff` à chaque note | 0 à 12 | 3.5 | 2.2 | 1.0 |
| `closing` | Secondes pour que le filtre se referme | 0.005 à 10 | 0.11 | 0.3 | 0.7 |
| `rising` | Secondes que met le filtre à s'ouvrir quand une note commence. 0 l'ouvre d'un coup, un pincé ; un dixième de seconde est le gonflement d'une note de cuivre ; des secondes font un balayage | 0 à 10 | 0 | 0 | 0 |
| `track` | À quel point le filtre suit la note : à 1 il est une octave plus haut pour une note une octave plus haut, et le son est aussi brillant en haut du clavier qu'en bas | 0 à 1 | 0 | 0 | 0 |
| `resonance` | Acuité du filtre à sa fréquence de coupure. 0.7 est neutre | 0.5 à 8 | 1.7 | 1.0 | 1.3 |
| `attack` | Secondes pour que la note monte | 0.001 à 5 | 0.002 | 0.004 | 0.03 |
| `release` | Secondes pour que la note s'éteigne une fois relâchée | 0.01 à 10 | 0.07 | 0.12 | 0.3 |
| `glide` | Durée d'un glissé, en secondes, vers une note marquée `~`. 0 saute | 0 à 2 | 0 | 0 | 0.06 |
| `bend` | De combien la hauteur s'écarte des notes écrites, en demi-tons. 12 est une octave plus haut. Il est fait pour une courbe : `lead.bend: 0 > 12` porte une note tenue une octave plus haut au fil d'une section | -24 à 24 | 0 | 0 | 0 |
| `vibrato` | Ampleur du tremblement de hauteur sur une note tenue, en proportion. 0.006 vaut environ dix cents | 0 à 0.05 | 0 | 0 | 0.006 |
| `vibrato_rate` | Combien de fois par seconde la hauteur tremble. Un musicien se tient entre 5 et 6 ; plus lent donne un vibrato large, à l'ancienne | 0.5 à 12 | 5.2 | 5.2 | 5.2 |
| `vibrato_delay` | Secondes de tenue avant que le vibrato soit entier. Un long délai le réserve aux notes qui durent | 0 à 8 | 0.5 | 0.5 | 0.5 |
| `drift` | À quel point la hauteur est instable, comme celle d'une voix : elle erre de quelques cents de part et d'autre de la note, lentement, et une note qui n'est pas prise en glissant part un peu dessous et remonte. 0 est exactement sur la note ; 0.5 est un chanteur ; 1 est mal assuré | 0 à 1 | 0 | 0 | 0 |
| `swell` | À quel point une note tenue enfle puis retombe, comme un archet ou un souffle qui s'y appuie. 0 la tient égale ; 1 la fait partir à la moitié de son niveau, plus sourde | 0 à 1 | 0 | 0 | 0 |
| `inhale` | Pour une onde `voice` : la force de l'inspiration qu'elle prend avant chaque phrase. À 0 elle n'en prend pas ; 1 est celle d'un chanteur, une vingtaine de décibels sous la phrase | 0 à 4 | 0 | 0 | 0 |
| `decay` | Secondes que met le niveau d'une note tenue à retomber jusqu'à celui où `sustain` la tient, comptées depuis son début. Sans effet tant que `sustain` vaut 1 | 0.005 à 10 | 0.3 | 0.3 | 0.3 |
| `sustain` | La part de son niveau à laquelle une note est tenue une fois retombée. 1 la tient entière : la note ne retombe pas tant qu'elle est tenue. 0 la laisse mourir sous la main : une note frappée, pas tenue | 0 à 1 | 1 | 1 | 1 |
| `detune` | L'écart d'accord entre ses deux oscillateurs, en cents. Quelques cents les font battre lentement l'un contre l'autre, ce qui donne du corps au son ; 0 est un oscillateur seul, mince et immobile | 0 à 50 | 0 | 0 | 8 |
| `voices` | Le nombre d'oscillateurs répartis sur le `detune`, un nombre entier. Deux battent ; sept ne battent plus, ils scintillent : un mur d'oscillateurs, pour une nappe ample ou un soliste qui remplit la pièce. Demande un `detune`, et ne sert pas avec un `interval` | 1 à 7 | 2 | 2 | 2 |
| `width` | Pour une onde carrée, la part de chaque cycle passée en haut. 0.5 est le carré creux ; vers l'un ou l'autre bout il s'amincit et devient nasal | 0.05 à 0.95 | 0.5 | 0.5 | 0.5 |
| `pwm` | L'ampleur du balancement lent de cette largeur autour de son réglage : un carré qui bouge | 0 à 0.45 | 0 | 0 | 0 |
| `ratio` | Pour l'onde `fm`, combien de fois plus vite que la note tourne le son qui la tord. 1 donne tous les harmoniques, 2 les impairs, un nombre entre deux entiers une cloche | 0.25 à 16 | 1 | 1 | 1 |
| `index` | Pour l'onde `fm`, de combien la note est tordue, donc sa brillance. 0 est un son pur, 1 une touche douce, au-delà de 4 ça claque | 0 à 12 | 2 | 2 | 2 |
| `bark` | Pour l'onde `fm`, la part de cette brillance qui n'appartient qu'à la frappe et retombe en `closing` secondes. 0 la tient, comme un orgue ; 1 redescend jusqu'au son pur | 0 à 1 | 0.7 | 0.7 | 0.7 |
| `tine` | Pour l'onde `fm`, la part de lame frappée avec la note : un tintement très au-dessus d'elle, parti deux fois plus vite que la brillance ne retombe. Avec elle le son est un piano électrique | 0 à 1 | 0 | 0 | 0 |
| `scan` | Pour l'onde `table`, l'endroit de sa table où elle est lue : 0 est sa première forme, 1 sa dernière, et un endroit entre deux formes est le mélange des deux | 0 à 1 | 0 | 0 | 0 |
| `travel` | Pour l'onde `table`, de combien une note emmène l'endroit le long de sa table en s'ouvrant, sur `rising` secondes, et le ramène en se refermant, sur `closing`. 1 est toute la table plus loin, -1 toute la table en arrière | -1 à 1 | 0 | 0 | 0 |
| `interval` | Le nombre de demi-tons dont le second oscillateur est accordé au-dessus du premier : 12 une octave, 7 une quinte, -12 une octave en dessous. Toute valeur autre que 0 fait entrer le second | -24 à 24 | 0 | 0 | 0 |
| `noise` | La part de bruit mélangée avant le filtre : le souffle dans un son | 0 à 1 | 0 | 0 | 0 |
| `rate` | Le nombre de tours par seconde de l'oscillateur lent, une fois que `lfo` a dit ce qu'il fait bouger. 0.05 fait un tour toutes les vingt secondes ; 5 est un trémolo | 0.005 à 20 | 0.25 | 0.25 | 0.25 |
| `turn` | Le nombre de pas que l'oscillateur lent met à faire un tour, à la place de `rate` : il suit alors la mesure du morceau. 2 fait deux tours par temps, 4 un tour par temps, 16 un tour par mesure. 0 laisse son allure à `rate` | 0 à 64 | 0 | 0 | 0 |
| `depth` | L'ampleur du mouvement que donne l'oscillateur lent | 0 à 1 | 0.5 | 0.5 | 0.5 |
| `drive` | La force avec laquelle le son est poussé après son filtre : il s'épaissit, puis il gronde. 0 est propre | 0 à 1 | 0 | 0 | 0 |
| `crush` | À quel point le son est écrasé sur moins de niveaux qu'il n'en a, comme le gardait une des premières machines numériques : un grain sur le son, puis des marches, et des fins de notes qui cassent. 0 le laisse entier ; 1 le garde sur trois bits | 0 à 1 | 0 | 0 | 0 |
| `downsample` | À quel point le son est lu moins de fois par seconde qu'il ne bouge : ce qu'il a au-dessus de cette allure se replie en dessous, en sons qui ne sont d'aucune note. 0 le laisse entier ; 1 le lit mille fois par seconde | 0 à 1 | 0 | 0 | 0 |
| `chorus` | La part de chorus qu'il reçoit : des copies du son qui dérivent un peu, de chaque côté | 0 à 1 | 0 | 0 | 0 |
| `echo` | La part qui va dans l'écho à bande. 1 est ce qu'envoient la séquence et le soliste ; 0 l'en tient à l'écart | 0 à 2 | 1 | 0 | 1 |
| `reverb` | La part qui va dans la réverbération. 0 est proche et sec ; 2 est lointain | 0 à 2 | 1 | 0 | 1 |
| `still` | La part de ce qu'il envoie à la réverbération qui va dans une salle immobile. Les longueurs de la salle bougent, pour qu'une longue queue ne sonne pas métallique ; une note longue et sombre qui s'y éteint retombe puis revient, et s'entend comme rejouée. Pour une ligne de notes longues et lentes : écoutez ses queues | 0 à 1 | 0 | 0 | 0 |
| `cloud` | La part de nuage de grains posée à côté du son : ses dernières secondes rejouées en beaucoup de courts morceaux à la fois, étalés autour de lui. 1 est à peu près aussi fort qu'un chorus complet | 0 à 2 | 0 | 0 | 0 |
| `grain` | La durée d'un grain du nuage, en secondes. Un quart de seconde ou plus fond les notes les unes dans les autres et bouge lentement ; sous un dixième il papillote, et quelques centièmes sont un bourdonnement | 0.02 à 1 | 0.25 | 0.25 | 0.25 |
| `scatter` | Jusqu'à combien de secondes en arrière, dans ce que le son a joué, un grain est pris. 0 est le son tel qu'il est, un peu en retard ; des secondes mêlent ce qui a été joué à ce qui l'est | 0 à 3 | 0.5 | 0.5 | 0.5 |
| `glitter` | La part des grains joués deux fois plus vite, une octave au-dessus : des étincelles au-dessus d'un accord | 0 à 1 | 0 | 0 | 0 |
| `freeze` | Ce que la mémoire du nuage garde de ce qu'elle tient : 0 prend ce qui est joué, 1 retient ce qui s'y trouve, et un accord continue en nuage après la fin de ses notes | 0 à 1 | 0 | 0 | 0 |
| `delay` | La durée d'un écho à lui, en pas. 0 : aucun, ce qu'il envoie à l'écho va sur la bande que le morceau partage | 0 à 16 | 0 | 0 | 0 |
| `chorus_rate` | La vitesse à laquelle son chorus dérive, en tours par seconde | 0.05 à 8 | 0.4 | 0.4 | 0.4 |
| `chorus_depth` | L'ampleur de la dérive de son chorus. 1 est l'habituelle ; davantage donne le mal de mer | 0 à 3 | 1 | 1 | 1 |
| `sub` | Part d'un son pur ajouté une octave sous la note | 0 à 1 | 0 | 0.4 | 0 |
| `pump` | Combien il cède sous la grosse caisse, comme part de ce que demande le `pump` de `[sound drums]`. 1 le prend entier, 0 joue au travers | 0 à 1 | 0 | 1 | 0 |
| `pan` | Sa place entre la gauche et la droite : -1 est tout à gauche, 0 le milieu, 1 tout à droite. Une séquence ou un solo en a un ; la basse est au milieu et la nappe des deux côtés, et ni l'une ni l'autre ne se déplace. Sans rien dire, chaque ligne est là où elle a toujours été : le solo presque au milieu, la séquence penchée à gauche, et une seconde ligne en face de sa première (`sequence2` à 0.22, `lead2` à -0.22). Où qu'elle soit, une ligne est aussi forte. Au casque, c'est une place autour de l'auditeur, 1 à hauteur de l'oreille droite | -1 à 1 | -0.22 | aucun | 0.05 |
| `eq` | Position de son égaliseur, en hertz : le milieu d'une cloche, large d'une octave et demie environ, que `eq_gain` monte ou creuse. Elle fait de la place à une autre ligne là où deux s'entassent, ou fait ressortir ce qu'une ligne a là. La nappe en a une aussi. Seul, il ne change rien | 40 à 12000 | 300 | 300 | 300 |
| `eq_gain` | Les décibels que la cloche ajoute autour de `eq`, ou retire s'il est négatif. À 0 le son n'est pas touché. Le niveau de la ligne n'est pas rattrapé : une ligne creusée est un peu moins forte | -12 à 12 | 0 | 0 | 0 |
| `level` | Niveau du synthétiseur dans le mixage. 1 est son niveau habituel, 0 le fait taire | 0 à 2 | 1 | 1 | 1 |
| `strike` | Pour une ligne qui nomme un instrument : la force avec laquelle elle est jouée, à part de son niveau. 1 est la force que lui donne un `level` de 1. 0 ne sépare rien : la ligne est jouée aussi fort que le dit son `level` | 0 à 2 | 0 | 0 | 0 |
| `length` | Part de sa durée écrite pendant laquelle une note sonne. 1 la lie à la suivante ; 0.5 en est la moitié, et le reste un silence | 0.05 à 1 | 0.75 | 0.9 | 1 |
| `from` | Pour une ligne à qui l'on donne un enregistrement : à combien de secondes de son début une note le prend. Voir [Un enregistrement venu de l'extérieur](#un-enregistrement-venu-de-lextérieur). Pour une ligne entendue à travers une voix enregistrée : à combien de secondes de son début une section la prend | 0 à 3600 | 0 | 0 | 0 |
| `slices` | Pour une ligne à qui l'on donne un enregistrement : en combien de tranches égales il est coupé, de l'endroit où ses notes le prennent jusqu'à sa fin. La note est alors la tranche. 0 ne coupe rien | 0 à 64 | 0 | 0 | 0 |
| `vocoder` | Part de la ligne entendue à travers une voix enregistrée, que nomme `spoken recording` : les notes sont celles de la ligne, et la voix les dit. 0 est la ligne telle qu'elle est écrite, 1 seulement ce que la voix laisse passer. Voir [Une ligne à travers une voix enregistrée](#une-ligne-à-travers-une-voix-enregistrée) | 0 à 1 | 0 | 0 | 0 |
| `bands` | Pour cette voix : en combien de bandes elle et la ligne sont coupées, un nombre entier. Six sont une machine qui parle ; seize séparent les voyelles ; trente-deux sont plus fines, et plus près de la ligne elle-même | 4 à 32 | 16 | 16 | 16 |
| `follow` | Pour cette voix : secondes que met le niveau d'une bande à la suivre. Un centième est net et peut grésiller sur une voix grave ; un dixième et plus fond les syllabes les unes dans les autres | 0.002 à 0.5 | 0.02 | 0.02 | 0.02 |
| `consonants` | Pour cette voix : part de son propre aigu qu'on laisse passer à côté de la ligne, le sifflement d'un « s » et le souffle d'un « t », qu'aucune note ne peut dire. 0 n'en laisse rien passer | 0 à 2 | 0 | 0 | 0 |

`length` est l'articulation d'une ligne. Sauf indication contraire, une
séquence est détachée, chaque note lâchée aux trois quarts de sa durée, une
basse un peu moins, et un soliste chante : ses notes sont liées. On peut
dire autrement à chacun : `length 1` sur une séquence lie ses notes comme
celles d'un soliste, ce que veut une ligne de notes longues confiée à un
instrument, et `length 0.3` sur un soliste coupe court chaque note. C'est
pareil sur un synthétiseur et sur un instrument, et une courbe le déplace :
`sequence.length: 0.3 > 1` va du court au lié le long d'une section, chaque
note prenant ce que dit la courbe au moment où elle part.

Le `sub` de la basse est ce qui donne sa profondeur à un morceau : sous une
note de basse écrite `a1`, 55 Hz, il sonne à 27,5 Hz. Il se ressent au casque
et sur de grandes enceintes, et de petites enceintes ne le restituent pas : on
n'y entend que la note elle-même. Montez-le pour plus de poids, ou mettez-le à
0 pour une basse plus légère.

`bend` écarte tout ce que joue un synthétiseur de ce qui est écrit, d'un
nombre de demi-tons, et il est là pour qu'une courbe le déplace. Une note
tenue pendant une section monte avec lui, sans à-coup : l'entrée dans une
nouvelle section, un accord qui s'élève pendant que la batterie double.

```text
[climb]
bars 8
pad: [e3 b3 e4 g4]:128
pad.bend: 0 > 0 > 12
```

Cet accord tient quatre mesures et se trouve une octave plus haut quatre
mesures plus tard. Une courbe lâche son réglage quand sa section finit :
la section suivante retrouve ses notes écrites, sauf si elle commence une
courbe là où celle-ci s'est arrêtée. Un écart vaut pour toutes les notes
du synthétiseur, courtes ou longues, et le filtre ne le suit pas.

C'est sur une note longue qu'un synthétiseur sonne le plus comme une
machine, et trois réglages sont faits pour elle. `vibrato_delay` est le
temps de tenue avant que le vibrato soit entré : à 0.5, toute note d'un
temps ou plus tremble ; à 1.5, seules tremblent les notes sur lesquelles
la mélodie se pose, comme chez un chanteur. `vibrato_rate` est sa vitesse.
Et `swell` fait enfler puis retomber une note tenue : elle part sous son
niveau et plus sourde, atteint son plein et sa plus grande clarté un peu
après son milieu, et redescend avant d'être lâchée. Seule une note qui
dure enfle, entièrement à partir de deux secondes : une mélodie de notes
courtes et longues garde ses notes courtes telles qu'elles étaient :

```text
[sound lead]
vibrato 0.012
vibrato_rate 4.8
vibrato_delay 1.2
swell 0.6
```

Une note tenue garde son niveau jusqu'à ce qu'on la lâche, ce que fait un
orgue et non une corde frappée ou pincée. `sustain` sous 1 la fait retomber
pendant qu'elle est tenue, jusqu'à cette part de son niveau, et `decay` est
le temps qu'elle y met, depuis le début de la note. C'est ce qui donne une
pointe à un accord : frappé à son plein niveau et aussitôt en train de
redescendre, là où un niveau qui tient est un bloc aussi fort à sa fin
qu'à son début. Le `closing` du filtre assombrit une note à mesure qu'elle
dure ; ceci la fait baisser. Avec un `attack` lent, la note monte vers un
niveau qui retombe déjà et n'arrive jamais en haut : une note qui frappe en
veut un court. Une note atteinte par un glissé continue de retomber d'où
la précédente en était.

```text
[sound pad]
attack 0.002
decay 0.12
sustain 0.2
release 0.1
```

Un synthétiseur peut recevoir une **voyelle** : `vowel a`, `e`, `i`, `o`
ou `u`, et `vowel off` pour la retirer. Son son passe alors par une bouche,
les trois bandes étroites de la voyelle, et c'est une voix plutôt qu'un
synthétiseur : `a` ouvert et plein, `o` rond, `u` sombre et fermé, `e` et
`i` minces et brillants. Le filtre vient d'abord et dit toujours combien la
voix est brillante. Une voyelle est un choix et non un nombre : aucune
courbe ne la déplace. Elle s'entend surtout sur un son riche en
harmoniques : une dent de scie, plusieurs `voices`, une note grave ou
médium ; une note aiguë a trop peu d'harmoniques pour remplir une bouche.

Une voix peut aller **de voyelle en voyelle** : `vowel a o u` donne « a » à
la première note, « o » à la suivante, « u » à celle d'après, et
recommence, jusqu'à huit. La bouche passe de l'une à l'autre en quelques
centièmes de seconde sous une note qui commence pendant qu'une autre
sonne, comme à l'intérieur d'un mot ; après un silence elle y est dès que
la note commence. Chaque passage d'une section repart de la première : les
voyelles tombent sur les mêmes notes à chaque fois. `off` n'en fait pas
partie : il s'écrit seul. Les cordes s'en tiennent à une voyelle. Sur le
pad, et sur une ligne propre à la pièce, qui ont quelques notes à eux,
chacune de ces notes fait le tour pour elle-même.

**`singer`** dit qui chante : `soprano`, `alto`, `tenor` ou `bass`, et
`singer off`, par défaut, pour personne. Il lui faut une voyelle. Un
chanteur a une bouche à sa taille, celle d'un ténor étant celle pour
laquelle les voyelles sont écrites, celle d'une basse plus grande et plus
sombre, celles d'une alto et d'une soprano plus petites et plus claires.
Et un chanteur ouvre la bouche en montant : la première bande de la
voyelle ne reste jamais sous la note, elle la suit, et les deux du dessus
gardent leur distance. Sans cela une note au-dessus de la première bande
ne laisse rien passer d'elle-même, et c'est l'aigu mince d'une voyelle
nue ; avec, une note aiguë garde son corps, et toutes les voyelles tirent
vers « a » dans l'aigu, comme celles d'une soprano. La bouche prend sa
nouvelle forme comme elle passe d'une voyelle à l'autre.

Ni l'un ni l'autre ne rend une voix plus forte : une bouche reste accordée
à chaque note. Une voix qui monte en puissance s'écrit avec des courbes,
comme toute ligne : son `level`, son `cutoff`, qui dit combien la gorge
est ouverte, et son `vibrato`.

```text
[sound lead]
voices 1
detune 0
vowel u o a
singer soprano
drift 0.5
noise 0.08
swell 0.4

[rise]
bars 8
lead.level: 0.45 > 1.3
lead.cutoff: 1400 > 5000
lead.vibrato: 0.003 > 0.012
```

Tout cela est une bouche posée sur le son d'un synthétiseur : trois
tranches d'une dent de scie. **`wave voice`** est plus près d'une voix, et
elle est faite pour une voyelle et un chanteur :

- **Ses cordes** sont celles d'un chanteur et non un oscillateur. Une dent
  de scie a tout son aigu de quelque façon qu'on la joue ; une voix
  chantée doucement a peu de chose au-dessus de sa note, et chantée fort
  elle a tout. La force avec laquelle elle chante est celle de la note :
  sa nuance écrite, douce, simple ou accentuée, le `level` du son et une
  courbe sur lui, et un `swell`. Une note qui part du silence a son
  aigu un peu après son corps, en un cinquième de seconde, comme celle
  d'un chanteur ; une note liée à la précédente non, ni une note qui
  part un instant après la dernière : il y faut le silence d'une
  respiration. Une voix qui monte en puissance n'a alors
  plus besoin de courbe sur son `cutoff` : laisser le filtre ouvert, à
  8000 ou plus avec un `opening` de 0, et bouger son `level`.
- **Son souffle** est son `noise`, par bouffées, une à chaque ouverture des
  cordes, et moitié plus fort au plus doux qu'au plus fort.
- **Elle inspire avant une phrase** si son son dit `inhale`. Personne
  n'écrit les respirations : une fois le morceau lu, il en est placé une
  avant chaque note qui suit un silence de quatre dixièmes de seconde ou
  plus, longue d'un cinquième de seconde et finie un dixième de seconde
  avant la note, comme celles des chanteurs, mesurées. Les notes
  détachées n'en reçoivent pas chacune : leurs silences sont trop
  courts. Une respiration est aussi forte avant une phrase douce
  qu'avant une phrase forte, et `inhale` dit combien ; une courbe peut
  le bouger, depuis une valeur que le son met au-dessus de 0. Une ligne
  que le morceau déclare lui-même respire comme l'une des cinq, sauf si
  un instrument la joue. Une phrase qui ouvre un morceau n'en a une
  qu'après un silence écrit avant elle.
- **Sa hauteur n'est jamais tout à fait régulière** : elle tremble de
  quelques cents, trop peu pour s'entendre comme une hauteur, et son
  `vibrato` va tantôt un peu plus vite et moins large, tantôt plus lent et
  plus large. `drift` reste ce qui la fait errer et prendre une note par
  dessous.
- **Ses notes sont liées** : depuis une note qui sonne encore, sa
  hauteur va à la suivante en quelques centièmes de seconde, un peu
  au-delà puis revient, et son vibrato continue, que la note soit marquée comme glissée ou non.
  Seule une note qui part du silence est attaquée. `glide` reste le
  temps que prend une note marquée.
- **Sa bouche est entière** : cinq bandes, l'une après l'autre comme le
  sont une gorge, une bouche et des lèvres, chacune large comme celle d'un
  chanteur, à la place de trois tranches côte à côte. Rien n'est retiré
  entre elles, et un peu d'air passe au-dessus de la dernière. La
  première est tenue au moins une tierce au-dessus de la note : sur la
  note même elle laisserait passer ce seul harmonique et presque rien
  d'autre, une flûte. Au-dessus du contre-ut elle vient pourtant
  presque sur la note, comme celle d'une soprano là-haut, où sans cela
  l'octave sonnerait au-dessus de la note. Sur `a` la deuxième monte un peu avec elle, comme
  une mâchoire qui s'ouvre les monte toutes les deux ; sur les autres
  voyelles elle reste où elle est, et la note domine d'autant plus son
  deuxième harmonique qu'elle est haute, comme mesuré sur des
  chanteuses. Le `a`, le `o` et le `u` d'une soprano ont les deux
  premières bandes qui donnent les harmoniques de neuf femmes
  enregistrées, du sol 4 au sol 5. Du mi 5 au sol 5 la deuxième bande
  de `o` et de `u` vient presque sur la première, et la note domine
  de loin son deuxième harmonique en haut, comme la leur. Et elle
  sonne vers 3 kHz quelle que soit la
  voyelle, bien plus quand la note est chantée fort et plus quand la
  voyelle est ouverte, comme un chanteur,
  et a plus d'air au-dessus avec elle : chantée doucement elle est
  sombre. Un `u` et un `o` ne laissent presque rien là-haut d'eux-mêmes.
  Ce sont les bandes mesurées sur des chanteurs de chaque
  voix : un `singer` n'est donc plus une taille mais une bouche à lui ;
  les trois plus hautes d'un ténor et d'une basse sont serrées vers
  3 kHz, le timbre d'une voix travaillée. Sans `singer` c'est celle d'un
  ténor. Sans `vowel` il n'y a pas de bouche, et l'onde est ses cordes
  seules.

Ses `voices` et son `detune` sont plusieurs chanteurs sur une ligne. Ce
que les autres ondes ont pour elles, `width`, `ratio`, `scan`, ne lui dit
rien.

`[sound strings]` a cinq réglages, et prend aussi une `vowel` : avec
elle, la machine à cordes est un chœur. Il peut aussi nommer un instrument
qui joue ses accords à la place de la machine : voir
[Les cordes sur un instrument](#les-cordes-sur-un-instrument).

| Réglage | Sens | Bornes | Par défaut |
| --- | --- | --- | --- |
| `tone` | Position du filtre des cordes, en hertz. Plus haut, c'est plus brillant | 40 à 12000 | 2500 |
| `phaser` | Balayages du phaser par seconde. Plus bas, c'est plus lent et plus profond | 0.01 à 5 | 0.14 |
| `level` | Niveau des cordes dans le mixage. 1 est leur niveau habituel | 0 à 2 | 1 |
| `eq` | Position de l'égaliseur des cordes, en hertz : le milieu d'une cloche, comme en a un synthétiseur | 40 à 12000 | 300 |
| `eq_gain` | Les décibels que la cloche ajoute autour de `eq`, ou retire s'il est négatif. À 0 les cordes ne sont pas touchées | -12 à 12 | 0 |

Un synthétiseur a aussi une **forme d'onde**, qui fait l'essentiel de ce
qu'il sonne avant tout traitement. `wave` la choisit :

| `wave` | Ce que c'est | Ce que ça donne |
| --- | --- | --- |
| `saw` | tous les harmoniques. Par défaut | brillant et plein : cordes, solos |
| `square` | les harmoniques impairs seulement | creux, comme une clarinette ; avec une `width` éloignée de 0.5, mince et nasal |
| `triangle` | les harmoniques impairs, qui s'effacent vite | doux et rond : une flûte, une basse moelleuse |
| `sine` | aucun harmonique | un son pur : un sifflement, une sous-basse, une cloche avec un `interval` |
| `fm` | un son pur dont un autre son pur tord la hauteur, plusieurs fois par cycle | ce qui est frappé : un piano électrique, des cloches, du verre, une basse avec du métal dedans |
| `table` | un cycle lu dans une rangée de formes parentes, n'importe où entre deux d'entre elles | ce qui est tenu et qui bouge : une nappe dont la couleur voyage, une voix qui s'ouvre, un orgue qui s'étoffe |
| `voice` | les cordes d'un chanteur : tous les harmoniques, dont l'aigu passe d'autant plus que la note est chantée fort, un souffle, et une hauteur jamais tout à fait régulière | une ligne chantée, avec une `vowel` et un `singer` : voir plus haut |

C'est un choix et non un nombre : aucune courbe ne le déplace. Les
réglages qui l'accompagnent sont des nombres, et les courbes les déplacent :
`sequence.width: 0.5 > 0.1` amincit un carré au fil d'une section.

- `width` et `pwm` concernent l'onde carrée. Une largeur qui se balance est
  le son d'un carré qu'on balaie, qui bouge même sur une note tenue.
- `table`, `scan` et `travel` concernent l'onde `table`. Les autres ondes ont chacune
  une seule forme, et ce qui y bouge est un filtre ; une table est une
  rangée de huit formes, chacune un peu plus loin que la précédente, et
  `scan` est l'endroit où elle est lue. Le déplacer déplace les
  harmoniques eux-mêmes, chacun à sa façon, ce qu'aucun filtre ne fait :
  laissez le filtre ouvert, avec un `cutoff` haut et un `opening` de 0,
  pour n'entendre que cela. `scan` est un nombre, donc une courbe le
  déplace, `pad.scan: 0 > 1` d'un bout de la table à l'autre au fil d'une
  section, et l'oscillateur lent aussi, avec `lfo scan`. Tous deux le
  déplacent pour toutes les notes à la fois ; `travel` est propre à
  chaque note : il emmène l'endroit plus loin quand la note s'ouvre et
  le ramène quand elle se referme, à l'allure de `rising` et de
  `closing`, si bien qu'un accord du pad s'ouvre et se referme quoi que
  fasse l'oscillateur lent en dessous. `table` nomme la rangée, et
  c'est un choix :

  | `table` | Ce que sont ses formes | Ce qu'on entend en la parcourant |
  | --- | --- | --- |
  | `formant` | un pic qui monte dans les harmoniques, de la note à son douzième. Par défaut | une bouche qui s'ouvre : il suit la note, donc un accord s'ouvre comme une seule voix |
  | `drawbars` | les tirettes d'un orgue tirées l'une après l'autre, de la note seule à dix d'entre elles | un orgue qui s'étoffe, octave et quinte après octave et quinte |
  | `fold` | un son pur replié sur lui-même, de plus en plus loin | vitreux et métallique : des harmoniques impairs qui montent et retombent chacun à son moment |

  Une note aiguë est lue dans une copie de sa forme qui a moins
  d'harmoniques, pour qu'aucun ne se replie en sons qui n'appartiennent
  à aucune note. Chaque forme est aussi forte qu'une dent de scie, donc
  le niveau ne bouge pas avec l'endroit.
- `ratio`, `index`, `bark` et `tine` concernent l'onde `fm`. Les autres ondes sont
  pleines, et un filtre leur retire des harmoniques ; celle-ci part pure,
  et la tordre fait apparaître des harmoniques. Lesquels, c'est le
  `ratio` : les nombres entiers donnent des harmoniques de la note, 1
  tous et 2 les impairs ; un nombre entre deux, 3.5 ou 1.41, donne des
  partiels qui ne sont d'aucun harmonique, ce qu'a le métal frappé.
  Combien, c'est l'`index`. Une note frappée plus fort est tordue plus
  loin : elle est plus brillante, et pas seulement plus forte ; le `bark`
  dit quelle part de la brillance meurt avec la frappe. Le filtre
  s'applique toujours : réglé sous la note, avec `track 1` et un
  `opening` large, il se referme sur la note et l'emmène avec lui, et
  c'est ainsi qu'une touche frappée s'éteint pendant qu'on la tient. Les
  notes très aiguës sont tordues moins qu'on ne le demande, jusqu'à pas
  du tout, pour que rien d'elles ne se replie en sons qui n'appartiennent
  à aucune note. La `tine`, la lame, est un second son frappé avec la
  note, tordu par un autre quatorze fois plus rapide : ses partiels,
  treize et quinze fois la note, sont un tintement et non une hauteur.
  Elle s'entend après le filtre, plus fort pour une note frappée plus
  fort, et elle est partie avant que le corps se soit adouci. Une ligne
  de notes seules sur cette onde veut `detune 0` et pas de `chorus` : une
  note longue redescend jusqu'au son pur, et deux sons purs à quelques
  cents d'écart, ou un son et sa copie passée au chorus, s'annulent puis
  reviennent, ce qui s'entend comme la touche pressée une seconde fois
  avant la fin de la note. Un accord le cache, chacune de ses notes
  revenant à un autre moment.
- `interval` accorde le second oscillateur à quelques demi-tons du premier,
  qui reste sur la note. Une octave épaissit un son ; une quinte en fait un
  orgue ; deux sinus à une douzième ou plus sonnent comme du métal. Avec un
  intervalle, `detune` est l'écart du second par rapport à lui : mettez-le à
  0 pour deux oscillateurs parfaitement accordés.
- `noise` est filtré avec le reste : il prend la couleur du son où il est.

Les quatre formes sont à peu près aussi fortes les unes que les autres, pour
qu'un son garde sa place dans le mixage quand sa forme change.

Le **filtre** a lui aussi un choix à lui, `filter`, qui dit ce qu'il laisse
passer :

| `filter` | Ce qu'il laisse passer | Ce que ça donne |
| --- | --- | --- |
| `low` | ce qui est sous la coupure. Par défaut | le filtre habituel : sombre fermé, brillant ouvert |
| `band` | ce qui est autour de la coupure | mince et vocal, sans grave ni aigu ; avec de la résonance, un formant |
| `high` | ce qui est au-dessus de la coupure | un son dont on a retiré le corps : un souffle, une ligne aiguë et fine |

Son mouvement au début d'une note tient en trois réglages : `opening`, de
combien il s'ouvre, `rising`, le temps qu'il met à y arriver, et `closing`,
le temps qu'il met à revenir. Avec `rising` à 0 le filtre est ouvert d'un
coup et chaque note est un pincé ; avec un peu, il gonfle, comme la note
d'un cuivre ; avec des secondes, il balaie. Une note glissée ne fait ni l'un
ni l'autre : elle prolonge la note d'avant.

Chaque synthétiseur a aussi un **oscillateur lent**, qui fait monter et
descendre un réglage tant que le morceau joue, quoi que fassent les notes
et les sections. `lfo` dit ce qu'il fait bouger :

| `lfo` | Ce qu'il fait bouger | À pleine `depth` | Ce que ça donne |
| --- | --- | --- | --- |
| `off` | rien. Par défaut | | |
| `cutoff` | l'endroit où le filtre se tient | deux octaves de part et d'autre | un son qui s'ouvre et se referme tout seul : lentement, la respiration d'une séquence ; vite, un tremblement |
| `pitch` | la hauteur | un demi-ton de part et d'autre | lentement, une dérive hors du ton et retour ; vite, un large vibrato |
| `level` | le volume | jusqu'au silence et retour | un trémolo |
| `width` | la largeur d'une onde carrée | d'un bout à l'autre | ce que fait `pwm`, à l'allure de votre choix |
| `scan` | l'endroit où l'onde `table` est lue dans sa table | la moitié de la table de part et d'autre de son `scan` | une couleur qui voyage toute seule : lentement, une nappe jamais immobile ; vite, un scintillement |

`rate` est sa vitesse et `depth` l'ampleur de son mouvement. Ce sont des
nombres, donc des courbes les déplacent : `sequence.depth: 0 > 0.8` fait
entrer le mouvement au fil d'une section, et `lead.rate: 0.5 > 6` accélère
un trémolo. `lfo` est un choix, et aucune courbe ne le déplace.

```text
[sound sequence]
lfo cutoff
rate 0.05
depth 0.6
```

Cette séquence s'ouvre et se referme une fois toutes les vingt secondes.
L'oscillateur ne repart pas à chaque note ni à chaque section : un motif
court joué en boucle ne s'y trouve donc jamais deux fois au même endroit.
Les notes se répètent, le son non. `pieces/drift.txt` en est une étude.

Le chemin qu'il suit en faisant son tour est sa **forme**, `lfo_shape` :

| `lfo_shape` | Comment il tourne | Ce que ça donne |
| --- | --- | --- |
| `sine` | rond, sans angle : il monte et descend comme un pendule. Par défaut | un balancement |
| `square` | en haut pendant un demi-tour, puis en bas pendant l'autre | sur le volume, un son qu'on laisse passer puis qu'on ferme ; sur le filtre, clair puis sombre ; sur la hauteur, deux notes tour à tour |
| `fall` | il saute en haut et descend de là jusqu'en bas | sur le filtre, un pincé redit à chaque tour ; sur le volume, une note frappée qui s'éteint à chaque tour |
| `rise` | il tombe en bas et remonte de là jusqu'en haut | sur le volume, un son qui cède et revient, comme sous une grosse caisse ; sur le filtre, un balayage qui recommence |
| `random` | un nouvel endroit à chaque tour, tenu pendant le tour | des paliers qui ne mènent nulle part : sur le filtre, le bavardage d'une machine ; sur la hauteur, un air que personne n'a écrit |

C'est un choix : aucune courbe ne le déplace. Une forme qui a un angle le
prend en quelques millièmes de seconde, pour qu'un volume qu'elle déplace
ne claque pas : le son est baissé, pas coupé. Ce que tire `random` est le
hasard propre au morceau : le même morceau fait les mêmes paliers chaque
fois qu'il est joué, et deux de ses synthétiseurs ne font pas les mêmes.

`turn` compte l'allure de l'oscillateur en pas, à la place des tours par
seconde de `rate` : `turn 2` fait deux tours par temps, `turn 4` un tour
par temps, `turn 16` un tour par mesure, et `turn 3` un tour toutes les
trois doubles croches, à cheval sur les temps. Il **suit alors la mesure**
du morceau, quel que soit le tempo, y compris dans une section qui a le
sien. Et il ne tourne plus quoi que fassent les sections : il reprend son
tour à chaque passage d'une section, si bien que le premier pas d'une
section le trouve là où le passage d'avant l'a trouvé. Un `sine` est alors
en haut au quart de son tour ; un `square` et un `fall` y sont d'emblée.

```text
[sound bass]
lfo cutoff
lfo_shape fall
turn 2
depth 0.7
```

Cette basse est frappée ouverte deux fois par temps et se referme chaque
fois, à n'importe quel tempo.

`turn` est un nombre, et une courbe le déplace : `bass.turn: 4 > 0.5` fait
s'ouvrir la basse de plus en plus vite au fil d'une section, d'une fois
par temps à deux fois par pas. Une courbe vaut pour sa section : c'est
donc aussi la façon de faire tourner une section à une autre allure que
le reste, `bass.turn: 2 > 2`, et de faire suivre la mesure à une seule
section dans un morceau dont l'oscillateur s'en tient sinon à son `rate`.
`turn 0`, la valeur par défaut, laisse l'allure à `rate`, et rien ne
tourne plus vite que quatre fois par pas.

Quatre réglages sont des **effets**, et chaque synthétiseur a les siens :

- `drive` pousse le son dans la saturation après son filtre. Un peu
  épaissit une basse ou réchauffe un soliste ; beaucoup le fait gronder. Le
  son reste à peu près aussi fort qu'avant. Ce qu'il fait au son est un
  choix, `bite` :

  | `bite` | Ce que fait la saturation | Ce qu'on entend |
  | --- | --- | --- |
  | `soft` | arrondit les crêtes, après le filtre. Le défaut | plus épais, puis un grondement |
  | `fuzz` | coupe les crêtes à plat avant le filtre | les oscillateurs d'une note écrasés les uns dans les autres, et le filtre qui façonne ce qui en sort, comme un haut-parleur celui d'un amplificateur : c'est son grain qui change, pas sa brillance |
  | `fold` | replie les crêtes sur elles-mêmes, après le filtre | métallique et bien plus brillant, avec des harmoniques qui vont et viennent quand le filtre bouge |

  C'est un choix et non un nombre : aucune courbe ne le déplace, et il ne
  fait rien tant que `drive` vaut 0. Un fuzz s'entend surtout sur un son
  de plusieurs oscillateurs, un `detune` ou quelques `voices`. Sur le pad,
  chaque note d'un accord est saturée à part : pour que les notes se
  frottent entre elles, comme les cordes d'une guitare dans un
  amplificateur, la nappe a `grind`.
- `chorus` ajoute des copies du son qui dérivent quelques millisecondes
  derrière lui, une de chaque côté. C'est ce qui fait sonner un oscillateur
  comme plusieurs et élargit un son étroit ; sur la nappe, c'est le
  scintillement classique des synthétiseurs de cordes.
- `echo` est la part du son qui va dans l'écho à bande. La séquence et le
  soliste envoient 1 sauf indication contraire ; la basse et la nappe
  n'envoient rien. La durée de l'écho reste celle de la section : il n'y a
  qu'une bande, et chaque machine dit combien d'elle-même s'y trouve.
- `reverb` est la part qui va dans la réverbération, c'est-à-dire la
  distance à laquelle le son paraît. À 0 un soliste est proche et sec,
  devant le reste ; à 2 il est au fond de la salle.

Deux autres **usent** le son, comme les premières machines numériques
usaient ce qu'elles gardaient, n'ayant chacune que tant de mémoire pour
lui :

- `crush` garde le son sur moins de niveaux qu'il n'en a. Un peu, c'est un
  grain posé dessus ; davantage, c'est un escalier, avec un souffle qui
  suit le son et s'arrête avec lui, et une fin de note qui casse au lieu
  de s'éteindre : ce qui est plus faible qu'un demi-niveau n'est plus rien
  du tout. À 0.25 le son est gardé sur dix bits, à 0.5 sur sept ou huit,
  à 0.75 sur cinq, à 1 sur trois.
- `downsample` lit le son moins de fois par seconde qu'il ne bouge, et
  tient chaque lecture jusqu'à la suivante. Ce que le son a au-dessus de
  la moitié de cette allure n'est pas perdu : cela se replie en dessous,
  en sons qui ne sont d'aucune note, et qui descendent quand la note
  monte. Sur une ligne, c'est un tintement de métal au-dessus des notes ;
  sur un charleston ou une caisse claire, une râpe. À 0.25 le son est lu
  onze mille fois par seconde, à 0.5 cinq mille, à 0.75 deux mille, à 1
  mille.

Les deux viennent après le `drive` et avant le niveau du son, son chorus,
son écho et sa salle : ce à quoi un son est usé ne change pas avec le
niveau auquel il est mixé, et ses répétitions sont celles du son usé. La
nappe est usée en accord, toutes ses notes ensemble. Ce sont des nombres,
et des courbes les déplacent : `sequence.downsample: 0 > 0.7` use une
figure au fil d'une section.

Un synthétiseur peut aussi recevoir un **nuage de grains**, avec `cloud`,
et une ligne dont le son nomme un `instrument` également : le nuage est
alors celui de l'alto ou de la harpe qui la joue.
Le nuage se souvient des quatre dernières secondes de ce que le son a
joué, et les rejoue en grains : de courts passages, chacun long de `grain`
secondes et fondu à ses deux bouts, environ huit à la fois, chacun pris
jusqu'à `scatter` secondes en arrière et chacun penché un peu d'un
côté. C'est le son dont on a retiré le temps : sa couleur reste, ses
notes se fondent les unes dans les autres, sans les répétitions d'un écho
ni la queue d'une salle. Le son lui-même reste où il est, et le nuage est
étalé à côté de lui, là où sont les cordes, et va avec elles dans la
réverbération.

`glitter` joue une part des grains deux fois plus vite, une octave
au-dessus, sans aucune pulsation. `freeze` retient la mémoire : à 1 le
nuage ne prend plus rien de nouveau et continue avec ce qu'il a, aussi
longtemps qu'on le retient, si bien qu'un accord dure après la fin de ses
notes et qu'on peut jouer autre chose par-dessus. Les cinq sont des
nombres, et les courbes les déplacent. Une courbe lâche un réglage à la
fin de sa section, donc une retenue qui dure prend une ligne dans chaque
section qu'elle traverse :

```text
[said]
bars 8
pad.freeze: 0 > 0 > 0 > 0 > 1
pad: [d3 a3 d4 f4]:64 | [bb2 f3 bb3 d4]:64

[held]
bars 16
pad.freeze: 1 > 1
lead: a4:32 f4:16 d5:16 | d5:24 c5:8 bb4:32
```

Un nuage ne tourne que tant que son son en demande, et commence vide.
Quel grain part quand, et d'où, relève du hasard propre au morceau : le
même morceau donne le même nuage à chaque fois.

Trois autres les accompagnent. `delay` donne à un synthétiseur un écho à
lui, avec sa propre durée en pas : `delay 3` sous une section dont l'`echo`
vaut 6 fait revenir les répétitions du soliste deux fois plus vite que
celles du reste. Son réglage `echo` est alors la part qui va dans cet écho.
`chorus_rate` et `chorus_depth` sont la vitesse et l'ampleur de la dérive
de son chorus : lent et peu profond, c'est une largeur ; rapide et profond,
un tremblement.

Les cordes et la batterie en ont une partie. `[sound strings]` a `echo`, 0
sauf indication contraire, et `reverb`, 1. `[sound drums]` a `echo` et
`reverb`, tous deux à 0 sauf indication contraire, pour que la grosse
caisse reste sèche, et `drive`, qui pousse chaque fût dans la saturation.
Il a aussi `crush` et `downsample`, qui usent chaque fût comme est usé le
son d'un synthétiseur : la batterie d'une machine qui gardait chacun de
ses fûts comme un enregistrement.

Tous sont des nombres, donc des courbes les déplacent :
`lead.reverb: 0.3 > 2` éloigne un soliste au fil d'une section, et
`sequence.echo: 0 > 1` fait entrer ses répétitions. `pieces/distance.txt`
en est une étude.

`[sound sequence2]` et `[sound lead2]` ont les mêmes réglages que les
premiers. Chacun part de ce que le morceau fait de son premier, où que
soient les blocs dans le fichier, et ne change que ce qu'il dit :

```text
[sound lead]
cutoff 1600
detune 8

[sound lead2]
wave triangle
level 0.9
```

Ce second soliste a la coupure et le désaccord du premier, en triangle et
un peu plus doux. Sans bloc à lui, c'est le premier soliste de nouveau, de
l'autre côté. Une courbe déplace l'un ou l'autre : `lead.cutoff: 500 > 2000`
laisse le second soliste où il est. `pieces/braid.txt` est une étude des
deux.

`[sound pad]` a tous les réglages ci-dessus, choix compris, et les courbes
déplacent ses nombres comme ceux des autres : `pad.cutoff: 800 > 2600`
ouvre un accord au fil d'une section. Son point de départ n'est pas celui
du soliste. Sans rien lui dire, la nappe est lente à venir et lente à
partir :

| Réglage | pad |
| --- | --- |
| `cutoff`, `opening`, `resonance` | 900, 1.2, 0.9 |
| `rising`, `closing` | 0.5, 2.5 : le filtre gonfle et prend son temps pour se refermer |
| `attack`, `release` | 0.35, 1.6 |
| `detune`, `voices` | 14, 3 : trois oscillateurs par note, bien écartés |
| `glide`, `vibrato`, `sub` | 0 |
| `echo`, `reverb` | 0, 1 : dans la réverbération, pas dans l'écho |

Tout le reste est ce que le tableau donne pour le soliste. Un oscillateur
lent sur la nappe tourne pour toutes ses notes ensemble : un accord s'ouvre
et se referme d'un seul mouvement. `pieces/halo.txt` en est une étude.

La nappe a un réglage qu'aucune autre machine n'a, `grind`, de 0 à 1 et 0
par défaut ; une ligne que le morceau déclare `like pad` l'a aussi : à quel point un accord est saturé comme un seul son. Un
`drive` tord chaque note à part, et un accord de notes saturées reste un
accord propre de ces notes. Saturées ensemble, chaque note tord les
autres, et l'on entend des sons qu'aucune ne joue, leurs sommes et leurs
différences : le grain d'un accord de guitare dans un amplificateur. Ce
qui en sort est assourdi comme par un haut-parleur, d'autant plus que la
saturation est forte. Une quinte, ou une quinte et une octave, reste un
accord ; une tierce devient rugueuse, et quatre notes serrées sont un
grondement.

```text
[sound pad]
grind 0.8
```

L'accord est saturé comme s'il était à son plein niveau, quel que soit son
niveau : celui qui s'éteint garde sa couleur en s'éteignant, et un
`sustain` ou le pompage dessous s'entendent comme avant. C'est un nombre,
et une courbe le déplace. Une note seule ne change presque pas.

`[sound drums]` en a trois. `level`, de 0 à 2 et 1 par défaut, vaut pour la
batterie dans son ensemble. `kit` choisit ce qui joue les grilles : `box`,
par défaut, est la boîte à rythmes synthétique ; `deep` est cette boîte
longue et grave, une grosse caisse qui bourdonne sous la mesure et une
caisse claire plus sourde que claquante ; `dry` est la boîte coupée court,
chaque son fini presque aussitôt commencé ; `hard` est la boîte frappée
fort, une grosse caisse qui part d'un clic et tombe de haut et une caisse
claire qui claque ; `gated` est la même frappe en grand, une grosse caisse
qui tient et une caisse claire dont le bruit est tenu un sixième de
seconde puis coupé net, comme une salle qu'une porte de bruit referme ;
`recorded` est une vraie batterie, enregistrée doucement, celle du style
lofi ; `hand` est un tambour à main, dont `kick` est la frappe grave au
milieu de la peau, `snare` la frappe aiguë sur le bord, et `hat` la frappe
légère de l'autre main. Sur la batterie enregistrée, un coup doux (`o`) et
un accent (`X`) ne sont pas le même coup plus faible ou plus fort mais un
autre enregistrement, comme un batteur les jouerait. `kit` n'est pas un
nombre : aucune courbe ne le déplace. Ce qui frappe dans `hard` et dans
`gated`, c'est la grosse caisse et la caisse claire, par ce dont elles
sont faites : aucune n'est saturée d'elle-même, ce que `drive` leur fait
comme aux autres, et leur charleston est celui de la boîte habituelle. Le
`clap`, le charleston `open` et le `crash` sont ceux de la boîte : `box`,
`deep` et `dry` ont chacune les leurs, et sous tout autre kit ce sont ceux
de la boîte habituelle.

**Un kit lu dans une banque.** `kit sampled power` prend la batterie à un
kit de la banque d'instruments échantillonnés : une vraie batterie, chaque
tambour enregistré à plusieurs forces, si bien qu'un coup doux et un
accent sont là aussi d'autres enregistrements. Un kit se nomme `standard`,
`room`, `power`, `electronic`, `jazz`, `brush` ou `orchestra`, ou par son
numéro parmi les kits d'une banque, de 0 à 127, comme dans
`kit sampled 25`. Il a les six tambours, le clap, le charleston ouvert et
la cymbale avec les autres, et un charleston fermé referme l'ouvert. Ses
tambours passent par où passe la batterie : chacun a son `level`, et tous
le `drive`, le `crush`, l'écho et la salle de `[sound drums]`, et `pump`
suit sa grosse caisse.

Comme un instrument échantillonné, un tel kit demande une banque qui le
contient. Sans elle, ou avec une banque qui n'a pas ce kit, la boîte à
rythmes joue, `box` à moins qu'un autre kit soit nommé après lui :
`kit sampled power hard` est la boîte `hard` sans banque. Un morceau
n'est jamais muet faute de banque, et `play` dit en démarrant lequel des
deux joue. Un tambour réglé à part peut lui aussi être lu dans une
banque, la grosse caisse d'un kit sous la caisse claire d'un autre :
`kit sampled room` dans `[sound snare]`.

```text
[sound drums]
kit sampled power hard
drive 0.4

[sound snare]
kit sampled room
```

**Le reste d'un kit, sur une ligne.** Un kit a plus de tambours que les
six qui ont une grille : ses toms, une cymbale ride, et d'autres. Une
ligne les joue quand son instrument est le kit,
`instrument sampled kit room` : chaque note est alors une touche du kit,
un tambour par touche, et sa durée ne s'entend pas, un tambour étant
frappé puis laissé sonner. Tous les kits gardent le même tambour sur la
même touche, comme General MIDI les range. Les toms, du plus grave au
plus aigu, sont `f2`, `g2`, `a2`, `b2`, `c3` et `d3` ; la cymbale ride
est `d#3` et sa cloche `f3`, une seconde cymbale `a3`, une splash `g3`.
Un tambour est frappé aussi fort que le disent le `strike` de la ligne
et la note : un kit est enregistré pour être frappé fort, si bien que
`strike 0.8` est un bon départ, un accent (`!`) tombant alors sur ses
enregistrements les plus durs. Comme pour tout instrument échantillonné,
`or` nomme ce qui joue sans banque, un tom du moteur :

```text
[sound lead2]
instrument sampled kit room or tom-deep
strike 0.8

[fill]
bars 1
lead2: -:12 d3! b2 a2 f2! |
```

**Un tambour réglé à part.** Chaque tambour a un bloc à lui, au nom de sa
piste : `[sound kick]`, `[sound snare]`, `[sound hat]`, `[sound clap]`,
`[sound open]` et `[sound crash]`. Il a deux réglages :

- `level`, de 0 à 2 et 1 par défaut, dit à quel niveau ce tambour se tient
  à côté des autres, sous le niveau de la batterie. C'est un nombre, et
  une courbe le déplace : `open.level: 1 > 0.4` baisse le charleston
  ouvert au fil d'une section. Il vient après ce qui sature le tambour et
  ce qui l'use : un tambour baissé est le même tambour, moins fort.
- `kit` prend ce tambour à un autre kit que celui de la batterie : une
  grosse caisse de la boîte longue et grave sous une caisse claire de la
  boîte habituelle, un charleston de la batterie enregistrée par-dessus.
  Sans lui, un tambour est du kit de la batterie. Le clap, le charleston
  ouvert et la cymbale sont ceux d'une boîte : leur kit n'est ni
  `recorded` ni `hand`.

```text
[sound drums]
kit box
drive 0.4

[sound kick]
kit deep
level 1.2

[sound hat]
kit recorded
level 0.7
```

Le reste est celui de la batterie, de tous les tambours ensemble : un seul
`drive`, un seul `crush` et un seul `downsample`, une seule part d'écho et
de salle. Un tambour n'a rien de cela à lui.

`pump`, de 0 à 1 et 0 par défaut, fait céder la basse, les cordes et la
nappe sous chaque grosse caisse, et les laisse revenir avant la suivante :
la respiration d'un groove mixé ainsi. À 1 elles tombent de 14 dB un
instant ; à 0,3 on le sent plus qu'on ne l'entend. Il suit la grille `kick`
quel que soit le kit, et une grosse caisse rendue muette par `level 0`,
celui de la batterie ou le sien, pompe encore, ce qui donne la respiration
sans le tambour. C'est un
nombre : `drums.pump: 0 > 0.6` l'amène au fil d'une section.

Chaque synthétiseur dit quelle part il en prend, par un `pump` à lui : 1
pour la basse et la nappe sauf mention contraire, la totalité, et 0 pour
les séquences et les solistes, qui jouent au travers de la grosse caisse.
`pump 1` dans `[sound sequence]` fait respirer un riff avec la basse
dessous, et `pump 0` dans `[sound bass]` tient une basse immobile pendant
que la nappe cède. Ce qu'une ligne a déjà envoyé à l'écho revient tel
quel : ses répétitions ne cèdent pas. Les cordes le prennent toujours
entier, et l'une des cinq lignes confiée à un instrument n'en prend
rien. Une [ligne propre au morceau](#des-lignes-propres-au-morceau)
prend la part que dit son bloc, qui que ce soit qui la joue.

Chaque machine a ainsi un `level`, et ensemble ils forment le mixage du
morceau : l'équilibre entre les cordes, la séquence, la basse, le soliste et
la batterie. Le vent a le sien, le `wind` de chaque section. Un niveau est un
multiplicateur : 0.5 est deux fois moins fort, soit environ 6 dB de moins ; 2
est deux fois plus fort, soit environ 6 dB de plus. Modifié pendant la
lecture, un niveau glisse vers sa nouvelle valeur.

### Un instrument à la place du synthétiseur

Une ligne de notes seules, `sequence`, `bass`, `lead`, `sequence2` ou
`lead2`, est jouée par son synthétiseur, sauf si son bloc de son nomme un
instrument. La ligne s'écrit comme avant, motifs compris ; seul change ce
qui la fait sonner.

```piece
format 1
title A cello sings
tempo 72
key d minor

[motif theme]
5:6 1':2 3':4 2':4 | 1':12 -:4 |

[sound lead]
instrument sampled cello
level 1.2

[sound sequence]
instrument kalimba

[only]
bars 4
strings: [d3 a3 d4 f4]:32 [bb2 f3 bb3 d4]:32
lead: theme theme down 2
sequence: d4:2 a4:2 d5:2 a4:2 f4:2 a4:2 d5:2 a4:2
```

| Écrit | Ce qui joue la ligne |
| --- | --- |
| `instrument sampled cello` | un instrument échantillonné, par son nom ou son numéro General MIDI, pris dans la banque donnée par `--soundfont` : les noms sont ceux que prend une partie, sous [Les morceaux générés](#les-morceaux-générés) |
| `instrument sampled cello or vibes` | le même, et ce qui joue quand il n'y a pas de banque |
| `instrument marimba`, `vibes`, `kalimba`, `bowl` | l'un des instruments frappés du moteur |
| `instrument tom`, `tom-taut`, `tom-deep` | un tom, fait de la même façon : chaque note de la ligne est un fût, grave ou aigu |
| `instrument snare`, `snare-deep` | une caisse claire, une peau sur des fils |
| `instrument cymbal`, `cymbal-wash` | une cymbale : une note longue est un crash |
| `instrument hat` | une charleston fermée, sur une ligne de notes |
| `instrument keys` | le piano électrique enregistré du style lofi |
| `instrument piano` | le piano du moteur : un piano à queue mesuré note par note sur un enregistrement, et joué depuis la table de ses partiels |
| `instrument ensemble` | une machine à cordes propre à la ligne |
| `instrument recording break` | un enregistrement que le moteur n'a pas fait, appelé par un nom que le morceau lui donne ; son fichier est donné par `--recording break=FICHIER.wav` : voir [Un enregistrement venu de l'extérieur](#un-enregistrement-venu-de-lextérieur) |
| `instrument synthesiser` | son propre synthétiseur : pour un second soliste ou une seconde séquence, qui sinon prend l'instrument du premier |

**Un morceau se joue quand même sans banque.** Un instrument échantillonné
qui ne peut pas être joué, faute de banque, de cet instrument dans la
banque, ou de l'option `soundfont`, cède la place à l'instrument nommé après
`or` ; sans rien de nommé, la ligne est jouée par son synthétiseur, tel que
son bloc le règle. Écrivez le bloc pour les deux : le synthétiseur est la
version de la ligne qui appartient au morceau. L'exemple `play` dit, au
démarrage, ce qui joue chacune de ces lignes.

Une ligne écrite pour un piano dit `instrument sampled piano or piano` : le
piano de la banque là où il y en a une, et celui du moteur là où il n'y en
a pas.

Ce que dit le bloc compte encore, dans la mesure où un instrument peut le
prendre :

- `level` est le niveau de la ligne, et une courbe le déplace :
  `lead.level: 0.6 > 1.2`. Une note marquée `!` ou `?` est jouée plus fort
  ou plus doucement, ce qui sur un instrument enregistré ou frappé est plus
  brillant ou plus sourd, et pas seulement plus fort.
- `strike` dit avec quelle force la ligne est jouée, à part de son niveau :
  voir plus bas.
- `reverb` est sa part de réverbération.
- `vibrato` et `vibrato_rate` la font trembler ; sur un instrument
  échantillonné le vibrato est celui de la banque, plus profond à mesure que
  le réglage grandit. Le soliste en a un sauf indication contraire : écrivez
  `vibrato 0` pour n'en avoir aucun.
- `attack` et `release` sont les temps que met une note de l'`ensemble` à
  monter et à s'éteindre. Une note enregistrée a les siens.

**Avec quelle force, et à quel niveau.** Un instrument n'a pas de niveau à
lui : une note est aussi forte qu'elle est jouée fort, et plus brillante
avec cela. Le `level` d'une ligne sur un instrument est donc la force avec
laquelle elle est jouée, et rien d'autre. Une ligne ne peut pas être rendue
plus forte que sa note la plus forte, et une note tenue ne suit pas une
courbe : elle a été frappée une fois.

`strike` sépare les deux. Avec lui, `strike` est la force avec laquelle la
ligne est jouée et `level` son niveau, sa place dans le mixage, comme celui
d'un synthétiseur :

```text
[sound lead]
instrument sampled cello
strike 0.7
level 1.6
```

Ce violoncelle est joué doucement, sombre et proche, et se tient bien en
avant. Un `strike` de 1 est la force que donne à la ligne un `level` de 1 :
`strike 1` à côté de `level 1` ne change donc rien. Sur un instrument de la
banque, une note de force ordinaire est jouée aussi fort que possible à
partir d'un `strike` de 1.25, et une note accentuée à partir de 0.83 :
au-delà il n'en sort rien de plus.

Les deux sont des nombres, et les courbes les déplacent.
`lead.strike: 0.6 > 1.2` joue chaque note plus fort que la précédente.
`lead.level: 0.4 > 1.6` monte la ligne à mesure, une note tenue avec elle :
c'est ainsi qu'on fait croître une note enregistrée. Changé pendant la
lecture, un niveau glisse vers sa nouvelle valeur, comme celui d'un
synthétiseur.

Sans `strike`, ou avec `strike 0`, une ligne est jouée comme elle l'a
toujours été. Et là où la ligne retombe sur son synthétiseur, faute de
banque, le `strike` ne sert pas : le niveau d'un synthétiseur est déjà sa
place dans le mixage.

Dans un morceau qui nomme un accordage (`tuning`), une ligne qui demande son
instrument à la banque reste sur les pas égaux du clavier, comme la banque,
quoi qui la joue à la fin : l'instrument, celui nommé après `or`, ou le
synthétiseur de la ligne. Un morceau n'est pas dans un accordage là où il y
a une banque et dans un autre là où il n'y en a pas. Une ligne à qui l'on
donne l'un des instruments du moteur suit l'accordage du morceau.

L'égaliseur est aussi celui du bloc : `eq` et `eq_gain` montent ou creusent
une cloche dans ce que sonne l'instrument, comme dans un synthétiseur. Une
voix enregistrée qui est terne s'ouvre ainsi.

Le reste appartient au synthétiseur et ne fait rien à un instrument : le
filtre, l'onde, la voyelle, l'oscillateur lent, la saturation, `crush`,
`downsample` et le chorus.
L'écho à bande est celui des machines : une ligne sur un instrument n'y est
pas. Un glissé, `~`, est joué comme une note ordinaire. Et l'instrument est
choisi pour tout le morceau : enregistré pendant la lecture, un changement
d'instrument est refusé, comme un changement des parties, et il faut
relancer le morceau pour l'entendre.

### Des accords sur une ligne

Un synthétiseur joue une note à la fois. Un instrument en tient plusieurs,
et une ligne qu'il joue peut écrire un accord comme le font les cordes et la
nappe, ses notes entre crochets puis sa durée :

```piece
format 1
tempo 60

[sound lead]
instrument sampled piano or piano

[sound bass]
instrument sampled piano or piano
length 1

[only]
bars 2
lead: [f4 a4]:8 [e4 g4]:8 | [d4 f4]:8 [d4 f4]:8? |
bass: [f2 c4]:8 [c3 c4]:8 | [d3 a3]:8 [bb2 bb3]:8 |
```

Les deux mains d'un piano, chacune sur une ligne : quatre voix en deux
lignes.

- Un accord tient jusqu'à six notes, chacune écrite une fois. Elles sont
  frappées ensemble, et chacune est une note de la ligne comme une autre :
  `uneven` et `loose` les déplacent une par une, comme le fait une main.
- Une marque de force suit l'accord et vaut pour tout l'accord :
  `[d4 f4]:8?`. Une voix à faire ressortir s'écrit sur une autre ligne.
- Notes et accords se mêlent sur une ligne : `g4:4 [b3 d4 g4]:12`.
- Un `~` ne se met pas devant un accord.
- Un accord est refusé sur une ligne que joue un synthétiseur, ou qu'il
  jouerait là où il n'y a pas de banque. La ligne nomme un instrument du
  moteur, ou un instrument échantillonné et ce qui le remplace, comme dans
  `instrument sampled piano or piano`. C'est sur la nappe et sur les cordes
  qu'un synthétiseur joue des accords, et sur une
  [ligne propre au morceau](#des-lignes-propres-au-morceau), qui a
  quelques notes à elle : un instrument échantillonné sur une telle ligne
  n'a pas besoin de `or`, et ses accords retombent sur le synthétiseur de
  la ligne là où il n'y a pas de banque.

### Les cordes sur un instrument

Les accords des cordes sont ceux de la machine à cordes, sauf si leur bloc
de son nomme un instrument comme le fait celui d'une ligne. Les accords
s'écrivent comme avant, sur la piste `strings` ; seul ce qui les fait
sonner change.

```text
[sound strings]
instrument sampled choir or ensemble
strike 0.8
level 0.6
```

- Chaque accord est frappé d'un coup et tenu aussi longtemps qu'il est
  écrit, là où la machine à cordes en tient un jusqu'au suivant. Un silence
  le lâche.
- `level`, `strike` et `reverb` sont ce qu'ils sont pour une ligne : sans
  `strike`, le niveau est la force avec laquelle les accords sont joués,
  et avec lui c'est leur place dans le mixage. Des courbes les déplacent,
  comme dans `strings.level: 0.2 > 1`.
- Au même `level`, un instrument se tient à peu près là où se tenait la
  machine à cordes : un niveau que le morceau donne déjà à ses cordes, ou
  déplace par une courbe, veut toujours dire ce qu'il voulait dire. Donnez
  un `strike` au bloc et laissez son niveau comme il était.
- `eq` et `eq_gain` sont leur égaliseur, quoi qui les joue.
- `tone`, `vowel`, le phaser et la part d'écho sont ceux de la machine à
  cordes, et ne font rien à un instrument.
- Sans banque, les accords reviennent à l'instrument nommé après `or`, et
  si aucun n'est nommé à la machine à cordes, réglée comme son bloc la
  règle.
- Cela ne prend aucune des cinq lignes : un morceau dont toutes les lignes
  sont prises a quand même ses accords sur un instrument.

La nappe reste celle d'un synthétiseur, et de lui seul.

### La pédale

La pédale d'un piano lève ses étouffoirs : une note continue de sonner une
fois sa touche relâchée, jusqu'à ce que la pédale remonte. Une section
l'écrit comme une piste à elle, `pedal`, en tenues : `ped` et une durée,
c'est la pédale enfoncée pendant ce temps, et un silence, la pédale levée.

```piece
format 1
tempo 66

[sound lead]
instrument sampled piano or piano

[sound bass]
instrument sampled piano or piano
length 1

[only]
bars 2
lead:  b4:6 a4:2 g4:4 d5:4 | d5:4 a4:8 -:4 |
bass:  g2:2 d3:2 g3:2 b3:2 d4:2 b3:2 g3:2 d3:2 | d3:2 f#3:2 a3:2 d4:2 f#4:2 d4:2 a3:2 f#3:2 |
pedal: ped:16 | ped:12 -:4 |
```

La main gauche est une ligne de croches, et la pédale les tient pendant la
mesure. Dans la seconde mesure la main droite joue une seconde voix sous une
note que la pédale tient, et la pédale remonte pour le dernier temps.

| Écrit | Sens |
| --- | --- |
| `ped:16` | la pédale enfoncée pendant une mesure |
| `ped:8 ped:8` | un changement de pédale à la demi-mesure : ce qui sonnait s'arrête, et ce qui est frappé là est tenu |
| `-:4` | la pédale levée pendant un temps |
| `pedal: ped:16`, et rien d'autre | la pédale changée à chaque mesure de la section : une piste courte se répète |

- Tant que la pédale est enfoncée, une note dont la touche est relâchée
  continue de sonner comme le fait sa corde. Elle est étouffée quand la
  pédale remonte, comme elle l'est sans pédale quand sa touche est
  relâchée. Une note relâchée au moment même où la pédale change n'est pas
  reprise par la suivante.
- C'est une piste comme les autres : comptée en pas et en parts de pas,
  vérifiée par les barres de mesure, reprise avec `like` et `as` et laissée
  de côté avec `without`. Elle a une seule version : un `or:` est refusé.
- Elle vaut pour ce qui a une pédale : le `piano` du moteur, les pianos et
  les pianos électriques d'une banque, et `keys`. Une ligne sur un
  synthétiseur ou sur un autre instrument ne l'entend pas, ni les cordes,
  la nappe, la batterie et les parties générées.
- Elle ne dépasse pas sa section : elle remonte là où la section finit.
- Elle tombe sur le pas : `late`, `loose` et `uneven` ne la déplacent pas.
- Sur le `piano` du moteur, les cordes qui n'ont pas été frappées
  répondent à celles qui l'ont été tant que la pédale est enfoncée, comme
  celles d'un piano dont les étouffoirs sont levés : doucement, et elles
  se taisent là où la pédale change ou remonte. Le piano d'une banque et
  `keys` laissent sonner leurs notes et ne font rien d'autre. Il n'y a pas
  de demi-pédale.

### Un enregistrement venu de l'extérieur

Une ligne peut aussi recevoir un enregistrement que le moteur n'a pas
fait : un rythme pris à un disque, un mot, un bruit. Le morceau l'appelle
par un nom à lui, et ne dit pas où il se trouve :

```text
[sound sequence]
instrument recording break
```

Qui joue le morceau donne le fichier qui porte ce nom, comme on donne une
banque : `--recording break=FICHIER.wav` pour `play` et pour `render`, une
fois par enregistrement du morceau. Un nom est un seul mot de lettres sans
accent, de chiffres, de tirets et de tirets bas, vingt-quatre au plus. Le
fichier est un WAV en PCM 16 bits, à n'importe quelle fréquence. Deux
canaux sont réduits à un seul, et il s'entend au milieu.

**Un morceau se joue quand même sans lui.** Rien du moteur ne peut
remplacer un son venu de l'extérieur : une ligne dont l'enregistrement n'a
pas été donné se tait, le reste du morceau se joue comme il est écrit, et
l'exemple `play` dit au départ quelle ligne se tait et quoi lui passer. Le
fichier du morceau se lit de toute façon, avec ou sans ses
enregistrements.

Les notes de la ligne disent comment l'enregistrement est joué.

- **La note est l'allure.** Le do du milieu, `c4`, lit l'enregistrement
  tel qu'il a été fait. Une note au-dessus le lit plus vite, donc plus
  haut : `c5` deux fois plus vite, et en moitié moins de temps. Une note
  en dessous le lit plus lentement et plus bas. L'accord du morceau ne le
  déplace pas.
- **Sa durée le coupe.** Une note sonne pendant toute sa durée écrite, là
  où une séquence laissée à elle-même est détachée, et elle s'est
  éteinte quand elle finit, pour que rien de la suite de l'enregistrement
  ne s'entende sous la note suivante : `release` est le temps qu'elle met
  à s'éteindre, un centième de seconde au moins. `length` la raccourcit,
  comme pour toute ligne. Un enregistrement qui finit avant sa note
  finit, simplement.
- **`from` dit où elle le prend**, en secondes depuis le début de
  l'enregistrement, 0 sauf indication. Chaque note le reprend là. Une
  note qui commence à l'intérieur de l'enregistrement entre pendant
  l'`attack` de la ligne, un millième de seconde au moins : une coupe
  franche claque partout où le son n'est pas au repos. Gardez-la aussi
  courte là où la coupe tombe sur un coup, qu'une plus longue émousserait.
  Une note qui commence là où commence l'enregistrement est ce qui a été
  fait.

`from` est un nombre, et une courbe le déplace. Une note prend la courbe
là où elle commence : `sequence.from: 0.6 > 5.4` sous seize notes fait
commencer chacune un seizième du chemin plus loin dans l'enregistrement
que la précédente, et une courbe qui descend joue ces tranches la dernière
d'abord. Aucune note ne commence à la fin d'une section, là où finit une
courbe : la dernière de seize est aux quinze seizièmes du chemin.

```text
[sound sequence]
instrument recording break
from 0.6
attack 0.001
release 0.01

[again]
bars 2
sequence: c4:8 c4:8 | c4:4 c4:4 c4:2 c4:2 c4 c4 c4 c4 |
```

`level` est son niveau : à 1, une note de force ordinaire joue
l'enregistrement aussi fort qu'il a été fait, et une note marquée `!` ou
`?` le joue plus fort ou plus doucement, sans plus de brillance. Un
enregistrement n'a pas de dureté : un `strike` ne fait que le monter ou
le baisser, comme `level`. `reverb` est sa part de réverbération, un
`cloud` posé à côté de lui est fait de grains de l'enregistrement, et
`vibrato` fait onduler son allure comme celle d'une bande ; sur un
soliste, qui en a un sauf indication, écrivez `vibrato 0`. Il passe par
ce par quoi passe tout le morceau avant de sortir.

**Les tranches.** `slices` coupe l'enregistrement en autant de parts
égales, de l'endroit où ses notes le prennent, que dit `from`, jusqu'à
sa fin. La note est alors la tranche, et non plus l'allure : `c4` est la
première, `c#4` la deuxième, chaque demi-ton au-dessus la suivante, et
chacune se lit telle qu'elle a été faite. Une note qui ne nomme aucune
tranche, sous `c4` ou après la dernière, se tait. Une note plus longue
que sa tranche continue dans la suivante. Deux mesures coupées en seize
sont seize croches, à écrire dans n'importe quel ordre :

```text
[sound sequence]
instrument recording break
from 0.6
slices 16

[beat]
bars 2
sequence: c4:2 c4:2 d4:2 c#4:2 f4:2 d#4:2 d4:2 d#5:2 | c4:2 c#5:2 bb4:2 a4:2 c4:2 c4:2 d5:2 d#5:2 |
```

**À l'envers.** Un `~` devant une note, qui sur un synthétiseur est un
glissé, lit l'enregistrement à l'envers pour cette note : le passage
qu'elle aurait lu à l'endroit, son dernier instant d'abord. `~d4:2` est
la troisième tranche retournée, et `~c4:32` deux mesures depuis leur fin.
Elle entre pendant l'`attack` de la ligne, comme toute note qui commence
à l'intérieur d'un enregistrement.

Un [accord](#des-accords-sur-une-ligne) sur une telle ligne lit
l'enregistrement à autant d'allures à la fois, ou autant de tranches, et
la [pédale](#la-pédale) ne lui fait rien.

Un enregistrement n'a pas de tempo que le moteur connaisse : fait au
tempo du morceau, il tombe sur ses mesures, et sinon non.
`crates/ambient/examples/scores/recording-break.txt` joue deux mesures de la batterie du
moteur, rendues dans un fichier, de chacune de ces façons, et
`recording-slices.txt` les coupe en tranches et en retourne certaines.

### Une ligne à travers une voix enregistrée

Une ligne de synthétiseur peut être entendue à travers une voix qu'on a
enregistrée : la ligne donne la hauteur et la voix l'articulation, si
bien que les notes de la ligne disent ce que la voix a dit. C'est un
vocodeur. La voix n'a pas besoin de chanter, ni d'être juste : rien de sa
hauteur n'est gardé, seulement où était sa bouche, et quand elle se
taisait.

Le bloc de son de la ligne nomme l'enregistrement, comme le fait une
ligne qui en joue un, par un nom propre au morceau :

```text
[sound lead]
wave saw
voices 7
detune 22
spoken recording lala
from 2

[break]
bars 8
lead: e4:4 g4:4 a4:8 | a4:2 g4:2 e4:4 d4:8 | …
lead.vocoder: 1 > 1
```

Son fichier se donne de la même façon : `--recording lala=FICHIER.wav`
à `play` et à `render`, un WAV en PCM 16 bits. `spoken off` retire la
voix à une seconde ligne, qui a celle de sa première sauf indication
contraire.

[Une ligne que le morceau déclare](#des-lignes-propres-au-morceau) nomme
sa voix dans son propre bloc, `[line choir]`, et sa courbe par son
propre nom, `choir.vocoder: 1 > 1`. Déclarée `like pad`, ce sont des
accords que dit la voix.

**Un morceau se joue quand même sans lui.** Une ligne dont la voix n'a
pas été donnée sonne comme elle est écrite, quoi que dise son `vocoder`,
et l'exemple `play` le dit au départ, avec ce qu'il faut lui passer.

- **`vocoder` est la part de la ligne que prend la voix**, 0 sauf
  indication contraire : un morceau nomme sa voix une fois, et une
  section qui la veut écrit une courbe, `lead.vocoder: 1 > 1` pour l'y
  tenir, `0 > 1` pour la faire entrer. À 1 la ligne se tait partout où
  la voix se tait ; entre les deux, ce qui reste de la ligne écrite
  tient dessous.
- **La voix part avec la section**, à `from` secondes dans son fichier,
  et repart de là chaque fois qu'une section commence : une section qui
  revient la redit. Une prise dite sur un décompte et les mesures d'un
  passage est un seul trait de son, fait contre ces mesures, et c'est
  la section qui a des mesures : écrivez les notes du passage dans une
  section aussi longue que la prise, et réglez `from` sur l'endroit du
  fichier où commence sa première mesure. Une courbe donne à une section
  un autre endroit du même fichier, `lead.from: 18 > 18` : écrivez deux
  fois la même valeur, car un endroit qui bouge lit la voix à une autre
  allure que celle où elle a été faite. Une voix qui finit avant sa
  section laisse la ligne muette.
- **La ligne doit être brillante et tenue.** La voix ne peut que garder
  ou retirer ce que la ligne a : une dent de scie, ou un mur de dents de
  scie avec `voices 7`, a tous les harmoniques à donner, là où une
  sinusoïde en a un et ne dit rien. Ouvrez son `cutoff`, et liez ses
  notes, avec `length 1` : les silences sont alors ceux de la voix.
- **Le niveau auquel la prise a été faite ne compte pas.** Elle est
  ramenée à un même niveau là où elle parle avant d'être suivie, et la
  ligne à travers une voyelle ouverte est à peu près aussi forte que la
  ligne écrite.

`bands`, `follow` et `consonants` sont dans le [tableau](#les-sons) plus
haut. La voix vient avant le reste du son : ce qui use la ligne, son
`level`, sa place, son chorus, son écho et sa part de réverbération sont
ceux de la ligne que la voix a façonnée.

Le moteur ne lit aucun tempo dans un enregistrement : une voix dite au
tempo du morceau tombe sur ses mesures, et sinon non.
`sketches/vocoder.txt` joue une phrase telle qu'écrite, à travers
une voix, à moitié à travers elle, puis en peu de bandes, en beaucoup,
et suivie lentement. Sa voix est celle du moteur, un synthétiseur à
travers une bouche, rendue dans un fichier par `vocoder-voice.txt`.

## Les courbes

Une courbe fait bouger un réglage pendant une section au lieu de le laisser
fixe : un filtre qui s'ouvre sur huit mesures, un niveau qui monte, un vent
qui retombe. Ce mouvement lent est l'essentiel de ce qui fait vivre une
musique tenue.

Une courbe s'écrit dans une section : le réglage qu'elle déplace, puis les
valeurs par lesquelles il passe.

```text
sequence.cutoff: 300 > 900
strings.level: 0 > 1 > 0.6
wind: 0.9 > 0.2
```

- **Ce qu'elle déplace** est une machine et un de ses réglages, reliés par
  un point : n'importe quel réglage d'un bloc `[sound …]`, comme
  `lead.cutoff`, `bass.level`, `strings.tone` ou `drums.level`, ou d'un
  bloc `[line …]`, sous le nom de la ligne. `wind`
  seul déplace le vent de la section, `tempo` son
  [tempo](#un-tempo-qui-bouge), `dull` et `thin` ce à travers quoi
  [tout le morceau s'entend](#tout-le-morceau-assourdi-ou-aminci), et
  `room` et `echoes` ce qui lui [revient](#la-salle-et-les-échos-coupés).
  `intensity` et `density` déplacent l'humeur d'un morceau qui a des
  boucles ou un groupe : voir [Un long morceau](#un-long-morceau).
- **Où elle va** : deux valeurs ou plus, séparées par `>`. La première est
  celle du début de la section, la dernière celle de la fin, et le réglage
  va de l'une à l'autre en ligne droite.
- **Au-delà de deux valeurs**, elles sont réparties régulièrement sur la
  section. Avec trois, celle du milieu est atteinte à mi-parcours. Pour
  tenir une valeur avant de bouger, écrivez-la deux fois : `300 > 300 > 900`
  reste à 300 pendant la première moitié et s'ouvre pendant la seconde.

Chaque valeur doit rester dans les bornes du réglage, et une section a au
plus une courbe par réglage.

Une courbe ne vaut que pour sa section. Dans une section qui n'a pas de
courbe pour un réglage, celui-ci retrouve la valeur que lui donne son bloc
`[sound …]`, ou sa valeur par défaut. Un filtre laissé grand ouvert à la fin
d'une section se referme donc d'un coup au début de la suivante, sauf si
celle-ci commence une courbe là où la précédente s'est arrêtée :

```piece
format 1
title Opening
tempo 100

[sound sequence]
cutoff 500

[rise]
bars 8
strings: [d3 a3 d4 f4]:64 [bb2 f3 bb3 d4]:64
sequence: d4:2 a4:2 d5:2 a4:2 f4:2 a4:2 d5:2 a4:2
sequence.cutoff: 300 > 1500
strings.level: 0.3 > 1
wind: 0.8 > 0.2

[fall]
bars 8
strings: [g2 d3 g3 bb3]:64 [a2 e3 a3 c#4]:64
sequence: g3:2 d4:2 g4:2 d4:2 bb3:2 d4:2 g4:2 d4:2
sequence.cutoff: 1500 > 500
```

Ici le filtre s'ouvre pendant la première section et se referme pendant la
seconde, pour finir sur le 500 que lui donne son bloc de son : rien ne saute
quand le morceau recommence.

Un niveau fixé par une courbe remplace celui du bloc de son pour la
section : il ne le multiplie pas.

### Tout le morceau, assourdi ou aminci

Deux courbes n'ont pas de machine devant elles, et valent pour tout ce que
le morceau fait sonner à la fois, sa salle et son écho compris : un passage
entendu comme de la pièce d'à côté, ou comme au téléphone, puis laissé
s'ouvrir.

```text
[far]
bars 4
dull: 400 > 400 > 20000
thin: 500 > 20
```

- `dull` est la fréquence, en hertz, au-dessus de laquelle le morceau est
  retiré, de 100 à 20000. À 20000, rien ne l'est.
- `thin` est celle en dessous de laquelle il est retiré, de 20 à 8000. À
  20, rien ne l'est.

Les deux ensemble laissent ce qui se trouve entre elles. Chacune est
douce, sans bosse là où elle coupe. Une section qui n'a pas de telle
courbe entend le morceau entier, quoi qu'ait fait la section d'avant : le
filtre lâche en quelques centièmes de seconde, et le changement est un
balayage rapide, pas un clic. Pour en tenir une immobile pendant une
section, écrivez sa valeur deux fois : `dull: 800 > 800`.

### La salle et les échos, coupés

Deux autres courbes n'ont pas de machine devant elles. Elles disent
combien revient au morceau de sa réverbération et de ses échos, celui de
la bande et celui de chaque synthétiseur, de 1, tout et par défaut, à 0,
rien :

```text
[stop]
bars 1
room: 0 > 0
echoes: 0 > 0
```

Ce que chaque son y envoie ne change pas : elles coupent ce qui en
revient, queues comprises, pour tout le morceau à la fois. Une mesure
avec les deux à 0, c'est le groupe tout près et sec, là où la mesure
d'avant résonnait ; une courbe de 0 à 1 laisse revenir la salle. Le
changement prend quelques millièmes de seconde, et ne claque pas.

Coupée, la salle continue sans s'entendre : rendue, elle est ce qu'elle
aurait été. Les échos aussi, mais ce qu'ils auraient envoyé à la salle
pendant qu'ils étaient coupés n'a pas été envoyé. Une section qui n'a
pas de telle courbe entend tout des deux.

### Ce qui vient d'être entendu, redit

Une section peut redire une tranche de ce qui vient d'être entendu : tout
le morceau tel qu'il a sonné, et non l'une de ses pistes. Elle l'écrit
comme une piste à elle, `again`, en tenues : `x` et une durée redit autant
de pas, et un silence, c'est le morceau qui continue.

```text
[fill]
bars 1
kick:  x...x...x...x...
again: -:8 x:4 x:2 x:2
```

- La première tenue d'une suite redit les pas qui la précèdent : `x:4` sur
  le troisième temps, c'est le deuxième temps redit.
- Une tenue qui en suit une autre sans intervalle redit le début de cette
  même tranche, pour sa propre durée : `x:2 x:2` ensuite, c'est la première
  moitié de ce temps, deux fois. De plus en plus court, une tranche
  bégaie.
- Une tenue plus longue que sa tranche la redit en boucle.
- Le morceau continue dessous, sans s'entendre, et quand la redite est
  finie il est là où il aurait été : rien n'est en retard.

Ce qui est redit est ce qui a été entendu, salle et écho compris, et le
passage dans une tranche et hors d'elle est adouci sur un millième de
seconde environ, pour qu'il ne claque pas. Une tranche dure quatre
secondes au plus. La piste se répète comme toute piste, n'a qu'une
version, et ne prend ni `!` ni `?`.

### Un tempo qui bouge

`tempo` est une courbe comme les autres. C'est ainsi qu'un morceau
s'élargit avant son dernier accord, ou presse vers ce qui suit :

```text
[close]
bars 4
tempo: 104 > 104 > 80
```

La section commence à 104 battements par minute, y reste pendant sa
première moitié et a ralenti jusqu'à 80 à sa fin. Chaque valeur est un
tempo, de 20 à 300.

Le tempo se lit pas à pas : chaque pas dure ce que dure une double croche
au tempo que la courbe a atteint. Une mesure qui ralentit est plus longue
que la précédente, et une note tenue à travers elle dure autant que les
pas pour lesquels elle est écrite. Ce qui se compte en pas ralentit ou
presse avec lui : la batterie, un swing, la durée de l'écho et un
oscillateur lent dont l'allure est un `turn`. L'écho à bande suit comme
le fait une bande : ses répétitions changent un peu de hauteur pendant
que sa durée change.

Une section dont le tempo bouge commence à la première valeur de sa
courbe, et ne dit son tempo que de cette façon : une ligne `tempo` écrite
après la courbe est refusée. Reprise par `like`, la courbe vient avec la
section, et une ligne `tempo` ou une autre courbe prend sa place. La
section suivante commence à son propre tempo : pour continuer là où une
courbe s'est arrêtée, donnez-lui ce tempo.

## Les morceaux générés

Un morceau n'est pas forcément écrit note par note. Un morceau *généré* dit
qui joue, dans quel registre et pendant combien de temps, et le moteur
trouve les notes. C'est la méthode des boucles de bande de « Music for
Airports », de Brian Eno : chaque boucle contient un peu de musique et un
long silence, aucune n'a la même longueur, si bien qu'elles ne se retrouvent
jamais deux fois dans la même position, et l'harmonie dérive sous elles une
note à la fois. Un tel morceau n'a ni tempo, ni sections, ni fin.

Le style ambient que le moteur joue quand on ne lui donne aucun morceau est
lui-même un fichier de ce genre, [`styles/ambient.txt`](../styles/ambient.txt) :
copiez-le et changez un nombre pour entendre ce que ce nombre fait.

```piece
format 1
title Still water

# Long notes in the middle of the keyboard.
[part body]
loops 5
register c3 c6
notes consonant
level 0.14
loop 22 41
hold 2.5 6
attack 0.6 1.3
release 1.5 2.6

# Slow snippets of melody, three or four notes each.
[part phrase]
loops 2
figure phrase 3 4
contour wander
spacing 1.4 2.8
register c4 c6
level 0.11
shyness 0.3
loop 29 47
hold 0.9 1.8
attack 0.15 0.35
release 1.2 2

# The root, an octave under it, and its fifth.
[drone]
layer -12 2 0.1
layer 0 3 0.12
layer 7 4 0.07
```

Un morceau généré est fait de blocs `[part NOM]` et, le plus souvent, d'un
bloc `[drone]`. Sans rien d'autre, il n'a ni tempo ni sections ; il peut
aussi porter des sections écrites, ce qui est décrit
[plus bas](#des-boucles-à-côté-de-sections-écrites).

Chaque boucle d'une partie est tirée une fois, au départ du morceau : sa
longueur, sa note ou sa phrase, sa place entre la gauche et la droite. Quand
un réglage prend deux nombres, ce sont la plus petite et la plus grande
valeur qu'une boucle peut recevoir, la plus petite d'abord ; un seul nombre
donne cette valeur à toutes les boucles.

| Ligne d'une partie | Sens | Si elle manque |
| --- | --- | --- |
| `loops 5` | le nombre de boucles de la partie, de 1 à 32 | obligatoire |
| `register c3 c6` | la note la plus basse et la plus haute données aux boucles, à une octave d'écart au moins. Une boucle joue ensuite la note la plus proche de la sienne que l'harmonie permet, qui peut en sortir de six demi-tons au plus | obligatoire |
| `loop 22 41` | la longueur d'une boucle, en secondes | obligatoire |
| `hold 2.5 6` | la durée pendant laquelle une note est tenue, en secondes | obligatoire |
| `notes consonant` | `consonant` : les notes de la gamme qui ne frottent jamais ; `colour` : les deux qui apportent de la tension | `consonant` |
| `level 0.14` | le niveau, de 0 à 1 | 0.1 |
| `shyness 0.3` | la facilité avec laquelle la partie se tait quand le morceau est clairsemé ; 0 joue presque toujours, 1 seulement quand il est plein | 0 |
| `attack 0.6 1.3` | le temps que met une note à monter, en secondes | 0.6 1.3 |
| `release 1.5 2.6` | la vitesse à laquelle une note s'éteint une fois lâchée, en secondes | 1.5 2.6 |
| `figure phrase 3 4` | ce que contient une boucle : `note`, une seule note, ou `phrase` suivi de son plus petit et de son plus grand nombre de notes, de 2 à 8 | `note` |
| `spacing 1.4 2.8` | le temps entre deux notes d'une phrase, en secondes | obligatoire pour une phrase |
| `contour wander` | la forme d'une phrase : `wander` avance par petits pas, `arpeggio` monte ou descend l'accord | `wander` |
| `grid 4` | à côté de sections écrites seulement : les pas qu'une note attend avant de commencer, de 1 à 64. `4` pose chaque note sur un temps, `2` sur un demi-temps | aucune : la boucle est libre |
| `instrument flute` | ce sur quoi la partie est jouée : l'un des quinze instruments ci-dessous, ou `sampled` et le nom d'un instrument enregistré | `pad` |
| `squeeze -30 3` | un compresseur sur la partie entière : ce qui passe le premier nombre, un niveau en décibels de -60 à 0, en ressort autant de fois moins au-dessus que le dit le second, de 1 à 20. Il égalise les notes d'un instrument enregistré, ou deux boucles dont l'une joue plus bas que l'autre. Un troisième nombre rend à la partie autant de décibels, de 0 à 24, une fois égalisée. L'exemple `check` dit où chaque partie se situe dans ces décibels | aucun : la partie est laissée comme elle est jouée |
| `touch 0.3` | l'inégalité de la frappe : chaque note est plus douce ou plus ferme que le niveau de la partie, d'au plus cette part, au hasard, de 0 à 0,9. Sur un instrument enregistré une note plus douce est aussi plus sombre, comme sous une main | 0 : toutes les notes sont frappées de même |

**Les instruments.** Une partie joue un instrument, nommé par sa ligne
`instrument`. Les six premiers sont fabriqués par le moteur pour la partie ;
les autres sont des musiciens qui existent ailleurs dans le moteur, à qui la
partie confie ses notes :

| Instrument | Ce que c'est | Bon pour |
| --- | --- | --- |
| `pad` | un son doux dont la couleur s'ouvre lentement pendant que la note est tenue. Par défaut | le corps d'un morceau |
| `strings` | des cordes frottées : tous les harmoniques présents et mouvants, avec un léger vibrato | les notes longues, graves et médium |
| `flute` | un son presque pur, avec du souffle et un vibrato lent | les phrases lentes, dans l'aigu |
| `reed` | un son creux, comme une clarinette ou un jeu d'orgue tenu | une seconde voix sous les autres |
| `glass` | un verre frappé ou une petite cloche : un son pur sous des partiels brillants qui ne sont pas accordés avec lui | un éclat, tout en haut |
| `pluck` | une corde pincée, harpe ou kalimba : brillante d'abord, puis sombre | les phrases et les arpèges |
| `keys` | le piano électrique du style lofi, un enregistrement | les phrases ; tout ce qui est frappé et chaud |
| `piano` | un piano à queue : mesuré note par note sur un enregistrement et joué depuis la table de ses partiels, sans aucun enregistrement dedans | ce qui s'écrit pour un piano : des phrases, des notes graves et lentes, un accord égrené |
| `ensemble` | la machine à cordes des morceaux écrits : large et un peu granuleuse | un corps plus granuleux que `strings` |
| `sequence`, `bass`, `lead` | les trois synthétiseurs des morceaux écrits, chacun avec le son que le morceau lui donne dans son bloc `[sound]` | une ligne pincée, une voix grave, une voix qui chante |
| `polysynth` | la nappe des morceaux écrits, le synthétiseur qui joue des accords, tel que `[sound pad]` le règle. Ce n'est pas `pad`, qui est le son doux ci-dessus | un corps fait de plusieurs oscillateurs par note, lent à venir et à partir ; ce que le morceau fait de sa nappe |
| `marimba` | des lames de bois sous une mailloche douce : une note ronde, vite éteinte | les phrases et les arpèges qui ont une pulsation |
| `vibes` | des lames de métal : l'accord du marimba, qui résonne longtemps | les phrases lentes ; un éclat plus grave que `glass` |
| `kalimba` | une lame pincée du pouce sur une petite caisse : une note claire sous un pépiement aigu | les figures courtes, dans le médium et l'aigu |
| `bowl` | un bol chantant : des partiels désaccordés entre eux, chacun battant lentement | une note de temps en temps, grave ou médium, qu'on laisse résonner |
| `tom` | un tom : une peau sous une baguette. La note est le fût, grave ou aigu | un roulement en fin de mesure ; une pulsation grave |
| `tom-taut` | la même peau tendue par le coup : elle part un peu au-dessus de sa hauteur et y redescend | de même, avec plus de frappe |
| `tom-deep` | une peau grave qui tombe de loin, comme les boîtes à rythmes des années 1980 faisaient les leurs | un roulement fait pour être entendu |
| `snare` | une caisse claire : une petite peau sur des fils qui grésillent après le coup | un contretemps avec sa propre salle ; un roulement |
| `snare-deep` | la même caisse plus profonde : elle résonne plus longtemps, ses fils plus lâches et plus sombres | un contretemps qui remplit la mesure |
| `cymbal` | une cymbale : du métal comme le faisaient les boîtes à rythmes des années 1980, réglé sur des cymbales enregistrées, brillant à la frappe et plus sombre à mesure qu'il s'éteint. Écrite longue c'est un crash | un crash sur le premier temps, avec sa propre salle |
| `cymbal-wash` | un souffle de bruit sombre : une cymbale entendue de loin | un souffle derrière le reste |
| `hat` | une charleston fermée : le métal de la cymbale pris plus haut, court, réglé sur une charleston enregistrée | une charleston plus fine que celle d'une grille, avec ses accents et son propre niveau |

`glass` et `pluck` sont **frappés** : la note part d'un coup et s'éteint
d'elle-même. Pour eux, `hold` est la durée pendant laquelle la note
résonne, et `attack` ne sert pas. Les autres sont **tenus** : la note monte
pendant son `attack`, dure son `hold`, et s'efface pendant son `release`.
`keys` est frappé lui aussi, mais une note enregistrée a sa propre durée :
`hold` est le temps pendant lequel la touche reste enfoncée. Il en va de
même pour `piano` : sa note s'éteint comme une corde, et elle est étouffée
quand la touche est relâchée. Une partie plus forte le frappe plus fort, ce
qui est plus brillant et pas seulement plus fort, jusqu'au coup le plus dur
qu'une touche puisse recevoir : au-dessus d'un coup ferme une note gagne
bien plus dans ses partiels aigus que dans les premiers, comme sur le piano
où il a été mesuré.

`marimba`, `vibes`, `kalimba` et `bowl` sont frappés eux aussi, et faits
autrement : chacun est les quelques fréquences auxquelles sa lame ou son
bol résonne, réveillées par un coup. `hold` est la durée pendant laquelle
une note résonne, dont le bois prend peu et un bol beaucoup ; les notes
graves résonnent plus longtemps que les aiguës. Une partie plus forte est
frappée plus fort, ce qui est plus brillant et pas seulement plus fort. Ils
prennent `brightness` ; `breath` et `vibrato` ne leur font rien.

`tom`, `tom-taut` et `tom-deep` sont faits de la même façon, des modes
d'une peau ronde, qui ne sont pas des harmoniques : un tambour a une
hauteur qu'on peut fredonner, et la note écrite est cette hauteur, si bien
qu'une ligne de notes est une rangée de toms, `e2` un tom basse et `f3` un
tom aigu. Une peau frappée est tendue par le coup : `tom-taut` part un
huitième au-dessus de sa hauteur au plus et `tom-deep` moitié plus haut,
chacun redescendant en un vingtième de seconde, de plus loin pour un coup
plus fort. Sur une ligne écrite, un tom est à part des trois fûts des
grilles : il a son propre niveau et sa propre part de réverbération.

`snare`, `snare-deep` et `cymbal-wash` ajoutent aux modes un bruit qui
dure après le coup : les fils sous une caisse claire, qui grésillent plus
longtemps que sa peau ne résonne, et un souffle. `cymbal` et `hat` n'ont
aucun mode et presque pas de bruit : les modes d'une plaque sont trop
nombreux et trop serrés pour être faits un à un, et le bruit seul
s'entend comme un souffle. Ce sont six ondes carrées à des rapports
qu'aucun accord ne choisirait, multipliées deux à deux, avec un aigu qui
retombe à mesure que le son s'éteint. Une cymbale garde ce qui est
au-dessus de 2,5 kHz, une charleston ce qui est au-dessus de 6 kHz : une
charleston n'est pas une cymbale écrite courte, qui est plus sombre
qu'elle et trop vite éteinte. La couleur de chacune et la vitesse de sa
chute sont réglées sur des enregistrements, la cymbale pour une note de
deux mesures.

La note écrite règle toujours la hauteur, de la peau ou du métal : `f#3`
est une caisse claire de taille courante, `a3` une cymbale et `c4` une
charleston. La durée écrite d'une note est le temps qu'elle résonne,
comme pour tout instrument frappé, et pour une cymbale c'est l'essentiel.
Une charleston est aussi courte qu'elle peut l'être pour toute note de
moins d'un cinquième de seconde, et résonne davantage écrite plus longue.
Pour une cymbale qui ne fait qu'ouvrir une section, le `crash` des
grilles ne prend aucune ligne ; c'est un souffle de bruit, pas ce métal.
Ces instruments servent à ce qu'une grille ne peut pas écrire. Une caisse
claire sur sa propre ligne peut être loin dans la salle pendant que la
grosse caisse de la grille reste sèche, et elle peut rouler, en notes
plus courtes qu'un pas, là où une grille a un coup par pas.

Une partie peut régler son instrument, par trois lignes à elle :

| Ligne d'une partie | Sens | Si elle manque |
| --- | --- | --- |
| `brightness 0.5` | la brillance de l'instrument, de 0 à 2 : en dessous de 1 plus sombre, au-dessus plus brillant | 1, l'instrument tel qu'il est fait |
| `breath 1.5` | la part de souffle, d'archet ou de maillet qu'on entend, de 0 à 2 | 1 |
| `vibrato 8 5.5` | un vibrato propre à la partie : sa profondeur en cents, de 0 à 50, et si on veut sa vitesse en hertz, de 0,5 à 12. `vibrato 0` le retire | celui de l'instrument : la flûte et les cordes en ont un |

Les musiciens les prennent aussi, chacun à sa façon. `brightness` monte ou
baisse ce que `keys`, `piano` et `ensemble` ont au-dessus de 800 Hz, et
ouvre ou ferme le filtre d'un synthétiseur. `vibrato` fait onduler la
hauteur de `keys` et d'`ensemble`, et ne fait rien à `piano` ; sur un
synthétiseur il remplace celui du son, et sa vitesse reste celle du
synthétiseur. `breath` ne vaut que pour les six premiers.

Un synthétiseur joué par une partie est celui du morceau : écrivez un bloc
`[sound lead]` pour le façonner, comme pour une piste écrite. Il fait
entendre jusqu'à quatre notes de la partie à la fois.

Quel que soit son instrument, une partie est placée autour de l'auditeur
pour l'écoute au casque.

**Les instruments échantillonnés.** Une partie peut aussi être jouée sur un
vrai instrument, enregistré : `instrument sampled cello`. Les
enregistrements viennent d'une *SoundFont*, une banque d'instruments dans un
fichier à part (`.sf2`), que le moteur ne fournit pas : on lui en donne une
au moment de jouer, par `--soundfont FICHIER.sf2` sur les exemples.

```bash
cargo run -p traceline-score --release --features playback,soundfont --example play -- --piece target/ambient/score-pack/pieces/chapel.txt --soundfont chemin/vers/une-banque.sf2
```

Les noms compris sont `piano`, `electric-piano`, `harpsichord`, `celesta`, `glockenspiel`, `music-box`, `vibraphone`, `marimba`, `tubular-bells`, `organ`, `accordion`, `guitar`, `steel-guitar`, `double-bass`, `violin`, `viola`, `cello`, `contrabass`, `tremolo-strings`, `pizzicato`, `harp`, `timpani`, `string-section`, `short-strings`, `choir`, `trumpet`, `trombone`, `tuba`, `muted-trumpet`, `horn`, `oboe`, `english-horn`, `bassoon`, `clarinet`, `flute`, `pan-flute`, `warm-pad`, `halo-pad`, `crystal`. Tout autre instrument d'une banque générale
se demande par son numéro General MIDI, de 0 à 127 : `instrument sampled
105`.

Une SoundFont peut tenir plusieurs instruments sous l'un de ces numéros,
chacun dans une *banque* à lui, la première étant celle de General MIDI.
Celui d'une autre banque s'écrit avec la banque après un point, de 1 à
127 : `instrument sampled 48.2`.

`short-strings` n'est dans aucune banque générale. La nôtre le fabrique
avec les enregistrements de son ensemble de cordes, joués de façon qu'une
note courte parle, et le range dans sa banque 1 sous le numéro de
l'ensemble, soit `48.1`. Une banque générale ne l'a pas, et le remplaçant
joue.

Un morceau qui nomme des instruments échantillonnés **se joue quand même
sans banque**. La bascule est automatique, partie par partie, dans quatre
cas : aucune banque n'a été donnée, la banque n'a pas cet instrument, la
banque ne peut pas être jouée à la cadence audio en cours, ou le moteur a
été construit sans l'option `soundfont`. La partie est alors jouée par un
*remplaçant*, l'un des instruments du moteur :

- celui que la partie nomme après `or`, comme dans `instrument sampled cello
  or ensemble` ;
- sinon le plus proche par famille : les cordes frottées sur `strings`, la
  harpe et les guitares sur `pluck`, le métal et le bois frappés sur
  `glass`, les pianos sur `piano`, les pianos électriques et le clavecin
  sur `keys`, les flûtes sur `flute`, les anches, les cuivres et les orgues
  sur `reed`, les voix et les nappes sur `pad`.

Un fichier de morceau ne dépend jamais d'une banque pour être lu. L'exemple
`play` dit, au démarrage, ce qui joue chaque partie, et quelles parties sont
remplacées.

N'importe quelle SoundFont générale convient. Une banque à nous, quelques
instruments bien choisis pris dans plusieurs, est assemblée par
`crates/ambient/bank/fetch.sh` à partir de la recette placée à côté, qui dit
ce qui est pris et d'où.

**Une deuxième banque, posée sur la première.** `--soundfont` peut être
donné plusieurs fois. Chaque banque après la première est posée sur les
précédentes : un instrument qu'elle contient est joué depuis elle, et tout
instrument qu'elle n'a pas reste joué par celles du dessous. C'est ainsi
qu'un instrument enregistré avec plus de détail, un piano surtout, s'ajoute
sans alourdir la première banque : le morceau s'écrit de la même façon,
`instrument sampled piano`, et se joue avec ou sans la deuxième banque.

```bash
cargo run -p traceline-score --release --features playback,soundfont --example play -- --piece chemin/vers/un-morceau.tlscore --soundfont target/ambient/traceline-ambient.sf2 --soundfont target/ambient/traceline-ambient-detailed.sf2
```

La nôtre se fabrique à partir de `crates/ambient/bank/detailed.txt`, comme
le disent ses premières lignes.

`brightness` et `vibrato` agissent sur un instrument échantillonné comme sur
les autres musiciens ; son vibrato est celui de la banque, plus profond à
mesure que le réglage grandit. `attack` et `release` sont ceux de
l'enregistrement, et `hold` est le temps pendant lequel la note est gardée
avant d'être lâchée.

**Une boucle doit durer plus longtemps que sa musique.** La musique d'une
boucle, c'est sa phrase, sa tenue, et six fois son extinction, le temps
qu'il faut à une note pour disparaître. Si la musique la plus longue qu'une
partie pourrait recevoir dépasse sa boucle la plus courte, le morceau est
refusé avec les deux nombres, pour qu'une boucle ne reparte jamais sur
elle-même. À boucles courtes, extinctions courtes.

Le bourdon est la fondamentale de l'harmonie, tenue pendant tout le morceau.
Chaque ligne `layer` porte trois nombres : des demi-tons à partir de la
fondamentale (`-12` est l'octave en dessous, `7` la quinte), un désaccord en
cents qui fait battre lentement la couche contre elle-même, et un niveau de
0 à 1. Un bourdon a huit couches au plus ; un morceau sans bloc `[drone]`
n'en a pas. Une ligne `instrument strings` donne au bourdon un autre
instrument que le pad : `strings`, `flute` ou `reed`, ceux dont les notes
peuvent être tenues indéfiniment.

Ce que le fichier ne dit pas se décide quand le morceau est joué. La graine
choisit la tonalité, le mode et chaque boucle ; la même graine redonne le
même morceau. L'atmosphère et l'intensité règlent la noirceur du mode et la
vitesse à laquelle l'harmonie bouge, et la densité le nombre de boucles qui
jouent à la fois : c'est à elle que répond `shyness`.

Un morceau fait de boucles seules est lu une seule fois. Le lecteur ne le
recharge pas quand le fichier est enregistré : relancez-le pour entendre un
changement.

### Des boucles à côté de sections écrites

Un morceau peut avoir les deux : des parties et un bourdon, et des sections
avec des pistes écrites. Les boucles jouent alors pendant tout le morceau,
sous et autour de ce que les sections écrivent, et chaque section dit ce
qu'elle ajoute : rien, un charleston, un battement et une basse. C'est ainsi
qu'un morceau ambient prend une petite rythmique pendant un moment, puis la
laisse repartir.

```piece
format 1
title Loops and a beat
tempo 72
key a minor
play still walk

[part body]
loops 5
register c3 c6
loop 22 41
hold 2.5 6

[part glint]
loops 3
grid 4
register c6 e7
shyness 0.15
loop 23 37
hold 0.8 2
release 1.8 3

[drone]
layer -12 2 0.1
layer 0 3 0.12

[sound drums]
kit recorded
level 0.6

# The loops alone.
[still]
bars 16

# A soft beat and a bass: the glint steps back, the drone makes room, and
# the loops follow the chords, which nothing plays.
[walk]
bars 16
parts body:0.8 glint:0.4
drone 0.35
chords: [a2 c3 e3]:32 [f2 a2 c3]:32 [d2 f2 a2]:32 [e2 g2 b2]:32
kick: x.........x.....
hat: ..o...o...o...o.
bass: a1:10? -:6 | a1:10? -:6 | f1:10? -:6 | f1:10? -:6 | d2:10? -:6 | d2:10? -:6 | e2:10? -:6 | e2:10? -:6 |
```

Un tel morceau **doit nommer sa tonalité**, par une ligne `key` en tête :
les notes écrites sont dans une tonalité, et des boucles laissées libres de
trouver la leur seraient dans une autre. La tonalité est une note et une
gamme, comme dans `key a minor` ou `key f# dorian` ; les gammes sont
données plus bas, sous *Les gammes*. Avec une tonalité,
l'harmonie ne dérive plus : les boucles restent dans cette gamme pendant
tout le morceau, et le bourdon tient cette fondamentale, sauf si une
section nomme sa propre tonalité : voir [Un long morceau](#un-long-morceau).
Un morceau fait de
boucles seules peut aussi nommer sa tonalité ; il cesse alors de dériver lui
aussi.

**Les gammes.** Une tonalité nomme l'une de celles-ci :

| Gamme | Ses notes, depuis do | Ce qu'elle est |
| --- | --- | --- |
| `lydian` | C D E F# G A B | majeur à la quarte haussée : la plus claire |
| `major` | C D E F G A B | |
| `mixolydian` | C D E F G A Bb | majeur à la septième baissée |
| `dorian` | C D Eb F G A Bb | mineur à la sixte claire |
| `minor` | C D Eb F G Ab Bb | le mineur naturel |
| `phrygian` | C Db Eb F G Ab Bb | mineur à la seconde baissée : la plus sombre |
| `harmonic-minor` | C D Eb F G Ab B | mineur avec sa sensible : l'accord du cinquième degré y est majeur |
| `melodic-minor` | C D Eb F G A B | mineur à la sixte et à la septième haussées |
| `phrygian-dominant` | C Db E F G Ab Bb | un accord majeur sur une seconde baissée |
| `pentatonic` | C D E G A | cinq notes, aucune à un demi-ton d'une autre : rien n'y frotte |
| `minor-pentatonic` | C Eb F G Bb | les mêmes cinq, vues du côté mineur |
| `whole-tone` | C D E F# G# A# | six notes à un ton d'écart : ni quinte, ni retour |

Les six premières sont les modes entre lesquels l'harmonie dérive quand un
morceau ne nomme pas sa tonalité. Boucles et motifs jouent les douze. Le
groupe d'un bloc `[lofi]` bâtit ses accords par tierces sur sept notes : il
est refusé dans une tonalité de cinq ou six.

`pieces/mirage.txt` est un morceau écrit pour l'une d'elles, le phrygien
dominant : ses boucles trouvent leurs notes dans la gamme, une partie est
tenue à ses trois notes de tension, et ses lignes écrites sont des motifs
en degrés, déplacés avec les accords.

Deux réglages de section disent ce que fait la partie générée à cet
endroit :

| Réglage | Sens | S'il manque |
| --- | --- | --- |
| `parts body glint:0.4` | les parties qui jouent dans cette section, par leur nom ; `all` et `none` sont compris. Un niveau après deux-points, de 0 à 2, rend une partie plus faible ou plus forte ici : 1 est ce que dit la partie | toutes, telles qu'elles sont |
| `chords: [a2 c3 e3]:32` | les accords de la section, épelés note par note ou écrits comme des degrés de la tonalité. Rien ne joue cette piste : elle dit où est l'harmonie | les `strings` de la section, si elle en a |
| `drone 0.35` | le niveau du bourdon ici, de 0 à 2, où 1 est celui que disent ses couches | 1 |

**Les boucles suivent les accords.** Là où une section écrit des accords,
sur une piste `chords` ou sinon sur ses `strings`, une boucle qui revient
prend la note de l'accord la plus proche de la sienne : elle ne tient donc
jamais une note contre la basse. Cette note peut sortir du `register` de la
partie, de six demi-tons au plus : le registre dit quelles notes sont
données aux boucles, et la note de l'accord la plus proche est prise où
qu'elle soit. Un violoncelle qui a reçu le do du bas de `register c2 c4`
joue le si bémol en dessous sur un accord de si bémol. Seules les parties
sur les notes `consonant` le font ; une partie `colour` reste dans la gamme,
la tension étant son rôle. Là où une section n'écrit aucun accord, les
boucles restent dans la gamme de la tonalité.

**Une boucle lit les accords sur lesquels elle sera tenue.** Une note qui
sonne déjà quand l'accord change n'est pas déplacée : elle continue sur le
nouvel accord, comme une note tenue au piano. Une boucle choisit donc en le
sachant. Parmi les notes de l'accord sur lequel elle commence, elle écarte
celles qui se retrouveraient à un demi-ton d'une note d'un accord suivant
sans en faire partie : sur fa majeur, avec do majeur une mesure plus loin,
elle prend le la ou le do et non le fa, qui frotterait contre le mi. Ce qui
compte est le temps où la note est tenue, pas celui qu'elle met à
s'éteindre. Là où toutes les notes de l'accord frotteraient, la plus proche
est prise quand même.

Une note qui dure plus que sa section est lue jusque dans la section qui
suit. Là où l'ordre y offre un choix, comme dans `play a b|c`, la section
n'est pas tirée avant son heure : la boucle lit chacune de celles qui
peuvent suivre, et prend une note qui ne frotte contre aucune.

**Un accord par son degré.** Sur la piste `chords`, un accord peut aussi
s'écrire comme un degré de la tonalité, de 1, la tonique, à 7 :
`chords: 1:32 6:32 4:32 5:32`. Ce sont alors les quatre notes posées sur
ce degré, une note de la gamme sur deux : fondamentale, tierce, quinte et
septième. En ré dorien, `2` est mi, sol, si et ré. Une telle ligne vaut
dans n'importe quelle tonalité où l'on met le morceau, et ne peut pas en
sortir. Elle demande une tonalité (`key`) de sept notes. Des degrés et des
accords épelés note par note peuvent partager une ligne. Les `strings` et
le `pad` s'épellent toujours : ils jouent ce qui est écrit, et un degré ne
dit pas où ses notes se placent.

**Une partie peut tomber sur le temps.** Les boucles ignorent le tempo, et
une nappe lente doit l'ignorer. Mais une partie de notes courtes sonne
flottante sur un battement : donnez-lui une `grid`, et chacune de ses notes
attend le prochain pas de cette grille pour commencer. La longueur de la
boucle ne change pas : la partie ne se répète donc toujours pas en phase
avec les autres.

Une partie écartée d'une section n'y commence plus de note, et un niveau
donné là s'applique aux notes qui y commencent ; une note qui
sonne déjà s'éteint d'elle-même, si bien que rien n'est coupé à la
frontière. Le bourdon met environ deux secondes et demie à rejoindre son
nouveau niveau. Là où une section écrit une basse, baissez le bourdon : les
deux occupent les mêmes notes graves.

Les boucles sont lentes, vingt secondes et plus : donnez du temps à ces
sections, seize mesures plutôt que quatre. Une piste plus courte que sa
section se répète, ce qui garde une longue section courte à écrire.

Quand le fichier est enregistré pendant la lecture, les sections sont
rechargées comme pour tout morceau écrit. Un changement des parties, du
bourdon ou de la tonalité ne l'est pas : le lecteur le dit et continue, et
il faut relancer le morceau.

### Un long morceau

Une heure de boucles dans une seule tonalité et une seule humeur est
connue de l'oreille bien avant sa fin : aucun détail ne revient, et
pourtant rien ne change. Ce qui fait un long morceau est un étage plus
lent au-dessus des boucles, des saisons de dix minutes ou d'une heure,
chacune avec sa tonique, son humeur et ses voix. Une section dit les
trois, et sa longueur en minutes :

```piece
format 1
title Four seasons
tempo 60
key d dorian
play morning rain night back
loop morning

[part body]
loops 5
register c3 c6
loop 22 41
hold 2.5 6

[part glint]
loops 3
register c6 e7
shyness 0.15
loop 23 37
hold 0.8 2
release 1.8 3

# Heard a few times in the piece, and never on a beat of its own: a long
# loop that the tides often leave silent.
[part bowl]
loops 1
instrument bowl
register c2 c3
shyness 0.5
loop 700 1100
hold 30
release 3 4

[drone]
layer -12 2 0.1
layer 0 3 0.12

# The tonic is held and the mode drifts, as in a piece of loops alone.
[morning]
minutes 50
key d
atmosphere forest
density: 0.3 > 0.6 > 0.5
parts body glint

# A fifth up, darker, without the glint.
[rain]
minutes 70
key a
atmosphere noir
intensity: 0.4 > 0.8
parts body bowl

# One scale and no drift, for a stretch that stands still.
[night]
minutes 45
key f lydian
atmosphere cave
density 0.25
parts body:0.7 bowl

[back]
minutes 75
key d
atmosphere neutral
density: 0.3 > 0.7
```

**Une tonalité à elle.** `key a minor` dans une section y porte
l'harmonie tant que la section joue : les boucles prennent leurs notes
dans cette gamme à mesure qu'elles reviennent, et un accord écrit comme
un degré est un degré de cette tonalité. Rien de ce qui sonne n'est
déplacé : une note tenue par-dessus le changement continue de sonner, et
le bourdon descend, est porté sur la nouvelle tonique une fois muet, puis
revient, ce qui prend une vingtaine de secondes. Une section qui ne nomme
pas de tonalité est dans celle du morceau.

La note seule, `key a`, tient la tonique et rend le mode à la dérive :
l'harmonie bouge alors entre les six modes selon l'atmosphère et
l'intensité, comme dans un morceau de boucles sans tonalité. C'est ce que
veut une longue saison. Une section qui ne tient qu'une tonique ne peut
pas écrire de degrés, qui demandent une gamme.

La ligne `key` vient avant les pistes de la section, qui sont lues dans
cette tonalité. Un motif écrit en degrés y est lu aussi ; une section
prise par `like` garde la tonalité dans laquelle elle a été écrite. Ce
qui est écrit note par note reste où il est écrit, et un `tuning` reste
bâti sur la note qu'il nomme. Les tonalités voisines font le changement
le plus doux : à une quinte, ou qui partagent la plupart de leurs notes.

**Une humeur à elle.** `atmosphere`, `intensity` et `density` sont ce
qu'on demande au lecteur depuis le clavier, dit par le morceau :
l'atmosphère apporte ses modes, sa teinte et son lieu, la pluie ou un
feu ; l'intensité fait pencher l'harmonie vers le sombre ; la densité dit
combien de boucles jouent. Elles sont prises une fois, à l'entrée dans la
section, et ce qui n'est pas dit reste comme il était : une humeur
demandée au clavier tient donc jusqu'à la prochaine section qui en nomme
une. `intensity` et `density` peuvent aussi être des
[courbes](#les-courbes), et bougent alors pendant toute la section : la
marée lente d'une saison.

**Une longueur en minutes.** `minutes 50` prend la place de `bars` : la
section dure cela, à la mesure près à son tempo. Une section fait 4096
mesures au plus, soit quatre heures et demie à soixante battements par
minute.

**Une voix entendue quelques fois.** Une boucle peut durer une heure. Une
partie d'une seule longue boucle revient sur sa propre période ;
donnez-lui un peu de `shyness` et les marées la laissent muette de temps
en temps, pour qu'elle ne revienne pas comme une horloge.

**Une fin.** Un morceau tourne sans fin, sauf si son en-tête dit `repeat
no`. Il finit alors après la dernière section de son ordre : aucune boucle
ne repart, le groupe s'arrête, et le bourdon, le vent, le lieu et l'air
descendent en une vingtaine de secondes pendant que les dernières notes et
la salle s'éteignent. Écrivez la dernière section comme une fin, sa
`density` tombant à presque rien, pour que le morceau se soit éclairci
avant de lâcher. `render` fait alors le morceau entier, à la seconde où
son dernier son s'est éteint, sans qu'on lui dise ses `--minutes`. Un
morceau qui finit a des sections, et pas de ligne `loop`.

**Aller loin dedans.** `--from 190:00` calcule le morceau tel qu'il est
là au bit près, en jouant sans le faire entendre tout ce qui précède :
des minutes d'attente, à trois heures du début. `--near 190:00` le
parcourt sans rien faire sonner, et ne joue que les deux dernières minutes
avant l'endroit : la même section, la même tonalité et la même humeur,
chaque boucle au même point de son tour, en moins d'une minute. Ce n'est
pas le même son au bit près : une note tenue depuis plus de deux minutes
manque, et une boucle peut prendre une autre note que celle qu'elle
aurait prise.

## Un groove : le style lofi

La troisième sorte de morceau est un *groove* : un petit groupe, un piano
électrique, une basse et une batterie, tous enregistrés et entendus comme
sur une bande usée. Rien n'y est une note non plus. Un groove dit comment
le groupe se comporte, et le moteur joue selon ces règles aussi longtemps
qu'on le laisse faire.

Le style lofi que le moteur joue quand on lui demande du lofi est lui-même
un fichier de ce genre, [`styles/lofi.txt`](../styles/lofi.txt). Un groove à
vous n'a besoin de dire que ce qu'il change : **tout ce qu'un groove ne dit
pas est pris dans ce fichier.**

```piece
format 1
title Slow hours

# Slower than the shipped style, with a deeper swing, and a melody that
# only comes in when the piece is nearly full.
[lofi]
tempo 60 68
swing 0.2 0.26
melody 0.8

# Shorter phrases of longer chords, opening on the tonic or the sixth.
[lofi chords]
phrase 8
lasts 2:3 4:1
open 1:2 6:1

# Two ways of striking only: on the first beat and the third, or with the
# second one held back.
[lofi keys]
strike x.......x.......
strike x.........x.....
```

Un groove est fait de six blocs au plus. Les pas de la mesure s'écrivent
comme une grille de seize, à la manière de la batterie d'un morceau écrit :
`x` pour un pas qui peut être joué, `.` pour les autres. Les degrés de la
gamme se comptent à partir de 1, la tonique : `2`, `5`, `1` est le
« deux-cinq-un » de l'harmonie de jazz. Une *chance* va de 0, jamais, à 1,
toujours. Un *poids* dit combien de fois un choix est pris par rapport aux
autres : dans `1:3 6:2`, le premier est pris trois fois sur cinq.

`[lofi]` est la pulsation, et qui joue :

| Ligne | Sens |
| --- | --- |
| `tempo 64 84` | le tempo le plus lent et le plus rapide auquel un morceau peut être tiré ; un seul nombre le fixe |
| `swing 0.12 0.26` | le retard de chaque seconde double croche, en part de pas, de 0 à 0,5 : le balancement du style |
| `bass 0.22` | à quel point le morceau doit être plein, de 0 à 1, pour que la basse joue |
| `hats 0.34` | de même pour le charleston |
| `drums 0.46` | de même pour la grosse caisse et la caisse claire |
| `melody 0.6` | de même pour la mélodie |

Le piano joue toujours. Le remplissage du morceau est la densité à laquelle
il est joué, infléchie par l'atmosphère et l'intensité.

`[lofi chords]` est l'harmonie :

| Ligne | Sens |
| --- | --- |
| `phrase 16` | le nombre de mesures d'une phrase d'accords, de 1 à 64, qu'elle peut dépasser ; `phrase 16 cut` l'y tient |
| `returns 0.4` | la chance qu'une phrase terminée soit rejouée plutôt que remplacée |
| `ninths 0.6` | la chance qu'un accord garde sa neuvième, là où la gamme lui en donne une majeure |
| `open 1:3 6:2` | les degrés sur lesquels une phrase peut s'ouvrir, chacun avec son poids |
| `lasts 2:6 1:1.2` | le nombre de mesures que peut durer un accord, de 1 à 16, chaque durée avec son poids |
| `from 2 to 5:4 1:0.5` | depuis un accord sur un degré, les degrés où le suivant peut se construire, chacun avec son poids. Une ligne pour chacun des sept degrés |

Une phrase fait au moins ses mesures. Le groupe tire des accords, chacun
avec sa durée, jusqu'à remplir la phrase, et joue le dernier jusqu'au bout :
là où un accord dure une, deux ou quatre mesures, comme dans le style
livré, une phrase déborde d'une à trois mesures quatre ou cinq fois sur dix.
`cut`, après les mesures, coupe ce dernier accord là où la phrase finit :
`phrase 8 cut` fait huit mesures et pas davantage. À écrire là où les
phrases doivent s'ouvrir avec des sections d'autant de mesures.

`[lofi keys]` est le piano électrique. Il joue chaque accord de l'une de
deux façons, choisie pour l'accord : il le plaque en entier sur quelques pas
de la mesure, ou il en parcourt les notes, une tous les deux pas.

| Ligne | Sens |
| --- | --- |
| `places g3 c#4 f4 a4 c#5` | la place des cinq notes de l'accord sur le clavier, la plus grave d'abord : fondamentale, tierce, quinte, septième, neuvième, chacune dans l'octave la plus proche de sa place |
| `strike x.....x.........` | une façon de plaquer : les pas où l'accord peut tomber. Une ligne par façon, 32 au plus |
| `walk 1 2 3 4 3 2 3 4` | une façon de parcourir : huit notes de l'accord, 1 étant la plus grave. Une ligne par façon, 32 au plus |
| `instrument piano` | ce sur quoi les claviers sont joués : `keys`, le piano électrique enregistré, ou `piano`, celui du moteur. Sans la ligne, c'est `keys` |

Dès qu'un groove écrit une ligne `strike`, celles du style livré sont toutes
abandonnées, et il en va de même pour `walk`.

Avec `instrument piano`, le groupe joue les mêmes notes, aux mêmes
instants, sur le piano du moteur : un piano à queue à la place d'un piano
électrique. Il passe sur la même bande et par le même chorus. Deux choses
ne l'y suivent pas. Le pleurage de la bande, `wow`, infléchit un
enregistrement à la lecture, et le piano n'en est pas un : il reste stable.
Et il reste au tempérament égal, quel que soit le `tuning` du morceau. Son
niveau à côté de celui du piano électrique a été réglé par la mesure, sur
un morceau, et non à l'oreille.

`[lofi bass]` a une seule ligne, `place c2` : la basse prend la
fondamentale de chaque accord dans l'octave la plus proche de cette note.

`[lofi melody]` est les quelques notes jouées par-dessus les accords. La
mélodie est un motif de deux à quatre notes, fixé pour la phrase et plié à
chaque accord. Il est énoncé sur la première mesure d'un accord sur deux et
peut recevoir une réponse, plus douce, sur la seconde.

| Ligne | Sens |
| --- | --- |
| `register d4 b5` | la note la plus basse et la plus haute de la mélodie, à une octave d'écart au moins |
| `steps x.xxx.xxx.xxx.x.` | les pas sur lesquels une note de mélodie peut tomber, quatre au moins |
| `answers 0.4` | la chance que le motif reçoive une réponse |
| `answer 0.75` | le niveau de la réponse par rapport à l'énoncé, de 0 à 1 |

`[lofi tape]` est ce à travers quoi on entend le groupe : la bande sur
laquelle il est enregistré, le disque sur lequel il est pressé, et le
chorus de son piano. C'est l'essentiel de ce qui fait sonner le style usé
plutôt que propre.

| Ligne | Sens | Livré |
| --- | --- | --- |
| `wow 1` | l'ampleur du pleurage, de 0 à 4 : 0 est une machine parfaite, 1 environ un cent de part et d'autre, au-delà une machine fatiguée | 1 |
| `saturation 0.35` | la force avec laquelle la bande est attaquée, de 0 à 1 : le piano et la batterie sont resserrés et épaissis là où ils sont forts ; la basse reste propre | 0.35 |
| `hiss 0.25` | le souffle de la bande, de 0 à 1 : il s'entend dans les silences, pas par-dessus la musique | 0.25 |
| `crackle 1` | le craquement du disque, de 0 à 3 : 0 est un pressage propre | 1 |
| `tone 7000` | au-dessus de cette fréquence, en hertz, la bande rend de moins en moins : plus bas est plus sourd. De 1000 à 16000 | 7000 |
| `chorus 0.35` | la part de chorus donnée au piano, de 0 à 1 : une copie de lui sur un retard qui dérive, qui le double et le déplace entre les deux côtés | 0.35 |

Un enregistrement propre, c'est `saturation 0`, `hiss 0`, `crackle 0`,
`chorus 0` et `wow 0` ; une bande oubliée au soleil, `saturation 0.7`,
`hiss 0.5`, `wow 2.5` et `tone 4500`.

Comme pour les boucles, ce que le fichier ne dit pas se décide quand le
morceau est joué : la graine choisit la tonalité, le tempo dans sa plage et
chaque accord ; l'atmosphère et l'intensité infléchissent le mode. Un groove
est lu une seule fois : relancez-le pour entendre un changement.

### Un groupe sous des sections écrites

Un morceau peut avoir un groupe *et* des sections. Le groupe joue alors
pendant tout le morceau, au tempo du morceau, et chaque section dit quels
musiciens elle veut. C'est ainsi qu'on donne une forme à un morceau lofi :
il s'ouvre sur le piano seul, se remplit, puis respire de nouveau, là où un
groove seul ne fait que se remplir ou se vider avec la densité.

```piece
format 1
title Up in the attic
tempo 74
swing 0.2
key d dorian
play alone join full

# The band is the lofi style's, with shorter phrases of chords.
[lofi chords]
phrase 8

# The piano alone.
[alone]
bars 8
wind 0.1
band keys

# The bass comes in, and a quiet hat.
[join]
bars 8
band keys bass hats:0.8

# Everyone.
[full]
bars 8
band all
```

Un tel morceau se donne un groupe par au moins un bloc `[lofi …]` ; un
`[lofi]` vide suffit pour prendre celui du style livré tel quel. Il **doit
nommer sa tonalité**, comme un morceau à boucles, et pour la même raison.
Son `tempo` est celui des sections : la plage de tempo de son bloc `[lofi]`
ne sert donc pas.

Un réglage de section dit qui joue :

| Réglage | Sens | S'il manque |
| --- | --- | --- |
| `band keys bass:0.8 hats` | les musiciens du groupe dans cette section : `keys` (le piano), `bass`, `hats` (le charleston), `drums` (grosse caisse et caisse claire) et `melody` ; `all` et `none` sont compris. Un niveau après deux-points, de 0 à 2, rend un musicien plus doux ou plus fort ici | tous |

Un musicien nommé dans une section y joue, quel que soit le remplissage du
morceau : les entrées du bloc `[lofi]` valent pour un groove seul. Un
musicien écarté s'arrête à la barre de mesure, et les autres jouent
exactement ce qu'ils auraient joué avec lui.

Les pistes de la section jouent par-dessus le groupe : un `lead` écrit, des
`strings`, une grille de batterie à la place des `drums` du groupe. Là où
une section n'écrit pas d'accords, les boucles d'un morceau qui a aussi des
parties suivent ceux du groupe.

**Les accords.** Laissé à lui-même, le groupe tire ses accords, comme un
groove, et ils passent sous les sections : une section rejouée n'est pas
sur les accords qu'elle avait. Une section peut les écrire à la place,
comme des degrés de la tonalité sur sa piste `chords` :

```piece
format 1
tempo 74
key d dorian
play join air

[lofi]

[join]
bars 8
band keys bass hats:0.8
chords: 2:32 1:32 4:32 1:32

# The same band on other chords, the last one left open.
[air]
bars 8
band keys bass melody
chords: 4:32 2:32 5:64
```

Le groupe joue alors chaque mesure sur le degré qui y est écrit. La basse
en prend la fondamentale, le piano les notes que le style y place, et la
mélodie s'y plie. Ce qu'un degré ne dit pas reste au groupe, comme dans un
groove : si l'accord a sa neuvième, si le piano le plaque ou le parcourt,
la batterie, les notes de la mélodie. Là où les accords sont écrits, une
phrase est un passage de leur ligne : chaque fois que la ligne revient, la
mélodie garde son motif ou en prend un autre, aussi souvent que le dit
`returns`. `phrase`, `open`, `lasts` et `from` n'y ont rien à dire.

Le groupe change d'accord à la barre de mesure : un accord écrit pour lui
dure des mesures entières, sinon le morceau est refusé. Et il ne suit que
des degrés. Sous un accord épelé note par note, comme pendant un silence
ou dans une section qui n'écrit pas d'accords, il joue les siens.

**Le swing.** Un morceau peut dire `swing 0.2` en tête : chaque seconde
double croche tombe alors en retard de cette part de pas, sur les pistes
écrites comme sur le groupe. De 0, droit, à 0,5 ; le lofi se tient entre
0,12 et 0,26. Sans cette ligne, un morceau avec un groupe swingue comme son
groupe, et un morceau sans groupe ne swingue pas. Tout morceau écrit peut
swinguer, avec ou sans groupe.

**En retard et lâche.** Le swing déplace toutes les pistes de la même
façon. Ce qui fait qu'un groove sonne joué, c'est que ses pistes ne se
posent pas pareil : le charleston tient le temps, la caisse claire se
penche en arrière, la basse répond à la grosse caisse au lieu de frapper
avec elle. `late snare 0.12` fait tomber chaque note de la caisse claire
cette part de pas après sa place, de 0 à 0,4 ; écrivez une ligne par piste
qui traîne. `loose 0.05` laisse chaque note du morceau tomber un peu plus
tard encore, au hasard, d'au plus cette part de pas, de 0 à 0,3 ;
`loose hat 0.1` le règle pour une seule piste. Un pas étant une double
croche, 0,1 à 90 battements par minute fait dix-sept millisecondes : un
dixième se sent, un quart s'entend.

```piece
format 1
tempo 86
swing 0.12
late snare 0.16
late bass 0.1
loose hat 0.08

[groove]
bars 1
bass:  d2:6 d2:2 -:4 a1:4
kick:  x... ..x. x... ....
snare: .... x... .... x...
hat:   x.x. x.x. x.x. x.xo
```

Les pistes qu'on peut déplacer sont `sequence`, `sequence2`, `bass`,
`lead`, `lead2`, `pad`, `kick`, `snare`, `hat`, `clap`, `open` et `crash` ;
l'arpégiateur va avec la `sequence`. Une note n'est jamais que plus tard,
jamais en avance : pour qu'une piste soit devant, mettez les autres en
retard. Quoi qu'on demande, une note reste en deçà du pas suivant. Ce qui
est lâche est tiré de la graine : un rendu est deux fois le même, et
rendre une piste lâche ne change rien aux autres.

Là où une ligne écrit des notes plus courtes qu'un pas, ce qui tombe entre
deux doubles croches swingue pour sa part : moitié moins en retard que la
deuxième double croche si c'est à mi-chemin. Et une note plus courte
qu'une double croche n'est jamais en retard d'autant qu'elle dure, quoi
que demandent `late` et `loose` : la note d'après la ferait taire.

**Inégal.** `loose` est une main dans le temps ; `uneven` est la même main
dans la force. `uneven 0.15` laisse chaque note du morceau être frappée
jusqu'à cette part plus fort ou plus doucement qu'elle n'est écrite, au
hasard, de 0 à 0,5 ; `uneven hat 0.3` le règle pour une seule piste. Les
trois forces auxquelles une note s'écrit restent ce qu'elles sont, et
chacune est appuyée un peu plus ou un peu moins à chaque fois. Sur un son
qui change selon la force de la frappe, l'onde `fm` avant tout, cela
s'entend comme une couleur autant que comme un volume : un accord joué
quatre fois, ce sont quatre accords. Un dixième se sent ; au-delà d'un
tiers, des notes douces commencent à manquer. C'est tiré de la graine à
part de ce qui est lâche : une piste rendue inégale tombe où elle
tombait.

## Comment c'est joué

Quelques choix du moteur, utiles à connaître quand on écrit :

- **Chaque synthétiseur joue une note à la fois.** Une nouvelle note sur
  `sequence`, `bass` ou `lead` remplace la précédente.
- **Le soliste lie ses notes.** Une note de `lead` sonne pendant toute sa
  durée écrite : deux notes qui se suivent sans silence sont donc liées,
  sans trou. Mettez un silence entre deux notes pour les détacher.
- **La hauteur ne glisse que là où c'est marqué.** Une note démarre sur sa
  hauteur, sauf si un `~` la précède. La séquence et la basse ont un `glide`
  de 0 tant que leur son ne dit pas autre chose : par défaut, `~` n'y fait
  donc rien.
- **Une note glissée est la note d'avant, prolongée.** Son filtre n'est pas
  rouvert d'un coup : sur un synthétiseur qui glisse, seule une note à part
  entière a une attaque. Un filtre qui s'ouvre pendant que la hauteur se
  déplace fait un « wah », et s'entend comme un canard. Il n'est pas non
  plus laissé là où la note d'avant l'a laissé retomber, sans quoi une note
  glissée après une note longue arriverait sourde et resterait en retrait :
  il est ramené un peu au-delà de la mi-ouverture, en un quart de seconde,
  comme un musicien appuie une note.
- **La séquence et la basse sont détachées.** Une note de séquence sonne
  pendant les trois quarts de sa durée écrite, une note de basse pendant les
  neuf dixièmes, sauf si son bloc de son lui donne une autre `length`.
- **Les cordes enflent.** Un accord met environ une seconde et demie à
  monter, et un peu plus à s'effacer sous le suivant. Un accord très court
  s'entend à peine.
- **L'écho ne suit que la séquence et le soliste**, et répond du côté opposé.
- **Le tempo ne change qu'aux limites de section.**
- **Le bas-médium du mixage est allégé.** Le moteur retire environ 5 dB
  autour de 450 Hz, là où les synthétiseurs tenus s'accumulent, pour que la
  basse sonne profonde et l'aigu dégagé. Un morceau dit ce qu'il en garde
  avec `dip`, dans son en-tête ; où il est taillé, et sur quelle largeur,
  reste au moteur. Une ligne se creuse ou se monte seule avec `eq` et
  `eq_gain`.
- **Un morceau étroit est élargi, pour les enceintes.** Un morceau porté par
  une basse et un battement a l'essentiel de son son au centre. Le moteur
  écoute la part du son que les deux côtés n'ont pas en commun et, là où
  elle est en dessous de ce qu'ont les disques de cette musique, il la
  monte : lentement, jamais la basse, et jamais ce que les deux côtés ont
  en commun, si bien qu'une enceinte seule entend le même morceau. Un
  morceau déjà large, bâti sur un arpège et son écho par exemple, n'est pas
  touché. Au casque, ce n'est pas fait : le son est placé autour de
  l'auditeur à la place.

Certaines choses se décident hors du fichier, au moment de jouer :
l'atmosphère ajoute son lieu (pluie, feu, chants d'oiseaux) et règle la
quantité de réverbération et la brillance ; la graine règle le peu qui reste
au hasard, par exemple l'endroit où le phaser commence son balayage.

## Limites

| Quoi | Limite |
| --- | --- |
| Notes | de `c0` à `c9` |
| Notes dans un accord | 6 |
| Notes qu'une ligne sur le `piano` tient à la fois | 24 ; au-delà, celle à qui il reste le moins à vivre cède la place |
| Mesures dans une section | 4096 |
| Tempo | 20 à 300 battements par minute |
| Forces d'une note | 3 : `?` douce, normale, `!` accentuée |
| Note la plus courte | un douzième de pas ; un pas est une double croche |
| Événements qui commencent sur le même pas, toutes pistes confondues | 32 ; au-delà ils sont ignorés sans message |

## Erreurs

Un morceau illisible est refusé avec le numéro de la ligne en cause et une
raison. Les messages sont en anglais, par exemple :

```text
line 12: the bar before this | has 12 steps, not 16
line 9: the bar before this | has 15 1/2 steps, not 16
line 7: « h5 » is not a note: write a letter, an optional # or b, and an octave, as in f#3
line 4: the lead track of « theme » is 80 steps long, but the section has only 64 (4 bars)
```

Les erreurs les plus fréquentes :

- une mesure qui ne fait pas seize pas ;
- une piste plus longue que sa section, en général parce que `bars` est trop
  petit ;
- un accord écrit sur `lead`, ou une note seule écrite sur `strings` sans
  crochets ;
- une marque écrite avant la durée : `a4:4!`, et non `a4!:4` ;
- les noms de notes français (`do`, `ré`) ou le `h` allemand pour le si : il
  faut les lettres anglaises, et `b` pour le si ;
- une virgule dans un nombre : écrire `0.6`, pas `0,6` ;
- une section sans ligne `bars`.

## Ce que le format ne sait pas encore faire

Le format 1 est une première version. Voici ses lacunes connues, consignées
ici pour ne pas les oublier et pour qu'on ne cherche pas ce qui n'existe pas.

**Temps et rythme**

- Dans une grille de batterie, un groupe remplit un temps, ni plus ni
  moins : trois pour *deux* temps ne s'écrit pas, et une figure à cheval
  sur deux temps fait deux groupes. Une montée ou une descente appartient
  à son groupe : elle va d'un coup doux à un coup accentué ou l'inverse,
  pas moins loin, et repart au groupe suivant. Celle qui dure deux temps
  s'écrit comme un groupe égal puis un groupe qui monte.
- Un motif joué `varied` est en pas entiers : une variation déplace et
  coupe les notes au pas, et n'a rien à dire d'une part de pas.
- Un pas se coupe en 2, 3, 4, 6 ou 12 et en rien d'autre : pas de cinq par
  temps.
- Quatre temps seulement : aucune autre mesure.
- Le swing est le même pour tout le morceau, et `late`, `loose` et
  `uneven` aussi : une section ne peut pas se poser autrement qu'une
  autre, et aucune courbe ne les déplace. Une note est déplacée plus
  tard, jamais plus tôt. Ce qui est inégal l'est sans préférence : rien
  n'appuie le premier temps d'une mesure plus que les autres, comme le
  fait un musicien. Les cordes ne peuvent être ni déplacées ni rendues
  inégales, ni le groupe d'un groove, dont le retard est celui du
  moteur.
- Un tempo ne bouge que comme le fait une courbe, en ligne droite à
  travers sa section et pas à pas. Rien ne tient une note au-delà de sa
  durée, comme le fait un point d'orgue, et un tempo ne continue pas de
  bouger dans la section suivante. Un tempo qui bouge n'a pas été essayé
  sous le groupe d'un groove.

**Mouvement dans le temps**

- Les courbes sont des lignes droites entre des valeurs régulièrement
  espacées : pas de courbure douce, pas de valeur placée à une mesure
  choisie.
- Une courbe ne peut pas s'étendre sur deux sections ; on la réécrit dans la
  suivante.
- Un synthétiseur n'a qu'un oscillateur lent, qui fait bouger un seul
  réglage : pas deux à la fois. Ses formes sont les cinq du moteur : on
  ne peut en dessiner aucune, et un `square` reste en haut la moitié de
  son tour, ni plus ni moins. Compté en pas, avec `turn`, il repart à
  chaque passage d'une section et ne peut pas continuer de l'une à
  l'autre ; il compte des pas égaux, et ne suit pas le swing des notes.
  Une partie générée jouée par un synthétiseur ne connaît pas les pas :
  son oscillateur s'en tient à son `rate`. Les cordes et la batterie n'en
  ont pas.
- La durée de l'écho ne peut pas suivre une courbe.

**Écriture**

- Un motif est fait de notes pour un synthétiseur : une suite d'accords, une
  grille de batterie ou le motif d'un arpège ne se nomment pas seuls. Une
  section les reprend d'une autre, ou d'un accompagnement, une piste
  entière à la fois.
- Un motif ne peut pas être fait d'autres motifs, et une partie générée ne
  peut pas en jouer un.
- Un motif ne se déplace que par degrés, pas par demi-tons. On ne peut pas
  lui donner d'autres forces que celles avec lesquelles il est écrit :
  `plain` les retire, et rien n'en met d'autres à leur place. `in` change
  sa gamme et non sa tonique : seule une section entière se joue dans une
  autre tonalité, avec `higher` ou `lower`, et jamais un seul de ses
  motifs.
- Un motif ne se renverse qu'autour de sa première note : on ne peut pas
  donner à `mirror` une autre note autour de laquelle tourner.
- Un choix dans la ligne `play` se fait entre des sections entières : on ne
  peut pas grouper des endroits, comme dans « a puis b, ou bien c ».
- Les choix sont équilibrés : une version ou une section ne peut pas être
  rendue plus rare qu'une autre, et rien n'empêche la même de revenir deux
  fois de suite.
- Une version est choisie pour tout un passage de sa section, pas mesure par
  mesure.
- Pas de noms d'accords : `Dm` doit s'écrire `[d3 a3 d4 f4]`, ou comme son
  degré sur la piste `chords`.
- Un passage qui n'est pas un motif se transpose comme une section
  entière ou pas du tout. Une section déplacée par `higher` ou `lower`
  garde son mode, et les boucles, le bourdon et le groupe ne la suivent
  pas : elle doit s'en passer. Rien d'autre ne met un passage dans une
  autre tonalité : `key` se dit une fois, pour le morceau. Le `bend` d'un synthétiseur
  déplace tout ce qu'il joue à la fois, et il est fait pour une courbe.
- Une note ne peut pas être liée par-dessus la fin d'une section.
- Les barres de mesure ne sont pas vérifiées dans les grilles de batterie.
- Un accord sur une ligne est frappé d'un coup et à une seule force : aucune
  de ses notes n'est mise en avant, et rien ne l'égrène depuis le bas. Un
  accord égrené s'écrit note par note, sous la pédale. Un motif ne porte
  pas d'accord.
- Il y a une seule pédale, pour toutes les lignes qui en ont une : les deux
  mains d'un piano ne se pédalent pas séparément, et une pédale tenue
  par-dessus la fin d'une section y remonte.

**Son**

- Les machines sont deux séquences, deux solistes, une basse, une nappe
  et une machine à cordes. Un morceau déclare jusqu'à douze lignes à côté
  d'elles, chacune un synthétiseur fait comme une séquence, une basse,
  un soliste ou la nappe : aucune n'est une machine à cordes, sauf à
  être jouée par un instrument, et ce qui manque à une telle ligne est
  dit [là où elle se déclare](#des-lignes-propres-au-morceau). La nappe
  ne peut pas jouer un motif, et aucune de ses notes ne glisse.
- Il y a une seule réverbération, que les machines se partagent : une
  machine dit combien d'elle-même y va, pas combien de temps elle dure.
  Un synthétiseur peut envoyer sa part dans une salle immobile,
  `still` ; les cordes, la batterie, les parties générées et le bourdon
  ne le peuvent pas. Une salle immobile ne rend pas une note longue
  immobile : chaque répétition de l'écho s'ajoute à la note ou s'en
  retranche en arrivant, et une salle met des secondes à s'établir.
  Moins d'`echo` sur la ligne est ce qu'il reste à demander.
  L'écho propre à une machine se répète comme celui du morceau, avec le
  même nombre de répétitions et le même assourdissement. Les cordes n'ont
  ni chorus ni saturation à elles, et les fûts partagent leurs
  effets. Une partie générée qui joue un synthétiseur a son `drive`, son
  `crush`, son `downsample` et son chorus, pas son écho ni sa part de
  réverbération.
- Ce qui use un son, `crush` et `downsample`, appartient à un
  synthétiseur ou à la batterie : les cordes ne sont pas usées, ni une
  ligne sur un instrument enregistré, ni un passage entier. Chacun se
  règle par une quantité, pas par un nombre de bits ou de lectures par
  seconde. Et rien n'arrondit l'escalier d'un son lu lentement, comme le
  faisait le filtre après un vieux convertisseur : c'est le son d'un
  convertisseur nu.
- Une séquence et un solo ont un `pan` ; le morceau ne place rien
  d'autre : la basse, la nappe, les cordes, la batterie, l'écho et une
  ligne confiée à un instrument restent là où le moteur les met. Une
  seconde ligne ne suit pas sa première quand on la déplace.
- Un tambour a un niveau et un kit à lui, et rien de plus : les six
  partagent un seul `drive`, une seule usure, une seule part d'écho et de
  salle. Sur la batterie enregistrée, le niveau d'un tambour est pris au
  moment où il est frappé : une courbe le déplace d'un coup au suivant,
  pas pendant qu'un coup sonne. Le clap, le charleston ouvert et la
  cymbale ne sont qu'à la boîte : la batterie enregistrée et le tambour à
  main n'en ont pas. Et aucune batterie n'a de tom, de ride ni de seconde
  cymbale : un tom est un instrument qu'on donne à une ligne de notes, pas
  un tambour de grille.
- Trois forces de note seulement.
- Toute note est l'une des douze du clavier : un `tuning` déplace les
  douze, mais il n'y a aucune note entre deux, ni d'accord à soi écrit en
  rapports. Un accord vaut pour tout le morceau et est bâti sur une seule
  note : il ne suit pas les accords joués, comme le fait un chœur, et une
  section ne peut pas en changer. Les instruments échantillonnés restent
  sur les pas égaux du clavier.
- Un glissé a une seule durée pour tout le morceau : une note ne peut pas
  glisser plus lentement qu'une autre.
- Le vent a une seule couleur pour tout le morceau : une section ne peut
  pas en prendre une autre, et un sifflement ne peut donc pas être gardé
  pour un seul passage. Et les quatre n'ont pas le même niveau pour un
  même `wind` : une couleur changée demande de régler à nouveau ses
  niveaux.
- Un nuage de grains est fait des quatre dernières secondes de son
  propre son, et de rien d'autre : ni d'un enregistrement qu'aucune ligne
  ne joue, ni d'un autre son du morceau. Les six synthétiseurs en ont un,
  et une ligne à qui
  l'on donne un instrument aussi, quel qu'il soit : son nuage est
  alors fait de ce que joue cet instrument ; les cordes, la batterie et
  une partie générée n'en ont pas. Ses grains sont joués tels quels ou
  une octave au-dessus,
  jamais plus lentement ni à l'envers, et environ huit à la fois, ce
  qui ne se règle pas. Les grains d'une note tenue sont cette note
  plusieurs fois, et leur somme monte et retombe un peu quand l'un cède
  la place au suivant : lentement avec des grains longs, en
  papillotement avec des grains courts. Il est posé à côté du son : pour entendre le nuage
  seul, retenez-le et laissez le son s'arrêter.
- L'onde `table` a trois tables, et ce sont celles du moteur : un morceau
  ne peut pas dessiner la sienne, ni en lire une dans un enregistrement.
  Une table a huit formes d'au plus soixante-quatre harmoniques.
  L'endroit où elle est lue est le même pour tous les oscillateurs
  d'une note. Une note l'emmène en s'ouvrant et en se refermant, avec
  `travel`, mais la force de sa frappe ne le déplace pas.
- La saturation est celle de chaque note, et les cordes n'en ont pas.
  Seules la nappe et une ligne `like pad` saturent un accord comme un
  seul son, par `grind`, qui a une seule courbe et un seul
  haut-parleur, ceux du moteur : rien ne choisit comment il mord ni à
  quel point il est sourd. Une partie que le moteur compose sur le
  synthétiseur de la nappe n'en a pas. La saturation n'a pas de coupe plus plate que `soft` après le filtre :
  poussé au bout, `soft` est déjà presque plat.
- L'onde `fm` a un son qui en tord un autre, et une lame. La lame est
  celle du moteur : son rapport, de combien elle est tordue et à quelle
  vitesse elle meurt ne se règlent pas, seulement combien il y en a. Un
  son ne peut pas se tordre lui-même.
- Un synthétiseur n'a qu'une forme pour ses deux oscillateurs et un seul
  filtre, qui s'ouvre et se referme mais ne peut pas rester ouvert le temps
  d'une note. Le balancement de la largeur d'un carré n'a qu'une allure.
- Les sons de la boîte à rythmes existent en cinq factures, `box`,
  `deep`, `dry`, `hard` et `gated`. Un tambour se prend à l'une ou à
  l'autre tel qu'il est : aucun ne s'accorde, ne s'allonge ni ne se
  raccourcit, et le temps qu'une porte tient une caisse claire ne se
  règle pas.
- `length` est pour une ligne de notes seules. La nappe tient un accord
  pendant toute sa durée écrite, et les cordes jusqu'au suivant : ni l'une
  ni les autres ne se détachent, et la batterie ne se coupe pas.
- Une ligne à qui l'on donne un instrument s'en tient à ce qu'un instrument
  peut prendre : elle n'a ni écho à bande ni glissé, elle n'est pas placée
  au casque comme l'est son synthétiseur, et son instrument ne peut pas
  changer d'une section à l'autre. La nappe ne peut pas en recevoir un, et
  les cordes n'en reçoivent un que pour leurs accords : il est frappé à la
  force habituelle, sans marque sur un accord pour le jouer plus fort ou
  plus doux. Une ligne ne peut pas non plus recevoir l'un des six
  instruments qu'une boucle fabrique pour elle-même : `pad`, `strings`,
  `flute`, `reed`, `glass` ou `pluck`.
- Un enregistrement venu de l'extérieur ne s'allonge ni ne se raccourcit
  sans que sa hauteur bouge, et le moteur ne connaît pas son tempo, donc
  rien ne le cale sur les mesures d'un morceau. Ses tranches sont des
  parts égales de ce qui se trouve entre l'endroit où ses notes le
  prennent et sa fin : rien n'y cherche les coups, une tranche a l'allure
  à laquelle elle a été faite, et il y en a soixante-quatre au plus, dont
  une ligne atteint celles que ses notes peuvent nommer. Une note se lit
  à l'endroit ou à l'envers d'un bloc, à une seule allure : l'allure ne
  bouge pas à l'intérieur d'une note, donc pas de scratch. Il n'a qu'un
  canal, au milieu, et son fichier est en 16 bits. Ni une partie générée
  ni les grilles de batterie ne peuvent en recevoir un ; `check` et le
  lecteur de bureau ne reçoivent pas d'enregistrements, et lisent une
  telle ligne comme un silence.
- Une voix façonne le synthétiseur d'une ligne de notes seules : la
  nappe, les cordes, la batterie et une partie générée n'en ont pas, ni
  une ligne à qui l'on donne un instrument, que son synthétiseur ne joue
  plus. C'est un seul enregistrement par ligne, le même dans toutes les
  sections, lu à partir de `from` secondes chaque fois qu'une section
  commence, à l'allure où il a été fait : rien ne le place plus tard
  dans une section que son début, ne le coupe en syllabes ni ne les dit
  dans un autre ordre. Les bandes sont celles du moteur, réparties
  également d'une voix grave à l'endroit où finissent les consonnes, et
  aussi larges qu'elles sont écartées : aucune ne s'accorde ni ne se
  monte seule. Le moteur ne distingue pas une consonne d'une voyelle :
  `consonants` laisse passer l'aigu de la voix tout le temps qu'elle
  parle. Un nombre de bandes déplacé par une courbe fait repartir toutes
  les bandes du repos, ce qui s'entend. `check` et le lecteur de bureau
  ne reçoivent pas d'enregistrements, et entendent une telle ligne comme
  elle est écrite.
- Au casque, chaque machine d'un morceau écrit a sa place autour de la
  tête : la séquence à gauche, le solo à droite, leurs échos loin de l'autre
  côté, les cordes larges, la batterie comme un kit vu de face, et un vent
  qui tourne. Ces places sont celles du moteur : un morceau ne peut pas les
  choisir. Le groupe lofi et le bourdon sont placés en bloc, comme depuis
  des enceintes devant soi.
- L'exemple `play` place le son autour de l'auditeur quand la sortie est un
  casque et le laisse en stéréo ordinaire sinon. Il se fie au nom de la
  sortie (« AirPods », « Headphones », « Casque »…), ce qui est une
  supposition : `--binaural` et `--stereo` la corrigent. Le moteur lui-même
  ne regarde pas : c'est à qui le construit de dire ce qu'il veut.

**L'arpégiateur**

- Un seul arpégiateur par section, et seulement sur le synthétiseur de la
  séquence.
- Des notes de l'accord uniquement : il ne peut pas jouer une note de passage
  entre deux d'entre elles.
- Une note variée se déplace d'un rang, jamais plus, et rien d'autre ne varie
  dans le motif : ni son rythme, ni ses accents.
- Pas de figures toutes faites comme « montant » ou « aller-retour » : le
  motif s'écrit toujours.
- Ses réglages ne peuvent pas suivre une courbe.

**Mélange d'écrit et de généré**

- Une boucle prend sa note quand elle commence, et la garde. Elle lit les
  accords sur lesquels elle sera tenue pour en choisir une qui dure, mais
  pas les notes des lignes écrites : une note tenue sous une mélodie peut
  encore se trouver à un demi-ton d'elle. Et devant un choix de sections
  elle les évite toutes : elle peut écarter une note que la section jouée
  aurait laissée en paix.
- Une grille retarde une note jusqu'à un pas ; elle ne la fait pas swinguer
  et ne peut pas demander une place dans la mesure, comme le deuxième temps.
- Un changement de tonalité d'une section à l'autre n'est pas préparé :
  une boucle lit les accords sur lesquels elle sera tenue, pas la
  tonalité qui vient, et une note lancée juste avant le changement
  continue donc de sonner sur la nouvelle tonalité. La tonalité en tête
  d'un tel morceau doit nommer une gamme ; seule une section tient une
  tonique seule. L'humeur d'une section est prise à l'entrée, d'un coup
  pour la densité et l'intensité : seule une courbe les fait bouger
  lentement.
- Un bourdon ne peut pas être seul sous des sections écrites : un morceau
  qui a un bourdon doit avoir une partie, sinon il est refusé.
- Une section règle le niveau d'une partie, pas son registre ni sa densité,
  et ce niveau ne peut pas suivre une courbe : il change avec la section.
- Le groupe suit un accord écrit comme un degré, et aucun autre : un
  accord épelé note par note n'est suivi que par les boucles. Une section
  ne peut donc pas donner au groupe un accord hors de la tonalité, d'autres
  notes que celles que la gamme pose sur un degré, ni une autre note que la
  fondamentale pour la basse ; et un accord pour le groupe dure des mesures
  entières. Des accords écrits sont les mêmes chaque fois que leur section
  est jouée, une piste `chords` n'ayant qu'une version : pour des accords
  qui changent d'un passage à l'autre, écrivez une seconde section, `like`
  la première, avec d'autres accords, et laissez la ligne `play` choisir
  entre les deux. Rien n'écrit de notes pour le piano électrique.
- Une section règle le niveau d'un musicien, pas ce qu'il joue : on ne peut
  pas demander au piano de plaquer plutôt que de parcourir ici, ni à la
  batterie de jouer à demi-temps.
- Les règles du groupe, comme les parties, ne sont pas rechargées pendant
  que le morceau joue.

**Grooves**

- Les variations de la batterie ne sont pas dans le fichier : la grosse
  caisse sur le premier temps, la caisse claire sur le contretemps, et la
  fréquence de chaque coup en plus sont toujours dans le moteur. De même
  les chances que le piano et la basse jouent un pas donné, et la forme du
  motif de la mélodie.
- Le groupe ne se change pas : pas d'autre instrument, et pas de niveau pour
  le piano, la basse ou la batterie.
- La tonalité ne s'écrit pas, et l'usure de la bande, son pleurage et ses
  craquements ne se règlent pas.
- Un groove n'est pas rechargé pendant qu'il joue.

**Morceaux générés**

- L'allure de l'harmonie ne s'écrit pas : un morceau nomme sa tonalité et y
  reste, ou laisse tonalité, mode et dérive à la graine, à l'atmosphère et à
  l'intensité.
- Les instruments échantillonnés demandent une banque que le moteur ne
  fournit pas, et une construction avec l'option `soundfont`. Seules les
  banques générales rangées selon General MIDI sont comprises, au format
  SF2 ; le SF3 compressé n'est pas lu.
- Une partie n'a qu'un réglage de son pour son instrument échantillonné et
  pour son remplaçant : `brightness 0.7` s'applique à celui qui joue.
- Le `level` d'une partie sur un instrument enregistré ou frappé est la
  force avec laquelle elle est jouée, et rien d'autre : seule une ligne
  écrite met son `strike` à part.
- Une note échantillonnée tombe sur l'une des douze notes du clavier, et
  part à une milliseconde près de son instant, pas sur sa trame exacte.
- Un instrument ne se fabrique pas dans le fichier : une partie règle la
  brillance, le souffle et le vibrato, mais pas les harmoniques ni les
  partiels eux-mêmes.
- `breath` ne fait rien sur `keys`, `piano`, `ensemble` et les
  synthétiseurs, et le vibrato d'un synthétiseur garde sa propre vitesse.
- Une partie sur un synthétiseur partage le son de la piste écrite du même
  nom : les deux ne se règlent pas séparément.
- La place d'une boucle entre la gauche et la droite ne se choisit pas.
- La lente respiration du bourdon ne se règle pas, et elle n'a que cinq
  rythmes : au-delà de cinq couches, des couches les partagent.
- Les parties, le bourdon et la tonalité ne sont pas rechargés pendant que
  le morceau joue.

**Outillage**

- Le rechargement garde la place par section et par pas. Si les sections
  situées avant la tête de lecture ont changé de longueur, il ne retombe pas
  sur la même musique.
- Un réglage de son modifié pendant qu'une note est tenue s'entend à la note
  suivante, pas sur celle qui sonne.
- Au-delà de 32 événements commençant sur un même pas, les suivants sont
  ignorés sans message.
