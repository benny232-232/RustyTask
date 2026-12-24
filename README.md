# RustyTask

RustyTask est un gestionnaire de tâches simple en ligne de commande, écrit en Rust.
Il n'utilise aucune bibliothèque externe. Les tâches sont stockées dans un fichier texte `tasks.tsv` dans le dossier courant.

Fonctions : édition des tâches, dates d'échéance avec repérage des retards, priorités, tri, recherche par mot, import et export en CSV ou en JSON, et écriture sûre du fichier.

## Prérequis et installation de Rust

Il faut Rust avec la chaîne **GNU** (`stable-x86_64-pc-windows-gnu`).
Cette chaîne inclut son propre éditeur de liens (le programme qui assemble le fichier `.exe`). La chaîne MSVC par défaut a besoin de Visual Studio Build Tools, qui ne sont pas toujours installés.

1. Téléchargez et lancez l'installateur officiel de rustup : https://rustup.rs
   Sur Windows, vous pouvez aussi ouvrir PowerShell et lancer :

   ```powershell
   winget install Rustlang.Rustup
   ```

2. Installez la chaîne GNU et mettez-la par défaut :

   ```bash
   rustup toolchain install stable-x86_64-pc-windows-gnu --profile minimal
   rustup default stable-x86_64-pc-windows-gnu
   ```

   Sur Linux ou macOS, la chaîne par défaut convient. L'installation normale de rustup suffit.

3. Rouvrez votre terminal, puis vérifiez l'installation :

   ```bash
   cargo --version
   rustc --version
   ```

## Compilation

Dans le dossier du projet :

```bash
cargo build --release
```

Le programme est créé dans `target/release/` :

- Windows : `target\release\rustytask.exe`
- Linux et macOS : `target/release/rustytask`

Pour l'essayer sans l'installer, vous pouvez aussi lancer `cargo run -- <commande>`.
Par exemple : `cargo run -- add "Acheter du pain"`.

### Binaire prêt à l'emploi (Windows)

Le fichier `rustytask.exe` à la racine du dépôt est le programme déjà compilé pour Windows 64 bits (chaîne GNU).
Il se lance directement, sans installer Rust :

```powershell
.\rustytask.exe add "Acheter du pain"
.\rustytask.exe list all
```

Le même binaire est joint à la version v0.2.0 dans la page des releases GitHub.

Dans les exemples ci-dessous, remplacez `rustytask` par `.\target\release\rustytask.exe` sous Windows (PowerShell) ou par `./target/release/rustytask` sous Linux et macOS.

## Tests

Le projet contient des tests automatiques. Lancez-les avec :

```bash
cargo test
```

## Commandes

### `add <titre>` — ajouter une tâche

Ajoute une tâche à faire et lui donne le prochain numéro libre.
Les mots du titre sont joints par des espaces.

Options :

- `--due AAAA-MM-JJ` : ajoute une date d'échéance (par exemple `2027-01-15`).
- `--priority haute|normale|basse` : ajoute une priorité. La priorité par défaut est `normale`.

```bash
rustytask add Acheter du pain
# Tâche 1 ajoutée : Acheter du pain

rustytask add "Finir le rapport" --due 2027-01-15 --priority haute
# Tâche 2 ajoutée : Finir le rapport
```

Un titre vide, une date invalide, une priorité inconnue ou une option inconnue sont refusés avec un message d'erreur.

### `list [all|todo|done] [--sort id|due|priority] [--grep <mot>]` — lister les tâches

Affiche les tâches avec leur numéro.
Une case vide `[ ]` veut dire « à faire ». Une case cochée `[x]` veut dire « terminée ».

Chaque tâche peut porter des étiquettes après son titre :

- `[haute]` ou `[basse]` : la priorité, quand elle n'est pas `normale` ;
- `[échéance 2027-01-15]` : la date d'échéance ;
- `[EN RETARD 2020-01-01]` : la date d'échéance est dépassée et la tâche n'est pas terminée.

Filtres :

- `all` : toutes les tâches.
- `todo` : seulement les tâches à faire. C'est le filtre par défaut.
- `done` : seulement les tâches terminées.

Options :

- `--sort id` : trie par numéro. C'est le tri par défaut.
- `--sort due` : trie par date d'échéance, la plus proche d'abord. Les tâches sans date viennent à la fin.
- `--sort priority` : trie par priorité (`haute`, puis `normale`, puis `basse`).
- `--grep <mot>` : garde seulement les tâches dont le titre contient ce mot. La casse n'a pas d'importance.

