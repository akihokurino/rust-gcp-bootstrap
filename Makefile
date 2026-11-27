SHELL := /bin/bash
IMAGE ?= rust-gcp-bootstrap:local
SERVICE ?= rust-gcp-bootstrap
REGION ?= asia-northeast1

.PHONY: build fmt test lint check run-local-api run-local-db reset-local-db image deploy deploy-worker deploy-batch
build:
	cargo build --workspace --locked

fmt:
	cargo fmt --all

test:
	cargo test --workspace --locked

lint:
	cargo clippy --workspace --all-targets --locked -- -D clippy::suspicious
	ast-grep scan --config sgconfig.yml

check:
	cargo fmt --all --check
	$(MAKE) build test lint

run-local-api:
	set -a; source .env; set +a; cargo run --locked --bin api

run-local-db:
	docker-compose up db

reset-local-db:
	docker-compose down -v && docker-compose up db

image:
	docker-cli-plugin-docker-buildx build --build-arg RUST_VERSION="$$(mise current rust)" --platform linux/amd64 -t "$(IMAGE)" --load .

deploy:
	test -n "$(GOOGLE_CLOUD_PROJECT)" && test -n "$(SERVICE_ACCOUNT)"
	gcloud run deploy "$(SERVICE)" --project "$(GOOGLE_CLOUD_PROJECT)" --region "$(REGION)" --image "$(IMAGE)" --service-account "$(SERVICE_ACCOUNT)" --update-env-vars "GOOGLE_CLOUD_PROJECT=$(GOOGLE_CLOUD_PROJECT)" --no-invoker-iam-check

deploy-worker:
	case "$(WORKER)" in async_pubsub_fn|async_cloud_tasks_fn|sync_fn) ;; *) exit 2 ;; esac
	test -n "$(GOOGLE_CLOUD_PROJECT)" && test -n "$(SERVICE_ACCOUNT)"
	gcloud run deploy "$(SERVICE)" --project "$(GOOGLE_CLOUD_PROJECT)" --region "$(REGION)" --image "$(IMAGE)" --command "/app/$(WORKER)" --service-account "$(SERVICE_ACCOUNT)" --update-env-vars "GOOGLE_CLOUD_PROJECT=$(GOOGLE_CLOUD_PROJECT)" --invoker-iam-check --no-allow-unauthenticated

deploy-batch:
	test -n "$(GOOGLE_CLOUD_PROJECT)" && test -n "$(SERVICE_ACCOUNT)"
	gcloud run jobs deploy "$(SERVICE)" --project "$(GOOGLE_CLOUD_PROJECT)" --region "$(REGION)" --image "$(IMAGE)" --command /app/batch_fn --service-account "$(SERVICE_ACCOUNT)" --update-env-vars "GOOGLE_CLOUD_PROJECT=$(GOOGLE_CLOUD_PROJECT)"


.PHONY: test-integration
test-integration:
	bash scripts/test-integration.sh
