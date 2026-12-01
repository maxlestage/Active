---
title: Données asynchrones et erreurs
description: Charger des données avec resource, afficher un repli avec suspense pendant le chargement, garder les anciennes données pendant un rechargement, afficher des valeurs optimistes pendant une action, et remplacer une partie de la page en échec avec error_boundary.
---

Les pages attendent des choses : un profil venu d'une API, des résultats de recherche, un fichier lu dans IndexedDB. `active` donne une forme à cette attente : une **ressource** contient des données chargées de façon asynchrone, **suspense** affiche un repli tant que les données d'une vue ne sont pas là, et une **error boundary** affiche autre chose quand une partie de la page échoue. Les idées viennent de Solid (`createResource`, `<Suspense>`, `<ErrorBoundary>`) et de React (Suspense, error boundaries, transitions).

Tous les exemples de cette page commencent par :

```rust
use active::prelude::*;
use active::{error_boundary, resource, suspense, ErrorBoundary, Resource};
```

## resource

`resource(source, fetch)` appelle `fetch` avec la valeur de `source` et garde ce que donne le future renvoyé :

```rust
#[derive(Clone, PartialEq)]
struct User {
    name: String,
}

async fn load_user(id: u32) -> Result<User, String> {
    // Dans le navigateur : gloo-net, reqwest ou le fetch de web-sys.
    Ok(User { name: format!("Utilisateur {id}") })
}

fn profile(id: State<u32>) -> Element {
    let user = resource(move || id.get(), load_user);
    div().children_dyn(move || match user.get() {
        None => vec![p().text("Chargement…").into()],
        Some(Ok(user)) => vec![h2().text(user.name).into()],
        Some(Err(error)) => vec![p().class("error").text(error).into()],
    })
}
```

- `source` est suivie comme un effet : quand `id` change, `fetch` est rappelée avec le nouvel id. Si une requête plus ancienne se termine après une plus récente, son résultat est ignoré : une réponse lente n'écrase jamais une réponse récente.
- La valeur vaut `None` jusqu'à l'arrivée du premier résultat, puis le dernier résultat. Faites de `T` un `Result` pour garder les erreurs, comme ci-dessus.
- Une `Resource` est `Copy`, comme un état : déplacez-la dans autant de closures que nécessaire.

| Méthode | Ce qu'elle fait |
| --- | --- |
| `get()` / `with(f)` | La dernière valeur (`None` avant la première) ; la lire abonne la vue. |
| `loading()` | Si un chargement est en cours, le premier ou un rechargement. |
| `is_pending()` | Si un rechargement est en cours **alors qu'une valeur est affichée** (pas le premier chargement). |
| `latest()` | La dernière valeur, gardée pendant les rechargements : comme `get()`, nommée pour les vues stale-while-revalidate. |
| `refetch()` | Recharge avec la source actuelle : un bouton « Actualiser » ou « Réessayer ». |
| `set(value)` | Remplace la valeur tout de suite, pour une mise à jour optimiste. |
| `state()` | Le `State<Option<T>>` qui contient la valeur, pour un `memo` ou un `watch`. |

### Dans le navigateur et sur le serveur

Dans le navigateur (fonctionnalité `client`), le future s'exécute sur la boucle d'événements du navigateur grâce à `wasm-bindgen-futures`. Le serveur n'a pas de boucle d'événements : le future y est interrogé **une fois**. Une valeur déjà disponible (un cache, `async { value }`, des données avec lesquelles la page est rendue) est rendue tout de suite ; une vraie requête reste en chargement, et le serveur rend l'état de chargement ou le repli de suspense. Le navigateur charge ensuite les données après l'hydratation.

## Requêtes partagées : use_query et use_mutation

Le meilleur de TanStack Query (React Query) et de SWR. `use_query(clé, fetch)` garde les données dans un cache partagé par clé : dix composants qui demandent `"users/7"` font une seule requête et affichent la même valeur. Les données déjà en cache s'affichent tout de suite et se rechargent en arrière-plan quand elles sont plus vieilles que leur durée de fraîcheur (`use_query_with(clé, QueryOptions::default().stale_time(..), fetch)` ; 0 par défaut : à chaque montage). `invalidate("users")` recharge chaque requête affichée dont la clé commence par `users`, `set_query_data` / `Query::set` font des mises à jour optimistes, et `use_mutation(envoi).invalidates(préfixe)` envoie un changement puis recharge ce qu'il touche. Dans un `suspense`, le repli s'affiche jusqu'aux premières données.

