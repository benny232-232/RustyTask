# RustyTask

RustyTask est un gestionnaire de tâches simple en ligne de commande, écrit en Rust.
Il n'utilise aucune bibliothèque externe. Les tâches sont stockées dans un fichier texte `tasks.tsv` dans le dossier courant.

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

Dans les exemples ci-dessous, remplacez `rustytask` par `.\target\release\rustytask.exe` sous Windows (PowerShell) ou par `./target/release/rustytask` sous Linux et macOS.

## Commandes

### `add <titre>` — ajouter une tâche

Ajoute une tâche à faire et lui donne le prochain numéro libre.
Les mots sont joints par des espaces pour former le titre.

```bash
rustytask add Acheter du pain
# Tâche 1 ajoutée : Acheter du pain

rustytask add "Finir le rapport"
# Tâche 2 ajoutée : Finir le rapport
```

Un titre vide est refusé avec un message d'erreur.

### `list [all|todo|done]` — lister les tâches

Affiche les tâches avec leur numéro.
Une case vide `[ ]` veut dire « à faire ». Une case cochée `[x]` veut dire « terminée ».

```bash
rustytask list
# par défaut : seulement les tâches à faire
#   1 [ ] Acheter du pain
#   3 [ ] Réparer le vélo

rustytask list all
#   1 [ ] Acheter du pain
#   2 [x] Finir le rapport
#   3 [ ] Réparer le vélo

rustytask list todo
#   1 [ ] Acheter du pain
#   3 [ ] Réparer le vélo

rustytask list done
#   2 [x] Finir le rapport
```

Sans filtre, la commande affiche seulement les tâches à faire.
Un filtre autre que `all`, `todo` ou `done` est refusé.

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

### `help` — afficher l'aide

Affiche la liste des commandes. C'est aussi ce qui s'affiche quand vous lancez `rustytask` sans argument.

```bash
rustytask help
```

## Erreurs

Si une commande échoue, RustyTask affiche un message sur la sortie d'erreur et renvoie le code de sortie 1.
Par exemple : identifiant manquant ou invalide, tâche introuvable, titre manquant, commande inconnue.

```bash
rustytask done 99
# Erreur : tâche 99 introuvable
```

## Fichier de stockage

Par défaut, les tâches sont enregistrées dans `tasks.tsv`, dans le dossier courant.
Chaque ligne contient trois champs séparés par une tabulation : le numéro, l'état (`0` à faire, `1` terminée) et le titre.

Pour choisir un autre fichier, définissez la variable d'environnement `RUSTYTASK_FILE` :

```bash
# Linux et macOS
RUSTYTASK_FILE=~/mes-taches.tsv rustytask add "Essai"

# PowerShell
$env:RUSTYTASK_FILE = "$HOME\mes-taches.tsv"; .\target\release\rustytask.exe add "Essai"
```
