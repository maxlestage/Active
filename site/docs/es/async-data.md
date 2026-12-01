---
title: Datos asíncronos y errores
description: Cargar datos con resource, mostrar un respaldo con suspense mientras cargan, conservar los datos anteriores durante una recarga, mostrar valores optimistas durante una acción y sustituir una parte de la página que falla con error_boundary.
---

Las páginas esperan cosas: un perfil desde una API, resultados de búsqueda, un archivo leído de IndexedDB. `active` da forma a esa espera: un **recurso** contiene datos cargados de forma asíncrona, **suspense** muestra un respaldo hasta que los datos de una vista están listos, y una **error boundary** muestra otra cosa cuando una parte de la página falla. Las ideas vienen de Solid (`createResource`, `<Suspense>`, `<ErrorBoundary>`) y de React (Suspense, error boundaries, transiciones).

Todos los ejemplos de esta página empiezan con:

```rust
use active::prelude::*;
use active::{error_boundary, resource, suspense, ErrorBoundary, Resource};
```

## resource

`resource(source, fetch)` llama a `fetch` con el valor de `source` y guarda lo que da el future devuelto:

```rust
#[derive(Clone, PartialEq)]
struct User {
    name: String,
}

async fn load_user(id: u32) -> Result<User, String> {
    // En el navegador: gloo-net, reqwest o el fetch de web-sys.
    Ok(User { name: format!("Usuario {id}") })
}

fn profile(id: State<u32>) -> Element {
    let user = resource(move || id.get(), load_user);
    div().children_dyn(move || match user.get() {
        None => vec![p().text("Cargando…").into()],
        Some(Ok(user)) => vec![h2().text(user.name).into()],
        Some(Err(error)) => vec![p().class("error").text(error).into()],
    })
}
```

- `source` se sigue como un efecto: cuando `id` cambia, se vuelve a llamar a `fetch` con el nuevo id. Si una petición anterior termina después de una más reciente, su resultado se ignora: una respuesta lenta nunca sobrescribe una reciente.
- El valor es `None` hasta que llega el primer resultado, y luego el último resultado. Haz de `T` un `Result` para conservar los errores, como arriba.
- Un `Resource` es `Copy`, como un estado: muévelo a tantos closures como haga falta.

| Método | Qué hace |
| --- | --- |
| `get()` / `with(f)` | El último valor (`None` antes del primero); leerlo suscribe la vista. |
| `loading()` | Si hay una carga en curso, la primera o una recarga. |
| `is_pending()` | Si hay una recarga en curso **mientras se muestra un valor** (no la primera carga). |
| `latest()` | El último valor, conservado durante las recargas: igual que `get()`, con un nombre para las vistas stale-while-revalidate. |
| `refetch()` | Vuelve a cargar con la fuente actual: un botón «Actualizar» o «Reintentar». |
| `set(value)` | Sustituye el valor de inmediato, para una actualización optimista. |
| `state()` | El `State<Option<T>>` que contiene el valor, para un `memo` o un `watch`. |

### En el navegador y en el servidor

En el navegador (feature `client`), el future se ejecuta en el bucle de eventos del navegador mediante `wasm-bindgen-futures`. El servidor no tiene bucle de eventos: allí el future se consulta **una vez**. Un valor que ya está disponible (una caché, `async { value }`, datos con los que se renderiza la página) se renderiza de inmediato; una petición real sigue cargando, y el servidor renderiza el estado de carga o el respaldo de suspense. Después el navegador carga los datos tras la hidratación.

## Consultas compartidas: use_query y use_mutation

Lo mejor de TanStack Query (React Query) y SWR. `use_query(clave, fetch)` guarda los datos en una caché compartida por clave: diez componentes que piden `"users/7"` hacen una sola petición y muestran el mismo valor. Los datos ya en caché se muestran al instante y se recargan en segundo plano cuando son más viejos que su tiempo de frescura (`use_query_with(clave, QueryOptions::default().stale_time(..), fetch)`; 0 por defecto: en cada montaje). `invalidate("users")` recarga cada consulta mostrada cuya clave empieza por `users`, `set_query_data` / `Query::set` hacen actualizaciones optimistas, y `use_mutation(envío).invalidates(prefijo)` envía un cambio y luego recarga lo que afecta. Dentro de un `suspense`, el fallback se muestra hasta los primeros datos.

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

En el servidor, cada renderizado tiene su propia caché: los datos de un visitante nunca llegan a otro; `provide(QueryClient::new(), || page())` comparte una entre los componentes de una página. Escriba las claves como rutas, para que un prefijo nombre una familia.

## Conservar los datos anteriores durante una recarga

Durante una recarga, el valor anterior sigue siendo legible: la página lo sigue mostrando en lugar de volver a «Cargando…» (`latest()` lo dice en el código; `get()` hace lo mismo). Muestra un indicador discreto con `is_pending()`, como hacen `isPending` de Solid 2.0 y `useTransition` de React:

```rust
fn results(query: State<String>) -> Element {
    let found = resource(move || query.get(), |q| async move { vec![format!("Resultado para {q}")] });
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

Los dos indicadores difieren en la primera carga:

| | primera carga | recarga con un valor mostrado |
| --- | --- | --- |
| `loading()` | `true` | `true` |
| `is_pending()` | `false` (es el papel de `suspense`, o de `get().is_none()`) | `true` |

Así, una vista dentro de un `suspense` nunca atenúa su propio respaldo: `is_pending()` solo es `true` cuando hay algo en pantalla que atenuar.

## Valores optimistas: optimistic

Un botón «Me gusta» debe contar el like al instante, no después de la respuesta del servidor; si la petición falla, el contador vuelve atrás. `optimistic(state)` envuelve el `State` que contiene el valor real; `run(change, action)` aplica al instante un cambio **provisional** y lanza la acción, un future. Mientras se ejecuta, el `Optimistic` se lee como el valor real con el cambio; cuando termina, con éxito o no, el cambio se descarta. Es `useOptimistic` de React 19 y `createOptimistic` de Solid 2.0.

```rust
async fn like(post: u32) -> Result<u32, String> {
    // En el navegador: gloo-net, reqwest o el fetch de web-sys.
    Ok(42)
}

