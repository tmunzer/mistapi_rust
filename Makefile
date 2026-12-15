.PHONY: generate update-openapi check test package release-check
PYTHON ?= python3

generate:
	$(PYTHON) tools/generate.py

update-openapi:
	revision=$$(gh api repos/mistsys/mist_openapi/commits/master --jq .sha) && $(PYTHON) tools/generate.py --update "$$revision"

test:
	$(PYTHON) -m unittest discover -s tools
	cd sdk && cargo test --locked

check: test
	$(PYTHON) tools/generate.py --check
	cd sdk && cargo fmt --check
	cd sdk && cargo clippy --locked --all-targets -- -D warnings
	cd sdk && RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps

package:
	cd sdk && cargo package --locked --allow-dirty
	cmp LICENSE sdk/LICENSE
	tar -tzf sdk/target/package/mistapi-$$(awk -F'"' '/^version = /{print $$2;exit}' sdk/Cargo.toml).crate | grep '/THIRD_PARTY_NOTICES$$'

release-check:
	$(PYTHON) tools/release.py "$(TAG)"
	cd sdk && cargo publish --locked --dry-run

.PHONY: prepare-release
prepare-release:
	$(PYTHON) tools/release.py --prepare "$(VERSION)"
	cd sdk && cargo check
