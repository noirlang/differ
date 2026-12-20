# CLAUDE.md

## Kurallar

1. **Commit mesajlarına ve PR açıklamalarına Claude'u co-author olarak ekleme.** `Co-Authored-By: Claude ...` satırı veya "Generated with Claude Code" imzası kullanılmaz. Commit'ler yalnızca kullanıcının kimliğiyle atılır.

## Proje

Differ — Saf Rust + Zed GPUI (`gpui = "0.3.0"`, `gpui_platform = "0.3.0"`) tabanlı yüksek performanslı masaüstü Git değişiklik gezgini.

- `src/core/`: Tauri'den tamamen bağımsız saf Rust iş mantığı (`repo.rs`, `branches.rs`, `commit.rs`, `sync.rs`, `merge.rs`, `search.rs`, `github.rs`, `ai.rs`, `http.rs`, `settings.rs`, `secrets.rs`, `ui_state.rs`, `editor.rs`, `update.rs`, `diff_engine.rs`, `graph.rs`, `query.rs`, `format.rs`). Komutlar depoyu `current_repo(&state)` ile kendileri açar (paylaşılan kilit tutulmaz).
- `src/state/`: GPUI `AppStore` entity'si, arka plan `cx.background_executor().spawn(...)` görevleri, `UiPreferences` (`~/.config/differ/ui-state.json`) ve `ComposerState`.
- `src/ui/`: Noir tasarım sistemi (`theme.rs`), gömülü font/SVG varlıkları (`assets.rs` — `Geist`, `Cal Sans`, `Geist Mono` + Lucide SVG'ler), bileşenler (`components/`) ve ekranlar (`views/`).
- Geliştirme: `cargo run` (`Cargo.toml` içinde `[profile.dev.package."*"] opt-level = 2` aktiftir).
- Test & Lint: `cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings && cargo test --locked`

## Sürüm artırma

Sürüm numarası şu dosyalarda güncellenir:

- `Cargo.toml`
- `Cargo.lock` (`name = "differ"` paketi)

## Release

- `v*` tag push'larında `.github/workflows/build-release.yml` Linux (`differ-linux-x64.tar.gz`) ve Windows (`differ-windows-x64.zip`) GPUI release arşivlerini + `SHA256SUMS.txt` dosyasını oluşturup GitHub Release olarak yayınlar.
