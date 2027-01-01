.PHONY: help test lint fmt check-wasm check-content sheets test-sheets

help: ## Show this help
	@grep -E '^[a-zA-Z0-9_-]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "%-14s %s\n", $$1, $$2}'

test: ## Run the tests
	cargo test

lint: ## Clippy and formatting
	cargo clippy --workspace --all-targets -- -D warnings
	cargo fmt --all --check

fmt: ## Format the code
	cargo fmt --all

check-wasm: ## Build the rules engine for WASM
	cargo build -p dataslab-core --target wasm32-unknown-unknown

FOLDER ?= content
check-content: ## Check a folder of content files (FOLDER=content)
	@cargo run --quiet -p dataslab-content --bin check-content -- "$(FOLDER)"

sheets: ## Read the numbers of your own sheets in vendor/characters/ (needs uv and pdftotext)
	uv run --no-project --with pypdf python tools/read_sheets.py

test-sheets: ## Compare the engine with those sheets
	cargo test --test real_sheets -- --ignored --nocapture
