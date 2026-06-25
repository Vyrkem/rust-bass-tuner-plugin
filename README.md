# Bass Tuner 🎸

Un accordeur chromatique pour basse sous forme de plugin audio. Écrit en Rust avec [nih-plug](https://github.com/robbert-vdh/nih-plug). Compatible CLAP et VST3.

![status](https://img.shields.io/badge/status-WIP-orange) ![rust](https://img.shields.io/badge/rust-edition_2024-blue) ![platform](https://img.shields.io/badge/platform-linux-lightgrey)

## Fonctionnalités

- 🎯 Détection de hauteur par algorithme **YIN** (très précis sur les fréquences basses)
- 🎨 UI avec aiguille colorée : vert (juste) / jaune (proche) / rouge (désaccordé)
- 🔇 Détection automatique du silence
- ⚡ Architecture multi-thread temps-réel (aucun glitch audio)
- 📦 Compatible **CLAP** et **VST3**

## Démo

> *Capture d'écran à venir*

```
       E2
   +12.3 cents
 ━━━━━┃━━━━━━━━
-50  0  +50
```

---

## Sommaire

- [Installation depuis les sources](#installation-depuis-les-sources)
  - [Prérequis](#prérequis)
  - [Cloner le projet](#cloner-le-projet)
  - [Compiler](#compiler)
- [Installer le plugin dans ton DAW](#installer-le-plugin-dans-ton-daw)
  - [Linux](#linux)
  - [macOS](#macos)
  - [Windows](#windows)
- [Utilisation](#utilisation)
  - [Dans Bitwig](#dans-bitwig)
  - [Dans Reaper](#dans-reaper)
  - [Tester sans DAW](#tester-sans-daw)
- [Architecture](#architecture)
- [Dépannage](#dépannage)
- [Contribution](#contribution)

---

## Installation depuis les sources

### Prérequis

1. **Rust** (stable, édition 2024) — installe via [rustup](https://rustup.rs/) :
   ```sh
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```
   Vérifie ensuite :
   ```sh
   rustc --version  # doit afficher >= 1.85
   ```

2. **Git** :
   ```sh
   # Arch / Manjaro
   sudo pacman -S git
   # Debian / Ubuntu
   sudo apt install git
   # Fedora
   sudo dnf install git
   ```

3. **Dépendances système** (Linux uniquement, pour l'UI egui) :

   **Arch / Manjaro :**
   ```sh
   sudo pacman -S libxcb libxkbcommon wayland
   ```

   **Debian / Ubuntu :**
   ```sh
   sudo apt install libxcb1-dev libxkbcommon-dev libwayland-dev \
                    libx11-dev libxcursor-dev libxrandr-dev libxi-dev \
                    libgl1-mesa-dev
   ```

   **Fedora :**
   ```sh
   sudo dnf install libxcb-devel libxkbcommon-devel wayland-devel \
                    libX11-devel libXcursor-devel libXrandr-devel libXi-devel \
                    mesa-libGL-devel
   ```

### Cloner le projet

```sh
git clone https://github.com/Vyrkem/rust-bass-tuner-plugin.git
cd rust-bass-tuner-plugin/bass-tuner
```

### Compiler

```sh
cargo build --release
```

La première compilation peut prendre **5 à 10 minutes** (nih-plug et egui sont volumineux). Les compilations suivantes seront beaucoup plus rapides.

À la fin tu obtiens :
- **Linux** : `target/release/libbass_tuner.so`
- **macOS** : `target/release/libbass_tuner.dylib`
- **Windows** : `target/release/bass_tuner.dll`

---

## Installer le plugin dans ton DAW

### Linux

#### CLAP (recommandé, plus simple)

```sh
mkdir -p ~/.clap
cp target/release/libbass_tuner.so ~/.clap/bass-tuner.clap
```

#### VST3

```sh
mkdir -p ~/.vst3/bass-tuner.vst3/Contents/x86_64-linux
cp target/release/libbass_tuner.so \
   ~/.vst3/bass-tuner.vst3/Contents/x86_64-linux/bass-tuner.so
```

### macOS

#### CLAP

```sh
mkdir -p ~/Library/Audio/Plug-Ins/CLAP
cp target/release/libbass_tuner.dylib \
   ~/Library/Audio/Plug-Ins/CLAP/bass-tuner.clap
```

#### VST3

```sh
mkdir -p ~/Library/Audio/Plug-Ins/VST3/bass-tuner.vst3/Contents/MacOS
cp target/release/libbass_tuner.dylib \
   ~/Library/Audio/Plug-Ins/VST3/bass-tuner.vst3/Contents/MacOS/bass-tuner
```

> ⚠️ Sur Apple Silicon (M1/M2/M3), tu devras peut-être créer `Contents/MacOS-arm64` au lieu de `MacOS`. Compile aussi avec `cargo build --release --target aarch64-apple-darwin` si nécessaire.

### Windows

#### CLAP

Copie `bass_tuner.dll` (depuis `target\release\`) et renomme-le en `bass-tuner.clap` dans :
```
C:\Program Files\Common Files\CLAP\
```

#### VST3

Crée la structure :
```
C:\Program Files\Common Files\VST3\bass-tuner.vst3\Contents\x86_64-win\bass-tuner.vst3
```

Et copie `bass_tuner.dll` dedans en le renommant `bass-tuner.vst3`.

> Sous PowerShell :
> ```powershell
> $dest = "C:\Program Files\Common Files\VST3\bass-tuner.vst3\Contents\x86_64-win"
> New-Item -ItemType Directory -Path $dest -Force
> Copy-Item "target\release\bass_tuner.dll" "$dest\bass-tuner.vst3"
> ```

---

## Utilisation

### Dans Bitwig

1. **Studio I/O → Settings → Locations → Plug-ins** : assure-toi que `~/.clap` (Linux) ou les chemins par défaut sont activés.
2. Clique sur **Rescan** en bas du panneau plugins.
3. Cherche **Bass Tuner** dans le panneau de droite (catégorie *Analyzer* ou *Utility*).
4. Drag & drop sur la piste de ta basse, **en tant qu'insert effect** (pas en send).
5. Joue une note. La note détectée apparaît, avec l'écart en cents.

### Dans Reaper

1. **Options → Preferences → Plug-ins → VST** : ajoute `~/.vst3` au scan path si pas déjà.
2. **Options → Preferences → Plug-ins → CLAP** (si version récente de Reaper) : pareil pour `~/.clap`.
3. **FX** sur ta piste de basse → **Add** → cherche `Bass Tuner`.

### Tester sans DAW

Le projet inclut un binaire qui analyse un fichier WAV :

```sh
cargo run --release --bin test_tuner -- chemin/vers/sample.wav
```

Exemple de sortie :
```
0.00s → E2  +2.3 cents  (82.6 Hz)
0.05s → E2  +1.8 cents  (82.5 Hz)
0.10s → E2  +2.1 cents  (82.6 Hz)
...
```

Tu peux générer un sample de test avec sox :
```sh
sox -d -r 44100 -c 1 -b 16 sample.wav trim 0 5
```
(branche ta basse en entrée et joue pendant 5 secondes)

---

## Architecture

Le plugin tourne sur trois threads pour respecter les contraintes temps-réel :

```
┌──────────────┐   triple_buffer   ┌──────────────┐   atomics    ┌──────────┐
│ Thread Audio │ ────(SPSC)──────→ │ Thread Worker│ ───────────→ │ Thread UI│
│  (rt-safe)   │                   │   (YIN)      │              │  (egui)  │
└──────────────┘                   └──────────────┘              └──────────┘
   process()                          analyse                       redraw
```

- **Thread audio** : juste un memcpy dans un ring buffer, zéro allocation, zéro lock
- **Thread worker** : YIN tourne ici (coûteux mais hors du chemin critique), à ~40 Hz
- **Thread UI** : egui lit les atomiques mises à jour par le worker

Pour les détails, voir les commentaires dans `src/lib.rs`.

### Paramètres internes

| Paramètre | Valeur | Modifiable dans |
|---|---|---|
| Taille du buffer d'analyse | 4096 samples | `lib.rs` const `FFT_SIZE` |
| Période d'analyse | 25 ms | `lib.rs` `thread::sleep` |
| Seuil YIN | 0.15 | `lib.rs` appel à `yin_detect` |
| Seuil de silence (RMS) | 0.005 | `lib.rs` condition `rms < 0.005` |
| Coefficient de lissage | α = 0.3 | `lib.rs` `0.3 * cents + 0.7 * ...` |

---

## Dépannage

### Le plugin n'apparaît pas dans le DAW

- Vérifie que tu as bien compilé en `--release` (pas debug)
- Vérifie le chemin d'installation (`~/.clap` ou `~/.vst3` exactement)
- Force le rescan dans le DAW
- Sur Linux, lance le DAW depuis un terminal pour voir les logs : un message d'erreur peut indiquer une dépendance manquante

### "Permission denied" à l'installation

Tu n'as pas besoin de `sudo` pour `~/.clap` ou `~/.vst3` (ce sont tes dossiers personnels). Si tu veux installer en système (pour tous les utilisateurs) :
```sh
sudo cp target/release/libbass_tuner.so /usr/lib/clap/bass-tuner.clap
```

### Le plugin glitch / crackle

Devrait être réglé avec l'architecture multi-thread. Si ça arrive encore :
- Augmente la taille du buffer dans ton DAW (128 → 256 → 512 samples)
- Vérifie la latence du DAW (`xrun` dans la console JACK ?)
- Lance avec `RUST_LOG=info` pour voir les logs nih-plug

### La note détectée est fausse / saute d'une octave

YIN se trompe parfois sur les sons riches. Essaie :
- De jouer plus fort (meilleur ratio signal/bruit)
- D'ajuster le seuil YIN dans `lib.rs` (0.10 = plus strict)
- D'augmenter `FFT_SIZE` à 8192 (mais double la latence)

### Erreur de compilation `error: linker cc not found`

Installe les outils de build :
```sh
# Arch
sudo pacman -S base-devel
# Debian/Ubuntu
sudo apt install build-essential
# Fedora
sudo dnf groupinstall "Development Tools"
```

### Erreur `failed to run custom build command for x11-dl`

Tu n'as pas les bibliothèques X11. Reviens à la section [Prérequis](#prérequis) et installe les paquets de dev.

---

## Contribution

Ce projet est un terrain d'apprentissage personnel, mais les PR sont les bienvenues. Quelques idées sur la liste :

- [ ] Bundler proprement avec `cargo xtask`
- [ ] Affichage des cordes à vide de basse (E1, A1, D2, G2)
- [ ] Paramètre utilisateur : référence (440 / 432 Hz)
- [ ] Mode "guitare" (E2-A2-D3-G3-B3-E4)
- [ ] Optimisation SIMD de YIN
- [ ] Tests unitaires sur la détection
- [ ] CI GitHub Actions

## Licence

À définir. Pour l'instant : tout droits réservés. Une licence MIT ou GPLv3 sera ajoutée prochainement.

## Crédits

- Algorithme YIN : *A. de Cheveigné, H. Kawahara — YIN, a fundamental frequency estimator for speech and music*, J. Acoust. Soc. Am. 111 (2002)
- [nih-plug](https://github.com/robbert-vdh/nih-plug) par Robbert van der Helm
- [egui](https://github.com/emilk/egui) par Emil Ernerfeldt
