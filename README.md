# template-app

Template app for Android and Desktop (Tauri 2) with base services: SQLite
(libSQL) storage of JSON entities, FTS5 search, a local LLM (llama.cpp) and
speech-to-text (sherpa-onnx + SenseVoice). Copy it to start a new app.

## Layout

```
crates/app-surface/   the service surface: Manager, DBManager, LLMManager,
                      TranscriptionManager traits, their types and Error
                      (no native deps; share this with UIs, clients, other crates)
crates/app-core/      local implementations (no Tauri dependency); re-exports the surface
  src/manager.rs      LocalManager + ManagerConfig
  src/db/             LocalDBManager (libSQL), field paths
  src/llm/            LocalLLMManager (llama.cpp)
  src/transcription/  LocalTranscriptionManager (sherpa-onnx)
  src/models.rs       model download
  tests/              db, llm, transcription and manager tests
src-tauri/            the Tauri app: starts LocalManager, exposes it as commands
  gen/android/        generated Android project (`tauri android init`)
ui/                   placeholder frontend (static HTML)
```

## Services

The traits live in `app-surface`, which depends only on serde, futures,
async-trait, thiserror and hound, so code outside the core (a UI crate, a
remote client, another service) can use them without pulling in libSQL,
llama.cpp or onnxruntime. `app-core` implements them and re-exports the whole
surface, so `app_core::DBManager` and `app_surface::DBManager` are the same
trait.

Everything is reached through `Manager`, whose sub-managers are trait objects:
`db()` → `DBManager`, `llm()` → `LLMManager`, `transcription()` →
`TranscriptionManager`. All methods are async (tokio). `LocalManager` runs
them in-process; `LocalManager::from_parts` accepts any implementations, so a
client for a remote service can replace a local one later.

### DBManager

Two tables: `schema` (named JSON Schemas) and `entity` (`name`, optional
`schema`, JSON `contents`, timestamps). An entity with a schema is validated on
every write, and a write that fails validation changes nothing.

Entities are keyed by name, written `namespace::name` with any depth of
nesting (`acme::people::ada`); a name without `::` is in the root namespace.
Segments must be non-empty and may not contain `:`, whitespace or control
characters. `EntityName` parses one and gives its `name()` and `namespace()`.

| | |
|---|---|
| Schemas | `put_schema`, `get_schema`, `delete_schema`, `list_schemas`, `validate`, `verify` (re-check a stored entity) |
| Contents | `create` (by name), `create_in` (generated name in a namespace), `get`, `get_contents`, `set_contents`, `exists`, `delete` |
| Fields | `get_field`, `set_field` (creates missing objects; `-` appends to arrays), `remove_field` |
| Upsert | `merge_upsert`: create, or apply a JSON Merge Patch (RFC 7396) |
| Queries | `list` and `search`, both with `ListQuery`: namespace (exact, or `within` for nested ones too), schema, field filters (`eq`, `ne`, `lt`, `lte`, `gt`, `gte`, `contains`, `starts_with`, `exists`), multi-key sort, offset/limit paging with a total count |

Field paths are JSON Pointers (`/address/city`, `/tags/0`) or the dotted
shorthand (`address.city`). `search` uses an FTS5 index over every string in
the document, kept in sync by triggers; all words must match, the last as a
prefix, results ranked by bm25 with a highlighted snippet.

Read-modify-write methods run in an immediate transaction on a single
connection, so concurrent `set_field`/`merge_upsert` calls never lose updates.

### LLMManager

`prompt(text, options) -> String` and `prompt_stream(text, options) ->
Stream<String>` (dropping the stream stops generation). `GenerateOptions` has
system prompt, max tokens, temperature/top-k/top-p, seed, and `raw` to skip the
chat template. On start a tokio task downloads the model if needed
(Qwen2.5-0.5B-Instruct Q4_K_M, ~490 MB), loads it on the blocking pool, then
serves queued requests one at a time. `status()` reports
pending/downloading (with progress)/loading/ready/failed; requests made
before the model is ready wait for it.

### TranscriptionManager

`transcribe(AudioClip)` and `transcribe_wav(bytes)` return text, language and
tokens. `AudioClip` is mono f32 at any sample rate (resampled internally);
WAV decoding mixes channels down. Same background task design as the LLM,
with SenseVoice int8 (~240 MB, zh/en/ja/ko/yue). SenseVoice is an offline
model, so there is no streaming; sherpa-onnx's VAD could chunk live audio
into clips if that is needed later.

Models are stored under `<app data dir>/models`.

## Tauri commands

`schema_put/get/delete/list`, `entity_create/get/set/get_field/set_field/
remove_field/merge_upsert/exists/delete/verify/list/search`, `llm_status`,
`llm_prompt`, `llm_prompt_stream` (streams `{event: "token" | "done" |
"error"}` over a `Channel`), `transcription_status`, `transcribe` (samples +
sample rate), `transcribe_wav`. Errors are `{kind, message, details}`.

```js
const { invoke, Channel } = window.__TAURI__.core;
await invoke("entity_merge_upsert", { name: "notes::n1", patch: { title: "Hi" } });
const page = await invoke("entity_search", { text: "hi", query: { limit: 20 } });
const onEvent = new Channel();
onEvent.onmessage = (m) => m.event === "token" && console.log(m.data);
await invoke("llm_prompt_stream", { prompt: "Hello", onEvent });
```

## Building

Prerequisites: Rust with the Android targets, Node, CMake, LLVM
(`LIBCLANG_PATH`), Visual Studio Build Tools on Windows, and for Android the
SDK + NDK with `ANDROID_HOME` and `NDK_HOME` set.

```
npm install
npm run tauri dev                                    # desktop
npm run tauri build                                  # desktop installer
npm run tauri android build -- --target aarch64 --apk  # Android
```

## Tests

```
cargo test -p app-core                       # fast tests (no model downloads)
cargo test -p app-core -- --include-ignored  # also the model tests
cargo test -p app-core --no-default-features # database only, no native ML deps
```

The model tests download ~730 MB into `target/test-models` once (override
with `APP_CORE_MODEL_DIR`).