```rust
use active::prelude::*;

fn user_card(id: u32) -> Node {
    // Shared by every component asking for the same key: one request, one value.
    let user = use_query(move || format!("users/{id}"), |key| async move { api::get(&key).await });
    let rename = use_mutation(move |name: String| async move { api::rename(id, name).await })
        .invalidates("users"); // reloads "users", "users/7"… once saved
    div().child(p().text_dyn(move || match user.get() {
        None => "Loading…".into(),
        Some(Ok(u)) => u.name,
        Some(Err(e)) => format!("Error: {e}"),
    }))
    .child(button().on_click(move |_| rename.mutate("Ada".into())).text("Rename"))
    .into()
}
```

Sur le serveur, chaque rendu a son propre cache : les données d'un visiteur n'atteignent jamais un autre ; `provide(QueryClient::new(), || page())` en partage un entre les composants d'une page. Écrivez les clés comme des chemins, pour qu'un préfixe désigne une famille.

## Garder les anciennes données pendant un rechargement

Pendant un rechargement, la valeur précédente reste lisible : la page continue de l'afficher au lieu de revenir à « Chargement… » (`latest()` le dit dans le code ; `get()` fait la même chose). Affichez un indicateur discret avec `is_pending()`, comme le font `isPending` de Solid 2.0 et `useTransition` de React :

```rust
fn results(query: State<String>) -> Element {
    let found = resource(move || query.get(), |q| async move { vec![format!("Résultat pour {q}")] });
    div()
        .class_if("dimmed", move || found.is_pending())
        .attr_dyn("aria-busy", move || found.loading().to_string())
        .children_dyn(move || {
            found
                .latest()
                .unwrap_or_default()
                .into_iter()
                .map(|r| p().text(r).into())
                .collect()
        })
}
```

Les deux indicateurs diffèrent au premier chargement :

