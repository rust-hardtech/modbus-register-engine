# Modified for Modbus Register Engine: local verification and documentation recipes.

all: test

test: test-std test-nostd

fuzz:
  cd fuzz && cargo run --release

test-std:
	cargo +stable test --all-features -- --test-threads=1 --nocapture

test-nostd:
	cargo +stable test --no-default-features --features heapless,fixedvec tests -- --test-threads=1 --nocapture

doc:
	cargo +stable doc