fn like_button(post: u32, likes: State<u32>) -> Element {
    let shown = optimistic(likes);
    button()
        .on_click(move |_| {
            shown.run(|n| *n += 1, async move {
                // La acción escribe el valor confirmado; si falla, no hay nada que deshacer.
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

- `get()` / `with(f)`: el valor que se muestra, el real con los cambios provisionales. `is_pending()`: hay una acción en curso. `state()`: el `State` real.
- El cambio es una closure, que se vuelve a aplicar sobre el valor real cada vez que cambia durante la acción: un like añadido mientras el contador se recarga sigue añadido. Varias acciones pueden solaparse; cada una descarta su propio cambio.
- Las últimas escrituras de la acción y el fin de su cambio se hacen juntos (un solo `batch`): la vista nunca muestra el like contado dos veces. Un future ya terminado nunca muestra su cambio.
- Llama a `run` desde un manejador de eventos: en el navegador el future se ejecuta en el bucle de eventos, como un `use_mutation`.

Para los datos de [`use_query`](#consultas-compartidas-use-query-y-use-mutation), la caché tiene sus propias actualizaciones optimistas, compartidas por todos los componentes que muestran la clave: `set_query_data(key, value)` o `Query::set` antes de `mutation.mutate(input)`, y luego `invalidates` recarga la verdad. `optimistic` es la versión pequeña y general, para cualquier `State`.

## suspense

`suspense(fallback, view)` muestra `fallback` hasta que cada recurso creado por `view`, a cualquier profundidad, tiene su primer valor, y luego muestra la vista:

```rust
fn dashboard() -> Node {
    suspense(p().class("skeleton").text("Cargando el panel…"), || {
        let stats = resource(|| (), |()| async { 42 });
        let news = resource(|| (), |()| async { String::from("Versión 1.0") });
        div()
            .child(p().text_dyn(move || format!("{} visitas", stats.get().unwrap_or(0))))
            .child(p().text_dyn(move || news.get().unwrap_or_default()))
            .into()
    })
}
```

- `view` se construye una vez, de inmediato, para que sus recursos carguen en paralelo.
- Solo cuentan las primeras cargas: una recarga posterior mantiene la vista en pantalla con sus datos anteriores (usa `loading()` ahí).
- Los suspense se anidan: un recurso cuenta en el más cercano.
- En el servidor, un recurso que no está listo de inmediato deja el respaldo en el HTML.

## error_boundary

`error_boundary(view, fallback)` construye `view`, y la sustituye por `fallback` en cuanto se notifica un error dentro:

```rust
fn price(raw: &str) -> Result<Node, std::num::ParseFloatError> {
    let value: f64 = raw.parse()?;
    Ok(span().text(format!("{value:.2} €")).into())
}

fn product() -> Node {
    error_boundary(
        || div().child(price("nueve")).into(),
        |boundary| {
            div()
                .class("error")
                .child(p().text(format!("Algo salió mal: {}", boundary.errors().join(", "))))
                .child(button().text("Reintentar").on_click(move |_| boundary.reset()))
                .into()
        },
    )
}
```

Los errores llegan a la boundary más cercana de tres maneras:

- **Un `Result` en la vista.** `Result<T, E>` se convierte en `Node` cuando `T` lo hace y `E: Display`: un `Ok` muestra su nodo, un `Err` se notifica y no muestra nada. Un componente puede devolver simplemente `Result<Node, MiError>` y usar `?`.
- **`report_error(error)`** mientras se construye la vista.
- **`ErrorBoundary::report(error)`** más tarde, desde un manejador de eventos o al final de una petición: obtén la boundary con `use_context::<ErrorBoundary>()` durante la construcción y muévela al closure.

```rust
fn save_button() -> Element {
    let boundary = use_context::<ErrorBoundary>();
    button().text("Guardar").on_click(move |_| {
        if let Some(boundary) = boundary {
            boundary.report("El servidor no respondió");
        }
    })
}
```

El respaldo recibe la `ErrorBoundary`: `errors()` lista los mensajes, `has_errors()` dice si hay alguno, y `reset()` los olvida y vuelve a construir la vista. Todo lo que la vista fallida creó (estados, efectos, listeners) se libera cuando el respaldo la sustituye.

Sin boundary, `report_error` escribe el error en la consola del navegador (o en la salida de error del servidor) y el `Err` no muestra nada.

> Los componentes de Rust no lanzan excepciones. Un **panic** no se captura: en el navegador detiene el módulo WebAssembly. Devuelve `Result` para los errores que pueden ocurrir.

## Agrupar escrituras: batch

Cuando un resultado modifica varios estados, envuelve las escrituras en `active::batch` para que las vistas que los leen se actualicen una sola vez (ver [Estado y efectos](../state/)):

```rust
fn load_more(items: State<Vec<String>>, page: State<u32>, more: Vec<String>) {
    active::batch(|| {
        items.update(|list| list.extend(more));
        page.update(|p| *p += 1);
    });
}
```
