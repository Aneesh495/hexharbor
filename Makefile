SHELL := /bin/sh
CARGO ?= cargo
TSC ?= tsc
NODE ?= node
PYTHON ?= python3
OFFLINE ?=
RUN_ID ?=
PROFILE ?= diagnostic
EVIDENCE ?=
ENGINE := target/release/hex-harbor

.PHONY: bootstrap doctor build web test room-test rules-audit simulate selfplay train arena game-demo demo data bench stress docs acceptance verify release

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
	$(NODE) --test tests/rooms.test.mjs

rules-audit:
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

data:
	$(PYTHON) tools/audit_rules.py

bench: build
	$(ENGINE) simulate 400 29000 - off -

stress: build
	$(ENGINE) simulate 1500 84000 - on -

docs:
	$(PYTHON) tools/audit_rules.py
	$(PYTHON) tools/check_docs.py

acceptance: build
	$(PYTHON) tools/campaign.py --run-id "$(RUN_ID)" --profile "$(PROFILE)" --acceptance

verify: build
	$(PYTHON) tools/verify.py "$(EVIDENCE)" --engine "$(ENGINE)"

release:
	$(PYTHON) tools/package.py
