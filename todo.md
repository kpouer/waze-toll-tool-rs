# TODO — anomalies relevées

## Prix faux ou perdus (priorité haute)

- [X] **PRIX-01** — **Un fichier de prix entier est ignoré** : `prices/france/triangle/car/2020_ASF-A11-A28-A81-A85.tsv`, ligne 20 : une cellule vide avant `PEAGE d'ARGENTAN`. Le parseur triangle abandonne tout le fichier (`.ok()?`), avec un simple `error!` dans le journal. → `src/price_catalogs/parser/triangle_price_parser.rs:53`
- [X] **PRIX-02** — **Stations nommées `.`** : des colonnes en trop font que le dernier champ, `.`, est pris comme nom à la place de `PEAGE d'ARGENTAN` (L20) ou `PELLOUAILLES-LES-VIGNES` (L31). Fichiers `ASF-A11-A28-A81-A85.tsv` (`src/price_catalogs/parser/triangle_price_parser.rs`) :
  - `car/` : L20 et L31 ;
  - `car/2020_…` : L31 ;
  - `motorcycle/` : L20 ;
  - `motorcycle/2020_…` : L31.
- [X] **PRIX-03** — **Nom tronqué** : `2020_Sanef-A4-A26-sud.tsv` (car), ligne 8 : la station est lue `OUEST` au lieu de `REIMS OUEST (THILLOIS)`. → `src/price_catalogs/parser/triangle_price_parser.rs`
- [ ] **PRIX-04** — **Prix inconnu écrit `0.0` dans la matrice** (`price_result.rs`) : dans le JSON produit, il est indiscernable d'un trajet gratuit. → `src/price_catalogs/price_result.rs:67`
- [X] **PRIX-06** — **Toutes les matrices existantes sont supprimées** avant recalcul (`update_matrix`), y compris celles des péages sans règle `entry_exit_price`, qui ne sont pas reconstruites. → `src/gui/update_matrix/mod.rs:93`, `crates/waze-toll-model/src/toll.rs:48`

## Plantages possibles

- [X] **PANIC-04** — Parseur `onedirmatrix` : panique sur un fichier vide (`line_tokens[0]`). → `src/price_catalogs/parser/matrix_price_parser.rs:39`

## Interface

- [X] **UI-01** — **« Refresh prices » efface la saisie** : le passage à `LoadState::Loading` détruit les pages (JSON collé, résultat, audit, filtres). Un échec du rafraîchissement laisse seulement l'écran d'erreur. → `src/toll_app.rs:161`
- [X] **UI-02** — Explore : le tableau est vide au démarrage, tant qu'on n'a touché ni un filtre ni le pays (`search()` n'est pas appelé). → `src/gui/toll_explorer.rs:83`
- [ ] **UI-03** — Update matrix : le pays est codé en dur (`"france"`), sans sélecteur. → `src/gui/update_matrix/mod.rs:57`
- [X] **UI-04** — Update matrix : « Copy » est actif même sans résultat, et l'ancien résultat reste affiché après une modification du JSON source. → `src/gui/update_matrix/mod.rs:211`
- [X] **UI-05** — Un JSON sans rapport (`{}`) est accepté comme une liste de péages vide, à cause de `#[serde(default)]`. → `crates/waze-toll-model/src/toll.rs:39`
- [X] **UI-06** — Libellés mélangés français / anglais (fenêtre « Erreur », le reste en anglais). → `src/gui/update_matrix/mod.rs:223`

## Réseau et cache

- [X] **NET-01** — Pas de délai maximal sur les requêtes `ureq` : le chargement peut rester bloqué. → `src/price_catalogs/price_source.rs:182`, `src/price_catalogs/price_source.rs:351`
- [X] **NET-02** — Si le cache est périmé et que le téléchargement échoue, le chargement échoue au lieu d'utiliser le cache. → `src/price_catalogs/price_source.rs:157`
- [X] **NET-03** — Une entrée zip de plus de 64 Mio est tronquée en silence. → `src/price_catalogs/price_source.rs:321`

## CI et maintenance

- [ ] **CI-01** — La validation des prix est commentée dans `publish-prices.yml`. La commande prévue (`cargo test --lib price_source`) ne vérifierait d'ailleurs pas les fichiers de prix : ajouter un test qui parse tout `prices/`. → `.github/workflows/publish-prices.yml:25`
- [ ] **CI-02** — `pages.yml` est uniquement manuel : après un changement dans `prices/`, la version web garde l'ancien `france.zip`. → `.github/workflows/pages.yml:7`
- [ ] **CI-03** — Aucun workflow ne lance les tests ni clippy. → `.github/workflows/`
- [ ] **CI-04** — 5 avertissements clippy (trop d'arguments, référence inutile, closure redondante, `if` à fusionner, `let` avant retour). → `src/price_catalogs.rs:30`, `src/price_catalogs/parser/flat_price_parser.rs:76`, `src/price_catalogs/price_source.rs:310`
- [ ] **CI-05** — Code mort : `dump_price_items` commenté, compteurs d'`Audit` jamais lus, `Sections::index` inutilisé, double appel `zoom_with_ctrl` dans `map_view.rs`. → `src/gui/toll_explorer.rs:166`, `src/audit.rs:59`, `crates/waze-toll-model/src/section.rs:50`, `src/gui/map_view.rs:63`
- [ ] **CI-06** — Pas de README.
