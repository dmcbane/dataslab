.PHONY: help screens run app installers test test-app types lint fmt check-wasm check-content check-book sheets test-sheets show-sheets

help: ## Show this help
	@grep -E '^[a-zA-Z0-9_-]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "%-14s %s\n", $$1, $$2}'

# The app needs its screens built before Rust can compile it.
screens: apps/desktop/node_modules ## Build the app's screens
	cd apps/desktop && npm run build

apps/desktop/node_modules: apps/desktop/package-lock.json
	cd apps/desktop && npm ci && touch node_modules

run: apps/desktop/node_modules ## Start the app for development
	cd apps/desktop && npm run tauri dev

app: apps/desktop/node_modules ## Build the app: target/release/dataslab
	cd apps/desktop && npm run tauri build -- --no-bundle

ARGS ?=
installers: apps/desktop/node_modules ## Build the installers for this system: target/release/bundle
	node tools/release.mjs licences target/licences
	cd apps/desktop && npm run tauri build -- --config src-tauri/tauri.installers.conf.json $(ARGS)

test: screens ## Run the tests
	node --test "tools/**/*.test.mjs"
	cd apps/desktop && npm test
	cargo test --workspace --no-fail-fast

test-app: screens ## Make characters in the app's screens (needs Chrome)
	cargo test -p dataslab-desktop --test e2e -- --ignored --nocapture

types: ## Write the TypeScript types for the app
	TS_RS_EXPORT_DIR=$(CURDIR)/apps/desktop/src/types cargo test -q -p dataslab-core -p dataslab-import -p dataslab-desktop --features dataslab-core/ts,dataslab-import/ts,dataslab-desktop/ts --lib export_bindings

lint: screens ## Clippy, formatting and translations
	node tools/i18n/check.mjs
	cargo clippy --workspace --all-targets -- -D warnings
	cargo fmt --all --check

fmt: ## Format the code
	cargo fmt --all

check-wasm: ## Build the rules engine for WASM
	cargo build -p dataslab-core --target wasm32-unknown-unknown

FOLDER ?= content
check-content: ## Check a folder of content files (FOLDER=content)
	@cargo run --quiet -p dataslab-content --bin check-content -- "$(FOLDER)"

BOOK ?= vendor/rule books/StarsWithoutNumberRevised-FreeEdition-122917.pdf
check-book: ## Compare the content with your own PDF of the free edition (needs pdftotext)
	@python3 tools/check_book.py "$(BOOK)"

sheets: ## Read the numbers of your own sheets in vendor/characters/ (needs uv and pdftotext)
	uv run --no-project --with pypdf python tools/read_sheets.py

test-sheets: ## Compare the engine and the import with those sheets
	cargo test -p dataslab-core -p dataslab-import --test real_sheets -- --ignored --nocapture

show-sheets: ## Show what the import reads in those sheets
	SHOW=1 cargo test -p dataslab-import --test real_sheets -- --ignored --nocapture
