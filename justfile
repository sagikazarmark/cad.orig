set ignore-comments := true

[private]
default:
    @just --list

summary:
    sh scripts/check425.sh summary

project-native:
    cargo test --locked --release -p generators -p cad-runtime -p parameters
    scripts/verified.sh cargo test --locked --release -p cad-cli --bin cad
    scripts/verified.sh cargo build --locked --release -p cad-cli --bin cad
    python3 scripts/native45.py

standalone:
    sh scripts/check425.sh standalone

external-consumer:
    sh scripts/check425.sh external-consumer

disposable-integration:
    sh scripts/check425.sh disposable-integration

virtual-display stage:
    xvfb-run -a -s '-screen 0 1600x1100x24' sh scripts/virtual425.sh "{{stage}}"

profile-viewport:
    sh scripts/probe425.sh

viewport-workflows:
    actionlint .github/workflows/viewport.yaml projects/dioxus-viewport/.github/workflows/*.yaml