| | premier chargement | rechargement avec une valeur affichée |
| --- | --- | --- |
| `loading()` | `true` | `true` |
| `is_pending()` | `false` (c'est le rôle de `suspense`, ou de `get().is_none()`) | `true` |

Une vue dans un `suspense` n'assombrit donc jamais son propre repli : `is_pending()` n'est `true` que s'il y a quelque chose à l'écran à assombrir.

## Valeurs optimistes : optimistic

Un bouton « J'aime » doit compter le like tout de suite, pas après la réponse du serveur ; si la requête échoue, le compteur revient en arrière. `optimistic(state)` enveloppe le `State` qui contient la vraie valeur ; `run(change, action)` applique tout de suite un changement **provisoire** et lance l'action, un future. Tant qu'elle tourne, l'`Optimistic` se lit comme la vraie valeur avec le changement ; quand elle se termine, réussie ou non, le changement est abandonné. C'est `useOptimistic` de React 19 et `createOptimistic` de Solid 2.0.

```rust
async fn like(post: u32) -> Result<u32, String> {
    // Dans le navigateur : gloo-net, reqwest ou le fetch de web-sys.
    Ok(42)
}

fn like_button(post: u32, likes: State<u32>) -> Element {
    let shown = optimistic(likes);
    button()
        .on_click(move |_| {
            shown.run(|n| *n += 1, async move {
                // L'action écrit la valeur confirmée ; en cas d'échec, rien à défaire.
                if let Ok(n) = like(post).await
                    && likes.is_alive()
                {
                    likes.set(n);
                }
            })
        })
        .class_if("saving", move || shown.is_pending())
        .text_dyn(move || format!("♥ {}", shown.get()))
}
```

- `get()` / `with(f)` : la valeur à afficher, la vraie avec les changements provisoires. `is_pending()` : une action tourne. `state()` : le vrai `State`.
- Le changement est une closure, rejouée sur la vraie valeur chaque fois qu'elle change pendant l'action : un like ajouté pendant que le compteur se recharge reste ajouté. Plusieurs actions peuvent se chevaucher ; chacune abandonne son propre changement.
- Les dernières écritures de l'action et la fin de son changement sont faites ensemble (un seul `batch`) : la vue ne montre jamais le like compté deux fois. Un future déjà terminé ne montre jamais son changement.
- Appelez `run` depuis un gestionnaire d'événement : dans le navigateur, le future tourne sur la boucle d'événements, comme un `use_mutation`.

Pour les données de [`use_query`](#requetes-partagees-use-query-et-use-mutation), le cache a ses propres mises à jour optimistes, partagées par tous les composants qui affichent la clé : `set_query_data(key, value)` ou `Query::set` avant `mutation.mutate(input)`, puis `invalidates` recharge la vérité. `optimistic` en est la petite version générale, pour n'importe quel `State`.

## suspense

`suspense(fallback, view)` affiche `fallback` jusqu'à ce que chaque ressource créée par `view`, à n'importe quelle profondeur, ait sa première valeur, puis affiche la vue :

```rust
fn dashboard() -> Node {
    suspense(p().class("skeleton").text("Chargement du tableau de bord…"), || {
        let stats = resource(|| (), |()| async { 42 });
        let news = resource(|| (), |()| async { String::from("Version 1.0") });
        div()
            .child(p().text_dyn(move || format!("{} visites", stats.get().unwrap_or(0))))
            .child(p().text_dyn(move || news.get().unwrap_or_default()))
            .into()
    })
}
```

- `view` est construite une fois, tout de suite, pour que ses ressources se chargent en parallèle.
- Seuls les premiers chargements comptent : un rechargement ultérieur garde la vue à l'écran avec ses données précédentes (utilisez `loading()` là).
- Les suspense s'imbriquent : une ressource compte dans la plus proche.
- Sur le serveur, une ressource qui n'est pas prête tout de suite laisse le repli dans le HTML.

## error_boundary

`error_boundary(view, fallback)` construit `view`, et la remplace par `fallback` dès qu'une erreur est signalée à l'intérieur :

```rust
fn price(raw: &str) -> Result<Node, std::num::ParseFloatError> {
    let value: f64 = raw.parse()?;
    Ok(span().text(format!("{value:.2} €")).into())
}

fn product() -> Node {
    error_boundary(
        || div().child(price("neuf")).into(),
        |boundary| {
            div()
                .class("error")
                .child(p().text(format!("Une erreur est survenue : {}", boundary.errors().join(", "))))
                .child(button().text("Réessayer").on_click(move |_| boundary.reset()))
                .into()
        },
    )
}
```

Les erreurs atteignent la boundary la plus proche de trois façons :

- **Un `Result` dans la vue.** `Result<T, E>` se convertit en `Node` quand `T` le fait et que `E: Display` : un `Ok` affiche son nœud, un `Err` est signalé et n'affiche rien. Un composant peut simplement renvoyer `Result<Node, MonErreur>` et utiliser `?`.
- **`report_error(error)`** pendant la construction de la vue.
- **`ErrorBoundary::report(error)`** plus tard, depuis un gestionnaire d'événement ou la fin d'une requête : récupérez la boundary avec `use_context::<ErrorBoundary>()` pendant la construction, puis déplacez-la dans la closure.

```rust
fn save_button() -> Element {
    let boundary = use_context::<ErrorBoundary>();
    button().text("Enregistrer").on_click(move |_| {
        if let Some(boundary) = boundary {
            boundary.report("Le serveur n'a pas répondu");
        }
    })
}
```

Le repli reçoit l'`ErrorBoundary` : `errors()` liste les messages, `has_errors()` dit s'il y en a, et `reset()` les oublie et reconstruit la vue. Tout ce que la vue en échec avait créé (états, effets, écouteurs) est libéré quand le repli la remplace.

Sans boundary, `report_error` écrit l'erreur dans la console du navigateur (ou sur la sortie d'erreur du serveur) et le `Err` n'affiche rien.

> Les composants Rust ne lèvent pas d'exceptions. Une **panique** n'est pas rattrapée : dans le navigateur, elle arrête le module WebAssembly. Renvoyez des `Result` pour les erreurs qui peuvent arriver.

## Grouper des écritures : batch

Quand un résultat modifie plusieurs états, entourez les écritures de `active::batch` pour que les vues qui les lisent ne se mettent à jour qu'une fois (voir [État et effets](../state/)) :

```rust
fn load_more(items: State<Vec<String>>, page: State<u32>, more: Vec<String>) {
    active::batch(|| {
        items.update(|list| list.extend(more));
        page.update(|p| *p += 1);
    });
}
```
