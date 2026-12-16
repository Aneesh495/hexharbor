SHELL := /bin/sh
CARGO ?= cargo
TSC ?= tsc
PORTABLE_TOOLCHAIN ?= 1.88.0
PORTABLE_OUT ?= preview/target/HexHarbor-Play.html
NODE ?= node
PYTHON ?= python3
OFFLINE ?=
RUN_ID ?=
PROFILE ?= diagnostic
EVIDENCE ?=
SOURCE ?= HEAD
OUT ?= ../../outputs/HexHarbor.zip
ENGINE := target/release/hex-harbor

.PHONY: bootstrap doctor build web test room-test browser-test portable portable-test rules-audit simulate selfplay train arena game-demo demo data bench stress docs acceptance verify release

bootstrap:
	$(CARGO) fetch --locked $(OFFLINE)
	$(MAKE) doctor

doctor:
	$(CARGO) -V
	rustc -V
	$(NODE) -v
	$(TSC) -v
	$(PYTHON) -V
	uname -sm
	df -k .
	du -sk .
	@printf '%s\n' 'The engine uses integer rules arithmetic and CPU double-precision policy evaluation.'

build: web
	$(CARGO) build --release --locked $(OFFLINE)

web:
	$(TSC) -p tsconfig.json
	cp web/index.html web/style.css web/mark.svg dist/

test: build
	$(CARGO) test --locked $(OFFLINE)
	$(CARGO) fmt --check
	$(MAKE) room-test

room-test: build
	mkdir -p .agent-local
	$(NODE) --test tests/rooms.test.mjs preview/local-rooms.test.mjs

browser-test: build
	$(NODE) tests/browser.mjs

portable: web
	sh preview/build-wasm.sh "$(PORTABLE_TOOLCHAIN)" "$(OFFLINE)"
	$(PYTHON) preview/build.py --output "$(PORTABLE_OUT)"
	$(NODE) --check preview/target/preview-script.mjs

portable-test: build portable
	$(NODE) preview/test-engine.mjs
	$(NODE) preview/test-clock.mjs

rules-audit: build
	$(PYTHON) tools/audit_rules.py

simulate: build
	$(ENGINE) simulate 20 31000 - on -

selfplay: simulate

train: build
	mkdir -p data/models
	$(ENGINE) train 120 11 data/models/model-11.json

arena: build
	$(PYTHON) tools/campaign.py --run-id "$(RUN_ID)" --profile "$(PROFILE)"

game-demo: build
	$(NODE) server/index.mjs

demo: game-demo

data: build
	$(PYTHON) tools/audit_rules.py

bench: build
	$(ENGINE) simulate 400 29000 - off -

stress: build
	$(ENGINE) simulate 1500 84000 - on -

docs: build
	$(PYTHON) tools/audit_rules.py
	$(PYTHON) tools/check_docs.py

acceptance: build
	$(PYTHON) tools/campaign.py --run-id "$(RUN_ID)" --profile "$(PROFILE)" --acceptance

verify: build
	$(PYTHON) tools/verify.py "$(EVIDENCE)" --engine "$(ENGINE)" --expected-commit "$(SOURCE)"

release: build
	$(PYTHON) tools/package.py --output "$(OUT)" --evidence "$(EVIDENCE)"