```bash
rustytask list all --sort due
#   1 [ ] Acheter du pain [haute] [EN RETARD 2020-01-01]
#   2 [x] Finir le rapport [haute] [échéance 2027-01-15]
#   3 [ ] Réparer le vélo [basse]

rustytask list --grep rapport
#   2 [x] Finir le rapport [haute] [échéance 2027-01-15]

rustytask list done
rustytask list all --sort priority
```

Quand la liste est vide, la commande affiche `Aucune tâche.`

### `edit <id> [<nouveau titre>] [--due AAAA-MM-JJ|none] [--priority ...]` — modifier une tâche

Change le titre, la date d'échéance ou la priorité d'une tâche. L'état (à faire ou terminée) ne change pas.

- Donnez un titre pour le remplacer.
- `--due AAAA-MM-JJ` change la date. `--due none` retire la date.
- `--priority haute|normale|basse` change la priorité.

```bash
rustytask edit 2 Finir le rapport final
# Tâche 2 modifiée.

rustytask edit 2 --due 2027-02-01
rustytask edit 3 --due none --priority haute
```

Il faut donner au moins un titre, une date ou une priorité.

### `done <id>` — terminer une tâche

Marque la tâche comme terminée.

```bash
rustytask done 2
# Tâche 2 terminée.
```

### `undone <id>` — remettre une tâche à faire

Annule la terminaison d'une tâche.

```bash
rustytask undone 2
# Tâche 2 remise à faire.
```

### `remove <id>` — supprimer une tâche

Supprime une tâche, terminée ou non. Les numéros des autres tâches ne changent pas.

```bash
rustytask remove 3
# Tâche 3 supprimée.
```

### `clear` — supprimer les tâches terminées

Supprime toutes les tâches marquées comme terminées.

```bash
rustytask clear
# 1 tâche(s) terminée(s) supprimée(s).
```

### `export <fichier>` — exporter les tâches

Écrit toutes les tâches dans un fichier. Le format dépend de l'extension :

- `.json` : un tableau d'objets JSON ;
- toute autre extension, par exemple `.csv` : un tableau CSV avec l'en-tête `id,done,priority,due,title`.

```bash
rustytask export taches.json
# 4 tâche(s) exportée(s) vers taches.json.

rustytask export taches.csv
```

Exemple de CSV :

```csv
id,done,priority,due,title
1,0,haute,2020-01-01,Acheter du pain
2,0,normale,2027-01-10,Finir le rapport final
4,0,normale,2027-03-01,"Relire, le rapport"
```

Exemple de JSON :

```json
[
  {
    "id": 1,
    "done": false,
    "priority": "haute",
    "due": "2020-01-01",
    "title": "Acheter du pain"
  }
]
```

### `import <fichier>` — importer des tâches

Lit un fichier `.json` ou `.csv` (même format que `export`) et **remplace toute la liste** par son contenu.
Sans extension `.json`, le fichier est lu comme un CSV.

Dans un CSV, `done` accepte `1`/`0` ou `true`/`false`. Dans les deux formats, `due` peut être une date `AAAA-MM-JJ`, `-` ou `null` (pas de date).

```bash
rustytask import taches.csv
# 4 tâche(s) importée(s). La liste a été remplacée.
```

Un fichier invalide est refusé avec un message d'erreur, et la liste actuelle n'est pas modifiée.

### `help` — afficher l'aide

Affiche la liste des commandes. C'est aussi ce qui s'affiche quand vous lancez `rustytask` sans argument.

```bash
rustytask help
```

## Erreurs

Si une commande échoue, RustyTask affiche un message sur la sortie d'erreur et renvoie le code de sortie 1.
Par exemple : identifiant manquant ou invalide, tâche introuvable, titre manquant, date invalide, commande inconnue.

```bash
rustytask done 99
# Erreur : tâche 99 introuvable
```

## Fichier de stockage

Par défaut, les tâches sont enregistrées dans `tasks.tsv`, dans le dossier courant.
Chaque ligne contient cinq champs séparés par une tabulation : le numéro, l'état (`0` à faire, `1` terminée), la priorité, la date d'échéance (`-` si aucune) et le titre.
Les fichiers à l'ancien format (trois champs) sont encore lus : la priorité vaut alors `normale` et il n'y a pas de date.

Le fichier est écrit dans un fichier temporaire, puis renommé. Une coupure pendant l'écriture ne vide donc pas la liste.

Pour choisir un autre fichier, définissez la variable d'environnement `RUSTYTASK_FILE` :

```bash
# Linux et macOS
RUSTYTASK_FILE=~/mes-taches.tsv rustytask add "Essai"

# PowerShell
$env:RUSTYTASK_FILE = "$HOME\mes-taches.tsv"; .\target\release\rustytask.exe add "Essai"
```
