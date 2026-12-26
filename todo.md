# TODO — anomalies relevées

## Prix faux ou perdus (priorité haute)

- [ ] **PRIX-01** — **Un fichier de prix entier est ignoré** : `prices/france/triangle/car/2020_ASF-A11-A28-A81-A85.tsv`, ligne 20 : une cellule vide avant `PEAGE d'ARGENTAN`. Le parseur triangle abandonne tout le fichier (`.ok()?`), avec un simple `error!` dans le journal. → `src/price_catalogs/parser/triangle_price_parser.rs:53`
- [ ] **PRIX-02** — **Stations nommées `.`** : des colonnes en trop font que le dernier champ, `.`, est pris comme nom à la place de `PEAGE d'ARGENTAN` (L20) ou `PELLOUAILLES-LES-VIGNES` (L31). Fichiers `ASF-A11-A28-A81-A85.tsv` (`src/price_catalogs/parser/triangle_price_parser.rs`) :
  - `car/` : L20 et L31 ;
  - `car/2020_…` : L31 ;
  - `motorcycle/` : L20 ;
  - `motorcycle/2020_…` : L31.
- [ ] **PRIX-03** — **Nom tronqué** : `2020_Sanef-A4-A26-sud.tsv` (car), ligne 8 : la station est lue `OUEST` au lieu de `REIMS OUEST (THILLOIS)`. → `src/price_catalogs/parser/triangle_price_parser.rs`
- [ ] **PRIX-04** — **Prix inconnu écrit `0.0` dans la matrice** (`price_result.rs`) : dans le JSON produit, il est indiscernable d'un trajet gratuit. → `src/price_catalogs/price_result.rs:81`
- [x] **PRIX-05** — **Un prix connu dans un seul sens est déclaré inconnu** (`price_catalog.rs`, `get_price`) : le test `forward.is_none() || backward.is_none()` rend inatteignable le cas `(None, Some(b))` de `PriceResult`, et écarte aussi un prix aller seul. Concerne les fichiers `flat`, qui n'ajoutent qu'un sens. → `src/price_catalogs/price_catalog.rs:77`
- [ ] **PRIX-06** — **Toutes les matrices existantes sont supprimées** avant recalcul (`update_matrix`), y compris celles des péages sans règle `entry_exit_price`, qui ne sont pas reconstruites. → `src/gui/update_matrix/mod.rs:93`, `crates/waze-toll-model/src/toll.rs:41`
- [x] **PRIX-07** — **Les champs JSON absents du modèle sont perdus** à la réécriture (`waze-toll-model`) : à comparer avec un export Waze réel. → `crates/waze-toll-model/src/toll.rs:6`
- [X] **PRIX-08** — `location` est en `f32` : les coordonnées réécrites sont arrondies (ordre du mètre). Passer en `f64`. → `crates/waze-toll-model/src/section.rs:13`
- [x] **PRIX-09** — `alias.csv` (152 lignes) **n'est jamais chargé** : seuls les `.tsv` sont lus et `NameNormalizerService.alias` reste toujours vide. → `src/name_normalizer_service.rs:5`

## Plantages possibles

- [x] **PANIC-01** — `Section::fix` : panique si `segments` est vide (`self.segments[0]`). → `crates/waze-toll-model/src/section.rs:22`
- [x] **PANIC-02** — `Section::fix` : panique si un argument du permalink fait moins de 4 octets (`&argument[..4]`, par exemple `s=1`). Utiliser `strip_prefix`. → `crates/waze-toll-model/src/section.rs:32`
- [ ] **PANIC-03** — Parseur `flat` : panique sur un nom de fichier avec moins de 4 indices ou sur une ligne trop courte. → `src/price_catalogs/parser/flat_price_parser.rs:29`, `src/price_catalogs/parser/flat_price_parser.rs:48`
- [ ] **PANIC-04** — Parseur `onedirmatrix` : panique sur un fichier vide (`line_tokens[0]`). → `src/price_catalogs/parser/matrix_price_parser.rs:39`

## Interface

- [ ] **UI-01** — **« Refresh prices » efface la saisie** : le passage à `LoadState::Loading` détruit les pages (JSON collé, résultat, audit, filtres). Un échec du rafraîchissement laisse seulement l'écran d'erreur. → `src/toll_app.rs:161`
- [ ] **UI-02** — Explore : le tableau est vide au démarrage, tant qu'on n'a touché ni un filtre ni le pays (`search()` n'est pas appelé). → `src/gui/toll_explorer.rs:83`
- [ ] **UI-03** — Update matrix : le pays est codé en dur (`"france"`), sans sélecteur. → `src/gui/update_matrix/mod.rs:57`
- [ ] **UI-04** — Update matrix : « Copy » est actif même sans résultat, et l'ancien résultat reste affiché après une modification du JSON source. → `src/gui/update_matrix/mod.rs:211`
- [ ] **UI-05** — Un JSON sans rapport (`{}`) est accepté comme une liste de péages vide, à cause de `#[serde(default)]`. → `crates/waze-toll-model/src/toll.rs:35`
- [ ] **UI-06** — Libellés mélangés français / anglais (fenêtre « Erreur », le reste en anglais). → `src/gui/update_matrix/mod.rs:223`

## Réseau et cache

- [ ] **NET-01** — Pas de délai maximal sur les requêtes `ureq` : le chargement peut rester bloqué. → `src/price_catalogs/price_source.rs:188`, `src/price_catalogs/price_source.rs:333`
- [ ] **NET-02** — Si le cache est périmé et que le téléchargement échoue, le chargement échoue au lieu d'utiliser le cache. → `src/price_catalogs/price_source.rs:163`
- [ ] **NET-03** — Une entrée zip de plus de 64 Mio est tronquée en silence. → `src/price_catalogs/price_source.rs:308`

## CI et maintenance

- [ ] **CI-01** — La validation des prix est commentée dans `publish-prices.yml`. La commande prévue (`cargo test --lib price_source`) ne vérifierait d'ailleurs pas les fichiers de prix : ajouter un test qui parse tout `prices/`. → `.github/workflows/publish-prices.yml:25`
- [ ] **CI-02** — `pages.yml` est uniquement manuel : après un changement dans `prices/`, la version web garde l'ancien `france.zip`. → `.github/workflows/pages.yml:7`
- [ ] **CI-03** — Aucun workflow ne lance les tests ni clippy. → `.github/workflows/`
- [ ] **CI-04** — 3 avertissements clippy (boucles par index, trop d'arguments).
- [ ] **CI-05** — Code mort : `dump_price_items` commenté, compteurs d'`Audit` jamais lus, `Sections::index` inutilisé, double appel `zoom_with_ctrl` dans `map_view.rs`. → `src/gui/toll_explorer.rs:166`, `src/audit.rs:59`, `crates/waze-toll-model/src/section.rs:51`, `src/gui/map_view.rs:63`
- [ ] **CI-06** — Pas de README.
